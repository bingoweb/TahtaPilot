package board

import (
	"context"
	"encoding/json"
	"log/slog"
	"path/filepath"
	"runtime"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

const DaemonStatusPath = "/run/tahtapilot/status.json"
const DaemonStatusInterval = 30 * time.Second

func initialInUse(snapshot []byte) bool {
	var state map[string]json.RawMessage
	if json.Unmarshal(snapshot, &state) != nil || state == nil {
		return false
	}
	var controller map[string]json.RawMessage
	return json.Unmarshal(state["controller"], &controller) == nil && controller != nil
}

type useTracker struct {
	mu      sync.Mutex
	inUse   bool
	changed chan struct{}
}

func (u *useTracker) Set(v bool) {
	u.mu.Lock()
	changed := u.inUse != v
	u.inUse = v
	u.mu.Unlock()
	if changed {
		select {
		case u.changed <- struct{}{}:
		default:
		}
	}
}

func (u *useTracker) Get() bool {
	u.mu.Lock()
	defer u.mu.Unlock()
	return u.inUse
}

// WriteStatus publishes the daemon's build version and current Unix timestamp atomically.
func WriteStatus(path string, at time.Time, inUse bool) error {
	data, err := json.Marshal(struct {
		Version string `json:"version"`
		At      int64  `json:"at"`
		InUse   bool   `json:"inUse"`
	}{Version: version.Version, At: at.Unix(), InUse: inUse})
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

func runStatus(ctx context.Context, path string, log *slog.Logger, use *useTracker) {
	write := func() {
		if err := WriteStatus(path, time.Now(), use.Get()); err != nil {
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
		case <-use.changed:
			write()
		}
	}
}
