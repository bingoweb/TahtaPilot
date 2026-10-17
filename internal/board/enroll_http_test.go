package board

import (
	"context"
	"errors"
	"fmt"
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

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func TestEnrollmentRejectsBadResponses(t *testing.T) {
	t.Parallel()
	for _, kind := range []string{"unauthorized", "rate limited", "server failure", "malformed", "extra field", "wrong board", "wrong key", "oversized", "wrong media"} {
		t.Run(kind, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
				value := enrollmentPayload(t, r, cfg)
				reply := enrollmentResponse(value.PublicKey)
				w.Header().Set("Content-Type", "application/json")
				switch kind {
				case "unauthorized":
					w.WriteHeader(401)
					_, _ = io.WriteString(w, cfg.ActivationCode)
				case "rate limited":
					w.WriteHeader(429)
				case "server failure":
					w.WriteHeader(503)
				case "malformed":
					_, _ = io.WriteString(w, "{")
				case "extra field":
					_, _ = fmt.Fprintf(w, `{"boardId":%q,"serverPublicKey":%q,"unexpected":true}`, reply.BoardID, reply.ServerPublicKey)
				case "wrong board":
					reply.BoardID = strings.Repeat("f", 64)
					replyEnrollment(w, reply)
				case "wrong key":
					reply.ServerPublicKey = "bad"
					replyEnrollment(w, reply)
				case "oversized":
					_, _ = io.WriteString(w, strings.Repeat("x", protocol.MaxEnrollmentBytes+1))
				case "wrong media":
					w.Header().Set("Content-Type", "text/html")
					_, _ = io.WriteString(w, "<html>blocked</html>")
				}
			})
			_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
			if err == nil {
				t.Fatal("invalid response accepted")
			}
			if strings.Contains(err.Error(), cfg.ActivationCode) {
				t.Fatal("upstream response leaked the activation code into an error")
			}
			if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
				t.Fatal("invalid response created a receipt")
			}
		})
	}
}

func TestEnrollmentRedirectCannotForwardCredentials(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	var forwarded atomic.Int32
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { forwarded.Add(1); w.WriteHeader(500) }))
	defer target.Close()
	source := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, target.URL, http.StatusTemporaryRedirect)
	})
	var callerRedirects atomic.Int32
	client := &http.Client{CheckRedirect: func(*http.Request, []*http.Request) error { callerRedirects.Add(1); return nil }}
	_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, source.URL)}, client))
	if err == nil || forwarded.Load() != 0 {
		t.Fatal("enrollment credentials followed an HTTP redirect")
	}
	if callerRedirects.Load() != 0 || client.Timeout != 0 {
		t.Fatal("selector mutated or used the caller's redirect policy")
	}
	_ = client.CheckRedirect(nil, nil)
	if callerRedirects.Load() != 1 {
		t.Fatal("caller's redirect policy was overwritten")
	}
}

func TestEnrollmentHonorsCallerDeadline(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		_ = enrollmentPayload(t, r, cfg)
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(200)
		w.(http.Flusher).Flush()
		select {
		case <-r.Context().Done():
		case <-time.After(2 * time.Second):
		}
	})
	ctx, cancel := context.WithTimeout(context.Background(), 100*time.Millisecond)
	defer cancel()
	_, err := Enroll(ctx, cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("deadline not preserved: %v", err)
	}
	if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
		t.Fatal("deadline created a receipt")
	}
}

func TestSelectorRequiresTahtaPilotIdentity(t *testing.T) {
	t.Parallel()
	for _, body := range []string{`{"ok":true,"service":"another-app"}`, `{"ok":false,"product":"tahtapilot"}`, "<html>login</html>", strings.Repeat("x", 4097)} {
		t.Run(fmt.Sprintf("body-%d", len(body)), func(t *testing.T) {
			t.Parallel()
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { _, _ = io.WriteString(w, body) }))
			defer ts.Close()
			sel := NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil)
			if _, err := sel.Select(context.Background()); !errors.Is(err, ErrNoEndpoint) {
				t.Fatal("HTTP 200 from a different product was accepted")
			}
		})
	}
}

func TestSelectorCannotFollowRedirects(t *testing.T) {
	t.Parallel()
	var calls atomic.Int32
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		calls.Add(1)
		_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
	}))
	defer target.Close()
	source := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { http.Redirect(w, r, target.URL, 302) }))
	defer source.Close()
	if _, err := NewEndpointSelector([]*url.URL{mustURL(t, source.URL)}, nil).Select(context.Background()); err == nil || calls.Load() != 0 {
		t.Fatal("health check left the configured endpoint via a redirect")
	}
}
