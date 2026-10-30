package board

import (
	"bytes"
	"log/slog"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"
)

func TestSignalWritesOnChange(t *testing.T) {
	path := filepath.Join(t.TempDir(), "run", "update-now")
	var logs bytes.Buffer
	w := newUpdateSignalWriter(path, slog.New(slog.NewTextHandler(&logs, nil)))
	w.Notify(123456789)
	data, err := os.ReadFile(path)
	if err != nil || string(data) != "123456789" {
		t.Fatalf("first signal = %q, %v", data, err)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0644 {
		t.Fatalf("mode %o, want 0644", info.Mode().Perm())
	}
	unchanged := time.Unix(1500000000, 0)
	if err := os.Chtimes(path, unchanged, unchanged); err != nil {
		t.Fatal(err)
	}
	w.Notify(123456789)
	info, err = os.Stat(path)
	if err != nil || info.ModTime().Unix() != unchanged.Unix() {
		t.Fatalf("duplicate signal rewrote file: %v, %v", info, err)
	}
	w.Notify(123456790)
	data, err = os.ReadFile(path)
	if err != nil || string(data) != "123456790" {
		t.Fatalf("new signal = %q, %v", data, err)
	}
	info, err = os.Stat(path)
	if err != nil || info.ModTime().Unix() == unchanged.Unix() {
		t.Fatal("changed signal was not written")
	}
	w.Notify(0)
	data, err = os.ReadFile(path)
	if err != nil || string(data) != "123456790" {
		t.Fatal("zero signal overwrote a valid update")
	}
}

func TestSignalWriteErrorDoesNotStop(t *testing.T) {
	dir := t.TempDir()
	blocked := filepath.Join(dir, "blocked")
	if err := os.WriteFile(blocked, []byte("not-a-directory"), 0600); err != nil {
		t.Fatal(err)
	}
	var logs bytes.Buffer
	path := filepath.Join(blocked, "update-now")
	w := newUpdateSignalWriter(path, slog.New(slog.NewTextHandler(&logs, nil)))
	w.Notify(101)
	w.Notify(101)
	w.Notify(102)
	w.Notify(102)
	if count := strings.Count(logs.String(), "update signal write failed"); count != 2 {
		t.Fatalf("wanted one warning per failed value, got %d: %q", count, logs.String())
	}
	if err := os.Remove(blocked); err != nil {
		t.Fatal(err)
	}
	w.Notify(103)
	data, err := os.ReadFile(path)
	if err != nil || string(data) != "103" {
		t.Fatalf("later signal failed after a write error: %q, %v", data, err)
	}
}
