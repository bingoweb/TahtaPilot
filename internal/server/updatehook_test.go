package server

import (
	"bytes"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

const hookTestSecret = "test-only-hook-secret-at-least-32-characters"

func signedHook(t *testing.T, s *Server, event string, body []byte, signature, ip string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(http.MethodPost, "/v1/update/hook", bytes.NewReader(body))
	req.Header.Set("X-GitHub-Event", event)
	if ip != "" {
		req.Header.Set("CF-Connecting-IP", ip)
	}
	if signature == "valid" {
		mac := hmac.New(sha256.New, []byte(hookTestSecret))
		_, _ = mac.Write(body)
		signature = "sha256=" + hex.EncodeToString(mac.Sum(nil))
	}
	if signature != "" {
		req.Header.Set("X-Hub-Signature-256", signature)
	}
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, req)
	return w
}

func TestHookDisabledWithoutSecret(t *testing.T) {
	s, _, _, _ := authFixture(t)
	w := signedHook(t, s, "ping", []byte("{}"), "", "192.0.2.11")
	if w.Code != http.StatusNotFound {
		t.Fatalf("disabled hook status = %d, want 404", w.Code)
	}
}

func TestHookRejectsBadSignature(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	body := []byte(`{"action":"published","release":{"tag_name":"v0.023"}}`)
	for _, signature := range []string{"", "sha256=" + strings.Repeat("0", 64), "sha256=" + strings.Repeat("A", 64), "sha256=" + strings.Repeat("a", 64) + "Z"} {
		w := signedHook(t, s, "release", body, signature, "192.0.2.12")
		if w.Code != http.StatusUnauthorized || !strings.Contains(w.Body.String(), `"bad_signature"`) {
			t.Fatalf("signature %q: %d, %s", signature, w.Code, w.Body.String())
		}
	}
	if s.updateSignal.Load() != 0 {
		t.Fatal("unsigned release triggered boards")
	}
}

func TestHookPingNoSignal(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	w := signedHook(t, s, "ping", []byte(`{"zen":"ready"}`), "valid", "192.0.2.13")
	if w.Code != http.StatusNoContent || s.updateSignal.Load() != 0 {
		t.Fatalf("ping: status %d, signal %d", w.Code, s.updateSignal.Load())
	}
}

func TestHookReleaseSignalsAndWakesPolls(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	s.cfg.PollHold = 3 * time.Second
	responses := make(chan *httptest.ResponseRecorder, 1)
	go func() {
		responses <- pollSigned(t, s, id, board, *clock, http.MethodGet, "/v1/board/poll?cursor=0&model=2", nil)
	}()
	waitUntil := time.After(time.Second)
	for {
		s.hub.mu.Lock()
		_, waiting := s.hub.waiters[board]
		s.hub.mu.Unlock()
		if waiting {
			break
		}
		select {
		case <-waitUntil:
			t.Fatal("signed poll did not register a waiter")
		case <-time.After(time.Millisecond):
		}
	}
	started := time.Now()
	payload := []byte(`{"action":"published","release":{"tag_name":"v0.023","name":"ignored"}}`)
	hook := signedHook(t, s, "release", payload, "valid", "192.0.2.14")
	if hook.Code != http.StatusNoContent {
		t.Fatalf("release hook = %d: %s", hook.Code, hook.Body.String())
	}
	select {
	case w := <-responses:
		if time.Since(started) >= time.Second {
			t.Fatal("poll did not wake within one second")
		}
		if w.Code != http.StatusOK {
			t.Fatalf("poll status %d: %s", w.Code, w.Body.String())
		}
		verifyPollSigned(t, s, id, board, http.MethodGet, "/v1/board/poll?cursor=0&model=2", *clock, nil, w)
		var got protocol.PollResponse
		if err := json.Unmarshal(w.Body.Bytes(), &got); err != nil || got.Update <= 0 || got.Update != s.updateSignal.Load() {
			t.Fatalf("signed poll update = %+v: %v", got, err)
		}
	case <-time.After(time.Second):
		t.Fatal("release did not wake waiting poll within one second")
	}
}

func TestHookIgnoresOtherTagsAndActions(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	for _, tc := range []struct {
		event, action, tag string
	}{
		{"release", "deleted", "v0.023"},
		{"release", "prereleased", "v0.023"},
		{"release", "published", "kanal-test"},
		{"release", "edited", "v0.23"},
		{"push", "published", "v0.023"},
	} {
		body, err := json.Marshal(map[string]any{"action": tc.action, "release": map[string]any{"tag_name": tc.tag}})
		if err != nil {
			t.Fatal(err)
		}
		w := signedHook(t, s, tc.event, body, "valid", "192.0.2.15")
		if w.Code != http.StatusNoContent || s.updateSignal.Load() != 0 {
			t.Fatalf("%+v: status %d, signal %d", tc, w.Code, s.updateSignal.Load())
		}
	}
}

func TestHookRateLimit(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	for i := range 31 {
		w := signedHook(t, s, "ping", []byte("{}"), "valid", "192.0.2.16")
		want := http.StatusNoContent
		if i == 30 {
			want = http.StatusTooManyRequests
		}
		if w.Code != want {
			t.Fatalf("request %d status %d want %d", i, w.Code, want)
		}
	}
	if w := signedHook(t, s, "ping", []byte("{}"), "valid", "192.0.2.17"); w.Code != http.StatusNoContent {
		t.Fatalf("another IP was limited: %d", w.Code)
	}
}

func TestHookSecretNeverLogged(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	var logs bytes.Buffer
	s.log = slog.New(slog.NewTextHandler(&logs, nil))
	body := []byte(`{"action":"released","release":{"tag_name":"v0.023"},"private":"rawOnlyMarker"}`)
	mac := hmac.New(sha256.New, []byte(hookTestSecret))
	_, _ = mac.Write(body)
	sig := "sha256=" + hex.EncodeToString(mac.Sum(nil))
	w := signedHook(t, s, "release", body, sig, "192.0.2.18")
	if w.Code != http.StatusNoContent {
		t.Fatalf("release status = %d", w.Code)
	}
	for _, forbidden := range []string{hookTestSecret, "rawOnlyMarker", sig, string(body)} {
		if strings.Contains(logs.String(), forbidden) {
			t.Fatal("secret, signature or raw body appeared in webhook logs")
		}
	}
	if !strings.Contains(logs.String(), "update hook") || !strings.Contains(logs.String(), "released") || !strings.Contains(logs.String(), "v0.023") {
		t.Fatalf("safe webhook metadata not logged: %q", logs.String())
	}
}

func TestHookBodyBound(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.UpdateHookSecret = hookTestSecret
	w := signedHook(t, s, "release", bytes.Repeat([]byte("x"), (1<<20)+1), "valid", "192.0.2.19")
	if w.Code != http.StatusRequestEntityTooLarge || s.updateSignal.Load() != 0 {
		t.Fatalf("oversize body status %d, signal %d", w.Code, s.updateSignal.Load())
	}
}
