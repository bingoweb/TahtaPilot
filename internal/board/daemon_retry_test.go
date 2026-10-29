package board

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"net"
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
)

func TestDaemonRetriesUnavailableServerAndKeepsIPC(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	cfg.Dev = true
	cfg.IPCSocket = shortSocketPath(t)
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := ln.Addr().String()
	_ = ln.Close()
	cfg.ServerURLs = []*url.URL{mustURL(t, "http://"+addr)}
	cancel, done, events := startRetryDaemon(t, cfg)
	for range 3 {
		awaitDaemonLog(t, done, events, "board enrollment retry scheduled", 7*time.Second)
	}
	before, err := os.ReadFile(filepath.Join(cfg.StateDir, "identity.json"))
	if err != nil {
		t.Fatal(err)
	}
	c, err := net.Dial("unix", cfg.IPCSocket)
	if err != nil {
		t.Fatalf("IPC unavailable before enrollment: %v", err)
	}
	defer c.Close()
	_ = c.SetDeadline(time.Now().Add(8 * time.Second))
	if _, err := io.WriteString(c, "{\"t\":\"hello\"}\n"); err != nil {
		t.Fatal(err)
	}
	reader := bufio.NewReader(c)
	assertIPCEnrollment(t, reader, "unregistered")
	ln, err = net.Listen("tcp", addr)
	if err != nil {
		t.Fatal(err)
	}
	ts := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/healthz" {
			_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
			return
		}
		// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
		if r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			return
		}
		value := enrollmentPayload(t, r, cfg)
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	}))
	_ = ts.Listener.Close()
	ts.Listener = ln
	ts.Start()
	defer ts.Close()
	awaitDaemonLog(t, done, events, "board enrollment ready", 7*time.Second)
	assertIPCEnrollment(t, reader, "registered")
	after, err := os.ReadFile(filepath.Join(cfg.StateDir, "identity.json"))
	if err != nil || !bytes.Equal(before, after) {
		t.Fatal("recovery replaced the persisted identity")
	}
	if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); err != nil {
		t.Fatal("recovery did not persist enrollment")
	}
	stopRetryDaemon(t, cancel, done)
}

func assertIPCEnrollment(t *testing.T, reader *bufio.Reader, state string) {
	t.Helper()
	line, err := reader.ReadBytes('\n')
	if err != nil {
		t.Fatal(err)
	}
	var frame map[string]any
	if err := json.Unmarshal(line, &frame); err != nil {
		t.Fatal(err)
	}
	if frame["t"] != "welcome" || frame["enrollment"] != state {
		t.Fatalf("expected %s enrollment, got %s", state, line)
	}
}

func TestDaemonCancellationDuringBackoff(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	cfg.IPCSocket = shortSocketPath(t)
	ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(503) }))
	defer ts.Close()
	cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
	cancel, done, events := startRetryDaemon(t, cfg)
	awaitDaemonLog(t, done, events, "board enrollment retry scheduled", time.Second)
	stopRetryDaemon(t, cancel, done)
}

func TestDaemonEnrollmentRecoversThroughFallback(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	cfg.IPCSocket = shortSocketPath(t)
	keys := make(chan string, 2)
	var primary *httptest.Server
	primary = enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
		if r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			return
		}
		value := enrollmentPayload(t, r, cfg)
		keys <- value.PublicKey
		c, _, err := w.(http.Hijacker).Hijack()
		if err != nil {
			t.Error(err)
			return
		}
		_ = primary.Listener.Close()
		_ = c.Close()
	})
	fallback := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
		if r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			return
		}
		value := enrollmentPayload(t, r, cfg)
		keys <- value.PublicKey
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	cfg.ServerURLs = []*url.URL{mustURL(t, primary.URL), mustURL(t, fallback.URL)}
	cancel, done, events := startRetryDaemon(t, cfg)
	awaitDaemonLog(t, done, events, "board enrollment ready", 3*time.Second)
	if len(keys) != 2 || <-keys != <-keys {
		t.Fatal("endpoint recovery failed or changed the board identity")
	}
	stopRetryDaemon(t, cancel, done)
}

func TestDaemonIPCListensDuringFirstHealthProbe(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	cfg.Dev = true
	cfg.IPCSocket = shortSocketPath(t)
	started := make(chan struct{}, 1)
	ts := httptest.NewServer(http.HandlerFunc(func(_ http.ResponseWriter, r *http.Request) {
		started <- struct{}{}
		<-r.Context().Done()
	}))
	t.Cleanup(ts.Close)
	cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
	cancel, done, _ := startRetryDaemon(t, cfg)
	select {
	case <-started:
	case err := <-done:
		t.Fatalf("daemon stopped before first probe: %v", err)
	case <-time.After(2 * time.Second):
		t.Fatal("first health probe did not start")
	}
	c, err := net.Dial("unix", cfg.IPCSocket)
	if err != nil {
		t.Fatalf("IPC is waiting for the health probe: %v", err)
	}
	defer c.Close()
	_ = c.SetDeadline(time.Now().Add(time.Second))
	_, _ = io.WriteString(c, "{\"t\":\"hello\"}\n")
	assertIPCEnrollment(t, bufio.NewReader(c), "unregistered")
	stopRetryDaemon(t, cancel, done)
}

