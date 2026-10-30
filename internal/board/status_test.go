package board

import (
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/version"
)

func TestStatusWritesVersion(t *testing.T) {
	path := filepath.Join(t.TempDir(), "run", "status.json")
	now := time.Unix(1793333333, 0)
	if err := WriteStatus(path, now, true); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var got struct {
		Version string `json:"version"`
		At      int64  `json:"at"`
		InUse   bool   `json:"inUse"`
	}
	if err := json.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	if got.Version != version.Version || got.At != now.Unix() || !got.InUse {
		t.Fatalf("status = %+v", got)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0644 {
		t.Fatalf("status permissions = %o", info.Mode().Perm())
	}
}

func TestUseTrackerSignalsChangesOnly(t *testing.T) {
	u := &useTracker{changed: make(chan struct{}, 1)}
	if u.Get() {
		t.Fatal("tracker starts in use")
	}
	u.Set(true)
	if !u.Get() {
		t.Fatal("in-use state not stored")
	}
	select {
	case <-u.changed:
	default:
		t.Fatal("no in-use change notification")
	}
	u.Set(true)
	select {
	case <-u.changed:
		t.Fatal("unchanged value notified")
	default:
	}
	u.Set(false)
	if u.Get() {
		t.Fatal("release not stored")
	}
	select {
	case <-u.changed:
	default:
		t.Fatal("no release notification")
	}
}

func TestStatusWritesImmediatelyOnUseChange(t *testing.T) {
	path := filepath.Join(t.TempDir(), "status.json")
	u := &useTracker{changed: make(chan struct{}, 1)}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go runStatus(ctx, path, slog.New(slog.NewTextHandler(io.Discard, nil)), u)
	check := func(want bool) {
		t.Helper()
		deadline := time.Now().Add(2 * time.Second)
		for {
			raw, err := os.ReadFile(path)
			if err == nil {
				var status struct {
					InUse bool `json:"inUse"`
				}
				if err := json.Unmarshal(raw, &status); err == nil && status.InUse == want {
					return
				}
			}
			if time.Now().After(deadline) {
				t.Fatalf("status did not change to inUse=%t: %s, err=%v", want, raw, err)
			}
			time.Sleep(5 * time.Millisecond)
		}
	}
	check(false)
	u.Set(true)
	check(true)
	u.Set(false)
	check(false)
}
