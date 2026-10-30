package board

import (
	"errors"
	"log/slog"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"sync"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const BoardUpdateSignalPath = "/run/tahtapilot/update-now"

// updateSignalWriter only publishes a decimal wake-up marker. It never runs
// an updater or trusts a package URL obtained from the long-poll response.
type updateSignalWriter struct {
	path           string
	log            *slog.Logger
	mu             sync.Mutex
	loggedFailures map[int64]struct{}
}

func newUpdateSignalWriter(path string, log *slog.Logger) *updateSignalWriter {
	if log == nil {
		log = slog.Default()
	}
	return &updateSignalWriter{path: path, log: log}
}

func updateSignalPath(stateDir string, dev bool) string {
	if dev || runtime.GOOS != "linux" {
		return filepath.Join(stateDir, "update-now")
	}
	return BoardUpdateSignalPath
}

// Notify writes once per changed value; errors are logged once per value but
// never returned to the long-poll loop.
func (w *updateSignalWriter) Notify(value int64) {
	if w == nil || value <= 0 {
		return
	}
	w.mu.Lock()
	defer w.mu.Unlock()
	raw, err := os.ReadFile(w.path)
	if err != nil && !errors.Is(err, os.ErrNotExist) {
		w.warnOnce(value, err)
		return
	}
	valueText := strconv.FormatInt(value, 10)
	if string(raw) == valueText {
		return
	}
	if err := identity.WriteFileAtomic(w.path, []byte(valueText), 0644); err != nil {
		w.warnOnce(value, err)
	}
}

func (w *updateSignalWriter) warnOnce(value int64, err error) {
	if w.loggedFailures == nil {
		w.loggedFailures = make(map[int64]struct{})
	}
	if _, exists := w.loggedFailures[value]; exists {
		return
	}
	w.loggedFailures[value] = struct{}{}
	w.log.Warn("update signal write failed", "value", value, "err", err)
}
