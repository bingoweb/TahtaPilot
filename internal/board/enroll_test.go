package board

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

const enrollmentTestKey = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"

func enrollmentConfig(t *testing.T) config.Board {
	t.Helper()
	return config.Board{StateDir: t.TempDir(), ActivationCode: "fixture-only-activation-code", BoardName: "Board", ServerPublicKey: enrollmentTestKey}
}

func enrollmentServer(t *testing.T, post http.HandlerFunc) *httptest.Server {
	t.Helper()
	ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == "GET" && r.URL.Path == "/healthz" {
			_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
			return
		}
		// Adım 1.9b: after enrollment the daemon long-polls and sends events.
		// These tests cover enrollment only, so those calls get a quiet 404.
		if (r.Method == "GET" && r.URL.Path == "/v1/board/poll") || (r.Method == "POST" && r.URL.Path == "/v1/board/events") {
			http.NotFound(w, r)
			return
		}
		if r.Method != "POST" || r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			t.Error("unexpected enrollment route")
			return
		}
		post(w, r)
	}))
	t.Cleanup(ts.Close)
	return ts
}

func enrollmentPayload(t *testing.T, r *http.Request, cfg config.Board) protocol.EnrollmentRequest {
	t.Helper()
	data, err := io.ReadAll(r.Body)
	if err != nil {
		t.Error(err)
		return protocol.EnrollmentRequest{}
	}
	value, err := protocol.DecodeEnrollmentRequest(data)
	if err != nil {
		t.Error(err)
		return value
	}
	if r.Header.Get("Content-Type") != "application/json" || value.ActivationCode != cfg.ActivationCode || value.Name != cfg.BoardName {
		t.Error("invalid enrollment request fields")
	}
	id, err := identity.Load(filepath.Join(cfg.StateDir, "identity.json"))
	if err != nil || value.PublicKey != id.PublicKeyBase64() {
		t.Error("identity was not persisted before the request")
	}
	return value
}

func enrollmentResponse(pub string) protocol.EnrollmentResponse {
	raw, _ := base64.RawURLEncoding.DecodeString(pub)
	sum := sha256.Sum256(raw)
	return protocol.EnrollmentResponse{BoardID: hex.EncodeToString(sum[:]), ServerPublicKey: enrollmentTestKey}
}

func replyEnrollment(w http.ResponseWriter, value protocol.EnrollmentResponse) {
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(value)
}

func TestEnrollmentFirstBootAndOfflineRestart(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	var calls atomic.Int32
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		calls.Add(1)
		value := enrollmentPayload(t, r, cfg)
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	sel := NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil)
	first, err := Enroll(context.Background(), cfg, sel)
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(filepath.Join(cfg.StateDir, "server_key.json"))
	if err != nil {
		t.Fatal(err)
	}
	stored, err := protocol.DecodeEnrollmentResponse(data)
	if err != nil || stored != first {
		t.Fatal("server identity was not saved")
	}
	if strings.Contains(string(data), cfg.ActivationCode) || strings.Contains(string(data), "seed") || strings.Contains(string(data), "private") {
		t.Fatal("receipt contains credentials")
	}
	before, err := os.ReadFile(filepath.Join(cfg.StateDir, "identity.json"))
	if err != nil {
		t.Fatal(err)
	}
	ts.Close()
	cfg.ActivationCode = ""
	second, err := Enroll(context.Background(), cfg, nil)
	if err != nil || second != first || calls.Load() != 1 {
		t.Fatalf("restart repeated enrollment or lost the receipt: %v", err)
	}
	after, err := os.ReadFile(filepath.Join(cfg.StateDir, "identity.json"))
	if err != nil || !bytes.Equal(before, after) {
		t.Fatal("restart replaced board identity")
	}
}

func TestEnrollmentLostResponseRetriesSameIdentity(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	var calls atomic.Int32
	keys := make(chan string, 2)
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		value := enrollmentPayload(t, r, cfg)
		keys <- value.PublicKey
		if calls.Add(1) == 1 {
			conn, _, err := w.(http.Hijacker).Hijack()
			if err != nil {
				t.Error(err)
				return
			}
			_ = conn.Close()
			return
		}
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	sel := NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil)
	if _, err := Enroll(context.Background(), cfg, sel); err == nil {
		t.Fatal("lost response counted as enrollment")
	}
	if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
		t.Fatal("lost response created a receipt")
	}
	if _, err := Enroll(context.Background(), cfg, sel); err != nil {
		t.Fatal(err)
	}
	if calls.Load() != 2 || <-keys != <-keys {
		t.Fatal("retry changed the persisted public key")
	}
}

func TestEnrollmentSaveFailureRetriesSameIdentity(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	path := filepath.Join(cfg.StateDir, "server_key.json")
	var calls atomic.Int32
	keys := make(chan string, 2)
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		value := enrollmentPayload(t, r, cfg)
		keys <- value.PublicKey
		if calls.Add(1) == 1 {
			if err := os.Mkdir(path, 0700); err != nil {
				t.Error(err)
			}
		}
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	sel := NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil)
	if _, err := Enroll(context.Background(), cfg, sel); err == nil {
		t.Fatal("failed receipt write counted as success")
	}
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if _, err := Enroll(context.Background(), cfg, sel); err != nil {
		t.Fatal(err)
	}
	if calls.Load() != 2 || <-keys != <-keys {
		t.Fatal("write failure rotated the board key")
	}
}

func TestEnrollmentRejectsUnsafeLocalState(t *testing.T) {
	t.Parallel()
	for _, kind := range []string{"corrupt receipt", "wrong board", "missing identity", "corrupt identity", "oversized receipt"} {
		t.Run(kind, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			idPath, receiptPath := filepath.Join(cfg.StateDir, "identity.json"), filepath.Join(cfg.StateDir, "server_key.json")
			id, _, err := identity.LoadOrCreate(idPath, time.Now())
			if err != nil {
				t.Fatal(err)
			}
			receipt := enrollmentResponse(id.PublicKeyBase64())
			if kind == "wrong board" {
				receipt.BoardID = strings.Repeat("f", 64)
			}
			data, err := json.Marshal(receipt)
			if err != nil {
				t.Fatal(err)
			}
			if kind == "corrupt receipt" {
				data = []byte("corrupt")
			}
			if kind == "oversized receipt" {
				data = []byte(strings.Repeat("x", protocol.MaxEnrollmentBytes+1))
			}
			if kind == "missing identity" {
				if err := os.Remove(idPath); err != nil {
					t.Fatal(err)
				}
			}
			if kind == "corrupt identity" {
				if err := os.WriteFile(idPath, []byte("corrupt"), 0600); err != nil {
					t.Fatal(err)
				}
			}
			if err := os.WriteFile(receiptPath, data, 0600); err != nil {
				t.Fatal(err)
			}
			var calls atomic.Int32
			ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) { calls.Add(1); w.WriteHeader(500) })
			_, err = Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
			if !errors.Is(err, errEnrollmentConfig) || calls.Load() != 0 {
				t.Fatal("unsafe local state triggered enrollment")
			}
			after, err := os.ReadFile(receiptPath)
			if err != nil || !bytes.Equal(data, after) {
				t.Fatal("unsafe receipt was overwritten")
			}
			if kind == "missing identity" {
				if _, err := os.Stat(idPath); !os.IsNotExist(err) {
					t.Fatal("lost identity was silently regenerated")
				}
			}
		})
	}
}
