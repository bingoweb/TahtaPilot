package board

import (
	"context"
	"io"
	"log/slog"
	"net/url"
	"os"
	"path/filepath"
	"testing"
)

func TestRunReturnsOnlyAfterStatusWriterStopped(t *testing.T) {
	for i := 0; i < 50; i++ {
		cfg := enrollmentConfig(t)
		cfg.Dev = true
		cfg.IPCSocket = shortSocketPath(t)
		cfg.ServerURLs = []*url.URL{mustURL(t, "http://127.0.0.1:1")}
		cfg.ActivationCode = ""
		d := Daemon{Cfg: cfg, Log: slog.New(slog.NewTextHandler(io.Discard, nil))}
		if err := d.Run(context.Background()); err == nil {
			t.Fatalf("iteration %d: expected configuration error", i)
		}
		if _, err := os.Stat(filepath.Join(cfg.StateDir, "status.json")); err != nil {
			t.Fatalf("iteration %d: status writer did not finish: %v", i, err)
		}
		if err := os.RemoveAll(cfg.StateDir); err != nil {
			t.Fatalf("iteration %d: remove state directory: %v", i, err)
		}
	}
}
