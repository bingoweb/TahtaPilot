package server

import (
	"bytes"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func authFixture(t *testing.T) (*Server, *identity.Identity, string, *time.Time) {
	t.Helper()
	// An already-running server must still accept the full +/-180s skew.
	now := time.Date(2026, 10, 17, 11, 57, 0, 0, time.UTC)
	cfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	cfg.DBPath = filepath.Join(t.TempDir(), "server.db")
	cfg.ActivationCode = "test-only-activation"
	s, err := New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), func() time.Time { return now })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = s.Close() })
	now = now.Add(3 * time.Minute)
	id, err := identity.Generate(now)
	if err != nil {
		t.Fatal(err)
	}
	r := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.1")
	if r.Code != http.StatusOK {
		t.Fatalf("enroll: %d %s", r.Code, r.Body.String())
	}
	reply, err := protocol.DecodeEnrollmentResponse(r.Body.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	return s, id, reply.BoardID, &now
}

func enroll(t *testing.T, s *Server, value protocol.EnrollmentRequest, ip string) *httptest.ResponseRecorder {
	t.Helper()
	body, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	r := httptest.NewRequest("POST", "/v1/board/enroll", bytes.NewReader(body))
	r.Header.Set("Content-Type", "application/json")
	r.Header.Set("CF-Connecting-IP", ip)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	return w
}

func signed(id *identity.Identity, board string, now time.Time) *http.Request {
	body := []byte(`{"items":[]}`)
	r := httptest.NewRequest("POST", "/v1/board/invite", bytes.NewReader(body))
	ts, sig := reqsign.Sign(id.Private, r.Method, r.URL.RequestURI(), now, body)
	r.Header.Set(reqsign.HeaderBoard, board)
	r.Header.Set(reqsign.HeaderTime, ts)
	r.Header.Set(reqsign.HeaderSig, sig)
	return r
}

func TestEnrollmentPersistsAndRetries(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	sum := sha256.Sum256(id.Public)
	if board != hex.EncodeToString(sum[:]) {
		t.Fatal("unstable board id")
	}
	r := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Changed"}, "203.0.113.2")
	reply, err := protocol.DecodeEnrollmentResponse(r.Body.Bytes())
	if err != nil || reply.BoardID != board {
		t.Fatalf("retry: %d %v", r.Code, err)
	}
	serverKey, err := base64.RawURLEncoding.DecodeString(reply.ServerPublicKey)
	if err != nil || len(serverKey) != ed25519.PublicKeySize {
		t.Fatal("missing server public key")
	}
	var name string
	var enrolled int64
	if err := s.db.QueryRow("SELECT name, enrolled_at FROM boards WHERE id = ?", board).Scan(&name, &enrolled); err != nil {
		t.Fatal(err)
	}
	if name != "Board" || enrolled != now.Unix() {
		t.Fatal("retry changed existing enrollment")
	}
	if strings.Contains(r.Body.String(), "seed") || strings.Contains(r.Body.String(), "private") {
		t.Fatal("private key in enrollment response")
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	next, err := New(s.cfg, s.log, s.now)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = next.Close() })
	r = enroll(t, next, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.3")
	after, err := protocol.DecodeEnrollmentResponse(r.Body.Bytes())
	if err != nil || after != reply {
		t.Fatal("restart changed board or server key")
	}
}

func TestBoardRequestAuthentication(t *testing.T) {
	t.Parallel()
	for _, tt := range []struct {
		name   string
		offset time.Duration
		mutate func(*http.Request)
		want   int
	}{
		{"valid", 0, nil, 400},
		{"unsigned", 0, func(r *http.Request) { r.Header = http.Header{} }, 401},
		{"wrong signature", 0, func(r *http.Request) {
			r.Header.Set(reqsign.HeaderSig, base64.RawURLEncoding.EncodeToString(make([]byte, 64)))
		}, 401},
		{"unknown board", 0, func(r *http.Request) { r.Header.Set(reqsign.HeaderBoard, strings.Repeat("f", 64)) }, 401},
		{"181 seconds old", -181 * time.Second, nil, 401},
		{"181 seconds ahead", 181 * time.Second, nil, 401},
		{"180 seconds old", -180 * time.Second, nil, 400},
		{"180 seconds ahead", 180 * time.Second, nil, 400},
		{"tampered body", 0, func(r *http.Request) { r.Body = io.NopCloser(strings.NewReader(`{"items":[1]}`)) }, 401},
		{"tampered path", 0, func(r *http.Request) { r.URL.Path = "/v1/board/events" }, 401},
		{"tampered query", 0, func(r *http.Request) { r.URL.RawQuery = "cursor=2" }, 401},
		{"duplicate header", 0, func(r *http.Request) { r.Header.Add(reqsign.HeaderTime, r.Header.Get(reqsign.HeaderTime)) }, 401},
	} {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			s, id, board, now := authFixture(t)
			r := signed(id, board, now.Add(tt.offset))
			if tt.mutate != nil {
				tt.mutate(r)
			}
			w := httptest.NewRecorder()
			s.Handler().ServeHTTP(w, r)
			if w.Code != tt.want {
				t.Fatalf("status=%d body=%s; want %d", w.Code, w.Body.String(), tt.want)
			}
		})
	}
}

