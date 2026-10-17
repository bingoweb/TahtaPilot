package board

import (
	"context"
	"fmt"
	"io"
	"log"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"sync/atomic"
	"testing"
)

func TestEnrollmentRejectsUnsafeEndpoints(t *testing.T) {
	t.Parallel()
	for _, suffix := range []string{"/nested", "?secret=fixture-only-activation-code", "#fragment", "userinfo", "http://example.test", "nil"} {
		t.Run(suffix, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			var calls atomic.Int32
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
				calls.Add(1)
				_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
			}))
			defer ts.Close()
			var u *url.URL
			switch suffix {
			case "nil":
			case "userinfo":
				u = mustURL(t, ts.URL)
				u.User = url.User(cfg.ActivationCode)
			case "http://example.test":
				u = mustURL(t, suffix)
			default:
				u = mustURL(t, ts.URL+suffix)
			}
			_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{u}, nil))
			if err == nil || calls.Load() != 0 || strings.Contains(err.Error(), cfg.ActivationCode) {
				t.Fatal("unsafe endpoint was contacted or exposed credentials")
			}
		})
	}
}

func TestEnrollmentKeepsSystemTLSVerification(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	var calls atomic.Int32
	ts := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		calls.Add(1)
		_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
	}))
	ts.Config.ErrorLog = log.New(io.Discard, "", 0)
	ts.StartTLS()
	defer ts.Close()
	_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
	if err == nil || calls.Load() != 0 {
		t.Fatal("untrusted TLS certificate was accepted")
	}
}

func TestEnrollmentRejectsInvalidLocalConfiguration(t *testing.T) {
	t.Parallel()
	for _, code := range []string{"", strings.Repeat("x", 257)} {
		t.Run(fmt.Sprintf("code-length-%d", len(code)), func(t *testing.T) {
			cfg := enrollmentConfig(t)
			cfg.ActivationCode = code
			var calls atomic.Int32
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { calls.Add(1); w.WriteHeader(500) }))
			defer ts.Close()
			_, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil))
			if err == nil || calls.Load() != 0 {
				t.Fatal("invalid configuration sent a network request")
			}
		})
	}
}