func TestDaemonPermanentEnrollmentRejectionKeepsIPC(t *testing.T) {
	t.Parallel()
	for _, status := range []int{http.StatusUnauthorized, http.StatusForbidden} {
		t.Run(http.StatusText(status), func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			cfg.Dev = true
			cfg.IPCSocket = shortSocketPath(t)
			var calls atomic.Int32
			ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
				// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
				if r.URL.Path != "/v1/board/enroll" {
					http.NotFound(w, r)
					return
				}
				_ = enrollmentPayload(t, r, cfg)
				calls.Add(1)
				w.WriteHeader(status)
				_, _ = io.WriteString(w, cfg.ActivationCode)
			})
			cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
			cancel, done, events := startRetryDaemon(t, cfg)
			record := awaitDaemonLog(t, done, events, "board enrollment rejected; correct activation configuration and restart", time.Second)
			record.Attrs(func(attr slog.Attr) bool {
				if strings.Contains(attr.Value.String(), cfg.ActivationCode) {
					t.Error("activation code leaked to the permanent error log")
				}
				return true
			})
			c, err := net.Dial("unix", cfg.IPCSocket)
			if err != nil {
				t.Fatal(err)
			}
			defer c.Close()
			_ = c.SetDeadline(time.Now().Add(time.Second))
			_, _ = io.WriteString(c, "{\"t\":\"hello\"}\n")
			assertIPCEnrollment(t, bufio.NewReader(c), "unregistered")
			select {
			case err := <-done:
				t.Fatalf("permanent rejection stopped IPC: %v", err)
			case record := <-events:
				t.Fatalf("permanent rejection logged repeatedly: %s", record.Message)
			case <-time.After(1300 * time.Millisecond):
			}
			if calls.Load() != 1 {
				t.Fatalf("activation rejection retried %d times", calls.Load())
			}
			if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
				t.Fatal("rejected enrollment created a receipt")
			}
			stopRetryDaemon(t, cancel, done)
		})
	}
}

func TestDaemonConfigurationErrorsStopWithoutNetwork(t *testing.T) {
	t.Parallel()
	for _, kind := range []string{"empty endpoints", "invalid endpoint", "empty name", "empty code", "corrupt identity", "corrupt receipt"} {
		t.Run(kind, func(t *testing.T) {
			t.Parallel()
			cfg := enrollmentConfig(t)
			cfg.IPCSocket = shortSocketPath(t)
			var calls atomic.Int32
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
				calls.Add(1)
				w.WriteHeader(503)
			}))
			defer ts.Close()
			cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
			switch kind {
			case "empty endpoints":
				cfg.ServerURLs = nil
			case "invalid endpoint":
				cfg.ServerURLs[0].User = url.User(cfg.ActivationCode)
			case "empty name":
				cfg.BoardName = " "
			case "empty code":
				cfg.ActivationCode = ""
			case "corrupt identity":
				if err := os.WriteFile(filepath.Join(cfg.StateDir, "identity.json"), []byte("corrupt"), 0600); err != nil {
					t.Fatal(err)
				}
			case "corrupt receipt":
				if err := os.WriteFile(filepath.Join(cfg.StateDir, "server_key.json"), []byte("corrupt"), 0600); err != nil {
					t.Fatal(err)
				}
			}
			_, done, _ := startRetryDaemon(t, cfg)
			select {
			case err := <-done:
				if err == nil || strings.Contains(err.Error(), "fixture-only-activation-code") {
					t.Fatal("configuration error missing or exposed credentials")
				}
			case <-time.After(time.Second):
				t.Fatal("daemon retried invalid local configuration")
			}
			if calls.Load() != 0 {
				t.Fatal("invalid configuration contacted the server")
			}
		})
	}
}

func TestEnrollmentRetryDelayPolicy(t *testing.T) {
	for attempt, base := range []time.Duration{time.Second, 2 * time.Second, 4 * time.Second, 8 * time.Second, 16 * time.Second, 32 * time.Second, time.Minute, time.Minute} {
		for _, sample := range []float64{0, 0.5, 1} {
			delay := enrollmentRetryDelay(attempt, sample)
			if delay < base*8/10 || delay > base*12/10 || (sample == 0.5 && delay != base) {
				t.Fatalf("attempt %d: delay %s violates exponential cap or jitter", attempt, delay)
			}
		}
	}
	if delay := enrollmentRetryDelay(10000, 0.5); delay != time.Minute {
		t.Fatalf("long outage overflowed the backoff: %s", delay)
	}
}

type daemonEventLog struct {
	slog.Handler
	events chan slog.Record
}

func (h daemonEventLog) Handle(ctx context.Context, record slog.Record) error {
	select {
	case h.events <- record.Clone():
	default:
	}
	return h.Handler.Handle(ctx, record)
}

func startRetryDaemon(t *testing.T, cfg config.Board) (context.CancelFunc, <-chan error, <-chan slog.Record) {
	t.Helper()
	ctx, cancel := context.WithCancel(context.Background())
	done, stopped := make(chan error, 1), make(chan struct{})
	events := make(chan slog.Record, 100)
	log := slog.New(daemonEventLog{Handler: slog.NewTextHandler(io.Discard, nil), events: events})
	go func() {
		defer close(stopped)
		done <- (&Daemon{Cfg: cfg, Log: log}).Run(ctx)
	}()
	t.Cleanup(func() {
		cancel()
		select {
		case <-stopped:
		case <-time.After(time.Second):
			t.Error("daemon cleanup ignored cancellation")
		}
	})
	return cancel, done, events
}

func awaitDaemonLog(t *testing.T, done <-chan error, events <-chan slog.Record, message string, timeout time.Duration) slog.Record {
	t.Helper()
	timer := time.NewTimer(timeout)
	defer timer.Stop()
	for {
		select {
		case err := <-done:
			t.Fatalf("daemon stopped before %q: %v", message, err)
		case <-timer.C:
			t.Fatalf("daemon never logged %q", message)
		case record := <-events:
			if record.Message == message {
				return record
			}
		}
	}
}

func stopRetryDaemon(t *testing.T, cancel context.CancelFunc, done <-chan error) {
	t.Helper()
	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(time.Second):
		t.Fatal("daemon cancellation took more than one second")
	}
}