func TestLastSeenThrottled(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	first := *now
	requestAt := func(at time.Time, want int64) {
		t.Helper()
		*now = at
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, signed(id, board, at))
		if w.Code != http.StatusBadRequest {
			t.Fatalf("signed request at %v: status=%d body=%s", at, w.Code, w.Body.String())
		}
		var seen int64
		if err := s.db.QueryRow("SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&seen); err != nil {
			t.Fatal(err)
		}
		if seen != want {
			t.Fatalf("last_seen_at at %v = %d; want %d", at, seen, want)
		}
	}
	requestAt(first, first.Unix())
	requestAt(first.Add(10*time.Second), first.Unix())
	requestAt(first.Add(31*time.Second), first.Add(31*time.Second).Unix())
}

func TestReplayIsAtomicAndCanonical(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	h := s.withBoardAuth(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		data, err := io.ReadAll(r.Body)
		if err != nil || string(data) != `{"items":[]}` || authenticatedBoard(r) != board {
			t.Error("middleware lost body or board context")
		}
		w.WriteHeader(200)
	}))
	var successes atomic.Int32
	var wg sync.WaitGroup
	for range 16 {
		wg.Add(1)
		go func() {
			defer wg.Done()
			w := httptest.NewRecorder()
			h.ServeHTTP(w, signed(id, board, *now))
			if w.Code == 200 {
				successes.Add(1)
			} else if w.Code != 401 {
				t.Errorf("concurrent status %d", w.Code)
			}
		}()
	}
	wg.Wait()
	if successes.Load() != 1 {
		t.Fatalf("accepted identical request %d times", successes.Load())
	}
	for _, ts := range []string{"+" + strconv.FormatInt(now.Unix(), 10), "0" + strconv.FormatInt(now.Unix(), 10)} {
		r := signed(id, board, *now)
		r.Header.Set(reqsign.HeaderTime, ts)
		w := httptest.NewRecorder()
		h.ServeHTTP(w, r)
		if w.Code != 401 {
			t.Fatal("alternate timestamp spelling bypassed replay cache")
		}
	}
	r := signed(id, board, *now)
	sig := r.Header.Get(reqsign.HeaderSig)
	alphabet := "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
	last := strings.IndexByte(alphabet, sig[len(sig)-1])
	r.Header.Set(reqsign.HeaderSig, sig[:len(sig)-1]+string(alphabet[last+1]))
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	if w.Code != 401 {
		t.Fatal("base64 padding-bit alias bypassed replay cache")
	}
}

func TestFutureReplayRetainedForSixMinutes(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	at := now.Add(180 * time.Second)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, at))
	if w.Code != 400 {
		t.Fatalf("initial status %d", w.Code)
	}
	*now = now.Add(6 * time.Minute)
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, at))
	if w.Code != 401 {
		t.Fatal("replay accepted at skew/retention boundary")
	}
}

func TestEnrollmentRateUsesCloudflareIP(t *testing.T) {
	t.Parallel()
	s, id, _, _ := authFixture(t)
	for i := range 6 {
		r := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: "wrong", PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.8")
		want := 401
		if i == 5 {
			want = 429
		}
		if r.Code != want {
			t.Fatalf("attempt %d=%d; want %d", i, r.Code, want)
		}
	}
	r := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.9")
	if r.Code != 200 {
		t.Fatal("another CF client was blocked by loopback address")
	}
	s.cfg.ActivationCode = ""
	r = enroll(t, s, protocol.EnrollmentRequest{PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.9")
	if r.Code != 503 {
		t.Fatal("empty server activation code enabled enrollment")
	}
}

func TestNonceQueryAcceptedAndReplayStillRejected(t *testing.T) {
	s, id, board, now := authFixture(t)
	var body []byte
	r := httptest.NewRequest("POST", "/v1/board/invite?n=abcdefghijklmnop", bytes.NewReader(body))
	ts, sig := reqsign.Sign(id.Private, r.Method, r.URL.RequestURI(), *now, body)
	r.Header.Set(reqsign.HeaderBoard, board)
	r.Header.Set(reqsign.HeaderTime, ts)
	r.Header.Set(reqsign.HeaderSig, sig)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != http.StatusOK {
		t.Fatalf("first: %d %s", w.Code, w.Body.String())
	}
	r = httptest.NewRequest("POST", "/v1/board/invite?n=abcdefghijklmnop", bytes.NewReader(body))
	r.Header.Set(reqsign.HeaderBoard, board)
	r.Header.Set(reqsign.HeaderTime, ts)
	r.Header.Set(reqsign.HeaderSig, sig)
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != http.StatusUnauthorized {
		t.Fatalf("replay: %d", w.Code)
	}
}
