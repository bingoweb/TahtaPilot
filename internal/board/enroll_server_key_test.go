package board

import (
	"bytes"
	"context"
	"encoding/base64"
	"errors"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

func TestEnrollmentWithoutValidAnchorDoesNotContactServer(t *testing.T) {
	t.Parallel()
	for _, key := range []string{"", "invalid"} {
		t.Run(key, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			cfg.Dev = true
			cfg.ServerPublicKey = key
			var calls atomic.Int32
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
				calls.Add(1)
				w.WriteHeader(500)
			}))
			defer ts.Close()
			_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
			if !errors.Is(err, errEnrollmentConfig) || calls.Load() != 0 {
				t.Fatal("invalid trust anchor did not fail before network access")
			}
			for _, name := range []string{"identity.json", "server_key.json"} {
				if _, err := os.Stat(filepath.Join(cfg.StateDir, name)); !os.IsNotExist(err) {
					t.Fatal("invalid trust anchor wrote local state")
				}
			}
		})
	}
}

func TestEnrollmentRequiresExpectedServerKey(t *testing.T) {
	t.Parallel()
	for _, correct := range []bool{false, true} {
		name := "wrong key"
		if correct {
			name = "correct key"
		}
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			var calls atomic.Int32
			ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
				calls.Add(1)
				value := enrollmentPayload(t, r, cfg)
				reply := enrollmentResponse(value.PublicKey)
				if !correct {
					raw := make([]byte, 32)
					raw[0] = 1
					reply.ServerPublicKey = base64.RawURLEncoding.EncodeToString(raw)
				}
				replyEnrollment(w, reply)
			})
			values := map[string]string{"TP_SERVER_PUBKEY": enrollmentTestKey, "TP_SERVER_URLS": ts.URL, "TP_STATE_DIR": cfg.StateDir, "TP_BOARD_NAME": cfg.BoardName, "TP_ACTIVATION_CODE": cfg.ActivationCode}
			var err error
			cfg, err = config.LoadBoard(func(name string) string { return values[name] })
			if err != nil {
				t.Fatal(err)
			}
			_, err = Enroll(context.Background(), cfg, NewEndpointSelector(cfg.ServerURLs, nil))
			if correct && err != nil {
				t.Fatal(err)
			}
			if !correct {
				if !errors.Is(err, errEnrollmentConfig) {
					t.Fatalf("substituted server key was not rejected: %v", err)
				}
				if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
					t.Fatal("wrong server key created a receipt")
				}
			}
			if calls.Load() != 1 {
				t.Fatal("server key check retried registration")
			}
		})
	}
}

func TestEnrollmentRechecksPinnedKeyOnOfflineRestart(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		value := enrollmentPayload(t, r, cfg)
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	values := map[string]string{"TP_SERVER_PUBKEY": enrollmentTestKey, "TP_SERVER_URLS": ts.URL, "TP_STATE_DIR": cfg.StateDir, "TP_BOARD_NAME": cfg.BoardName, "TP_ACTIVATION_CODE": cfg.ActivationCode}
	loaded, err := config.LoadBoard(func(name string) string { return values[name] })
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Enroll(context.Background(), loaded, NewEndpointSelector(loaded.ServerURLs, nil)); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(cfg.StateDir, "server_key.json")
	before, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	ts.Close()
	values["TP_ACTIVATION_CODE"] = ""
	raw := make([]byte, 32)
	raw[0] = 1
	values["TP_SERVER_PUBKEY"] = base64.RawURLEncoding.EncodeToString(raw)
	loaded, err = config.LoadBoard(func(name string) string { return values[name] })
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Enroll(context.Background(), loaded, nil); !errors.Is(err, errEnrollmentConfig) {
		t.Fatalf("cached receipt overrode the expected server key: %v", err)
	}
	after, err := os.ReadFile(path)
	if err != nil || !bytes.Equal(before, after) {
		t.Fatal("server key mismatch overwrote the existing receipt")
	}
}

func TestEnrollmentKeyMismatchRemainsPermanentWithWrongBoardID(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		value := enrollmentPayload(t, r, cfg)
		reply := enrollmentResponse(value.PublicKey)
		reply.BoardID = strings.Repeat("f", 64)
		raw := make([]byte, 32)
		raw[0] = 1
		reply.ServerPublicKey = base64.RawURLEncoding.EncodeToString(raw)
		replyEnrollment(w, reply)
	})
	_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
	if !errors.Is(err, errEnrollmentConfig) {
		t.Fatalf("wrong board ID masked a permanent server key mismatch: %v", err)
	}
}
