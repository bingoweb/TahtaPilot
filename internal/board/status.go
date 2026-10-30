package board

import (
	"context"
	"encoding/json"
	"log/slog"
	"path/filepath"
	"runtime"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

const DaemonStatusPath = "/run/tahtapilot/status.json"
const DaemonStatusInterval = 30 * time.Second

// WriteStatus publishes the daemon's build version and current Unix timestamp atomically.
func WriteStatus(path string, at time.Time) error {
	data, err := json.Marshal(struct {
		Version string `json:"version"`
		At      int64  `json:"at"`
	}{Version: version.Version, At: at.Unix()})
	if err != nil {
		return err
	}
	return identity.WriteFileAtomic(path, append(data, '\n'), 0644)
}

func statusPath(stateDir string, dev bool) string {
	if dev || runtime.GOOS != "linux" {
		return filepath.Join(stateDir, "status.json")
	}
	return DaemonStatusPath
}

func runStatus(ctx context.Context, path string, log *slog.Logger) {
	write := func() {
		if err := WriteStatus(path, time.Now()); err != nil {
			log.Warn("daemon status write failed", "err", err)
		}
	}
	write()
	ticker := time.NewTicker(DaemonStatusInterval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			write()
		}
	}
}
