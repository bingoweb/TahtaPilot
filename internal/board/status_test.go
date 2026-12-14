package board

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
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

func TestInitialInUseRestoresControllerObject(t *testing.T) {
	cases := []struct {
		name     string
		snapshot string
		want     bool
	}{
		{name: "active controller", snapshot: `{"controller":{"name":"A","since":"2026-10-31T08:00:00Z"}}`, want: true},
		{name: "empty controller object", snapshot: `{"controller":{}}`, want: true},
		{name: "null controller", snapshot: `{"controller":null}`},
		{name: "missing controller", snapshot: `{}`},
		{name: "invalid JSON", snapshot: `{broken`},
		{name: "controller array", snapshot: `{"controller":[]}`},
		{name: "controller string", snapshot: `{"controller":"A"}`},
		{name: "root array", snapshot: `[{"controller":{}}]`},
		{name: "root null", snapshot: `null`},
		{name: "missing snapshot"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if got := initialInUse([]byte(tc.snapshot)); got != tc.want {
				t.Fatalf("initialInUse(%s) = %t, want %t", tc.snapshot, got, tc.want)
			}
		})
	}
}

func TestStatusWritesImmediatelyOnUseChange(t *testing.T) {
	path := filepath.Join(t.TempDir(), "status.json")
	u := &useTracker{changed: make(chan struct{}, 1)}
	ctx, cancel := context.WithCancel(t.Context())
	done := make(chan struct{})
	go func() {
		defer close(done)
		runStatus(ctx, path, slog.New(slog.NewTextHandler(io.Discard, nil)), u)
	}()
	defer func() {
		cancel()
		<-done
	}()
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

type statusLogBuffer struct {
	mu  sync.Mutex
	buf bytes.Buffer
}

func (b *statusLogBuffer) Write(p []byte) (int, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.buf.Write(p)
}

func (b *statusLogBuffer) String() string {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.buf.String()
}

func TestStatusRetriesFailedWrites(t *testing.T) {
	path := filepath.Join(t.TempDir(), "status.json")
	u := &useTracker{changed: make(chan struct{}, 1)}
	var logs statusLogBuffer
	original := writeStatusFile
	t.Cleanup(func() { writeStatusFile = original })
	initial := make(chan error, 1)
	attempts := 0
	writeStatusFile = func(path string, at time.Time, inUse bool) error {
		if inUse {
			attempts++
			if attempts <= 2 {
				return errors.New("temporary write failure")
			}
		}
		err := WriteStatus(path, at, inUse)
		if !inUse {
			initial <- err
		}
		return err
	}
	ctx, cancel := context.WithCancel(t.Context())
	done := make(chan struct{})
	go func() {
		defer close(done)
		runStatus(ctx, path, slog.New(slog.NewTextHandler(&logs, nil)), u)
	}()
	defer func() {
		cancel()
		<-done
	}()
	select {
	case err := <-initial:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(time.Second):
		t.Fatal("initial status was not written")
	}

	u.Set(true)
	deadline := time.Now().Add(time.Second)
	for {
		raw, err := os.ReadFile(path)
		if err == nil {
			var status struct {
				InUse bool `json:"inUse"`
			}
			if json.Unmarshal(raw, &status) == nil && status.InUse {
				break
			}
		}
		if time.Now().After(deadline) {
			t.Fatalf("status did not recover to inUse=true: %s, err=%v", raw, err)
		}
		time.Sleep(5 * time.Millisecond)
	}
	cancel()
	<-done
	if attempts < 3 {
		t.Fatalf("write attempts = %d, want at least 3", attempts)
	}
	if got := strings.Count(logs.String(), "daemon status write failed"); got != 1 {
		t.Fatalf("write failure warnings = %d, want 1: %s", got, logs.String())
	}
}
