package board

import (
	"context"
	"io"
	"log/slog"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

func TestDaemonEnrollmentOnFirstBootOnly(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	dir, err := os.MkdirTemp("", "tp-enroll-")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = os.RemoveAll(dir) })
	cfg.IPCSocket = filepath.Join(dir, "s.sock")
	var calls atomic.Int32
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		calls.Add(1)
		// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
		if r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			return
		}
		value := enrollmentPayload(t, r, cfg)
		replyEnrollment(w, enrollmentResponse(value.PublicKey))
	})
	cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
	runUntilEnrollment(t, cfg)
	cfg.ActivationCode = ""
	runUntilEnrollment(t, cfg)
	if calls.Load() != 1 {
		t.Fatalf("daemon enrolled %d times", calls.Load())
	}
}

func runUntilEnrollment(t *testing.T, cfg config.Board) {
	t.Helper()
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := make(chan error, 1)
	ready := make(chan struct{}, 1)
	log := slog.New(enrollmentReadyLog{Handler: slog.NewTextHandler(io.Discard, nil), ready: ready})
	go func() { done <- (&Daemon{Cfg: cfg, Log: log}).Run(ctx) }()
	select {
	case err := <-done:
		t.Fatalf("daemon stopped before enrollment: %v", err)
	case <-time.After(3 * time.Second):
		t.Fatal("daemon never enrolled")
	case <-ready:
		if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); err != nil {
			t.Fatal("daemon reported enrollment before persistence")
		}
	}
	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(time.Second):
		t.Fatal("daemon ignored cancellation")
	}
}

type enrollmentReadyLog struct {
	slog.Handler
	ready chan struct{}
}

func (h enrollmentReadyLog) Handle(ctx context.Context, record slog.Record) error {
	if record.Message == "board enrollment ready" {
		select {
		case h.ready <- struct{}{}:
		default:
		}
	}
	return h.Handler.Handle(ctx, record)
}

func TestDaemonCancellationDuringEnrollmentIsClean(t *testing.T) {
	t.Parallel()
	cfg := enrollmentConfig(t)
	cfg.IPCSocket = shortSocketPath(t)
	started := make(chan struct{})
	ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
		// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.
		if r.URL.Path != "/v1/board/enroll" {
			http.NotFound(w, r)
			return
		}
		_ = enrollmentPayload(t, r, cfg)
		close(started)
		select {
		case <-r.Context().Done():
		case <-time.After(2 * time.Second):
		}
	})
	cfg.ServerURLs = []*url.URL{mustURL(t, ts.URL)}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := make(chan error, 1)
	go func() { done <- (&Daemon{Cfg: cfg, Log: slog.New(slog.NewTextHandler(io.Discard, nil))}).Run(ctx) }()
	select {
	case <-started:
	case <-time.After(3 * time.Second):
		t.Fatal("daemon did not start enrollment")
	}
	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatalf("normal cancellation failed: %v", err)
		}
	case <-time.After(time.Second):
		t.Fatal("daemon ignored enrollment cancellation")
	}
	if _, err := os.Stat(filepath.Join(cfg.StateDir, "server_key.json")); !os.IsNotExist(err) {
		t.Fatal("interrupted enrollment created a receipt")
	}
}
