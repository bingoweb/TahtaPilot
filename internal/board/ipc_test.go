package board

import (
	"bufio"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"net"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/version"
)

func shortSocketPath(t *testing.T) string {
	t.Helper()
	// Unix socket paths are limited (~104-108 bytes); t.TempDir can be long.
	dir, err := os.MkdirTemp("", "tp")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.RemoveAll(dir) })
	return filepath.Join(dir, "s.sock")
}

func startIPC(t *testing.T, policy PeerPolicy) string {
	t.Helper()
	path := shortSocketPath(t)
	srv := &IPCServer{
		Path:      path,
		Policy:    policy,
		BoardName: "3/A Akıllı Tahta",
		Log:       slog.New(slog.NewTextHandler(io.Discard, nil)),
	}
	ctx, cancel := context.WithCancel(context.Background())
	t.Cleanup(cancel)
	go func() { _ = srv.Serve(ctx) }()

	deadline := time.Now().Add(2 * time.Second)
	for time.Now().Before(deadline) {
		if _, err := os.Stat(path); err == nil {
			return path
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatal("ipc socket not created")
	return ""
}

func TestIPCHelloWelcome(t *testing.T) {
	path := startIPC(t, AllowAnyForDev)
	c, err := net.Dial("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	_ = c.SetDeadline(time.Now().Add(2 * time.Second))

	if _, err := c.Write([]byte(`{"t":"hello","shellVersion":"test"}` + "\n")); err != nil {
		t.Fatal(err)
	}
	line, err := bufio.NewReader(c).ReadBytes('\n')
	if err != nil {
		t.Fatal(err)
	}
	var f Frame
	if err := json.Unmarshal(line, &f); err != nil {
		t.Fatal(err)
	}
	if f.T != "welcome" || f.BoardName != "3/A Akıllı Tahta" || f.Version != version.Version {
		t.Fatalf("unexpected frame %+v", f)
	}
}

func TestIPCDenyAllClosesConnection(t *testing.T) {
	path := startIPC(t, DenyAll)
	c, err := net.Dial("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	_ = c.SetDeadline(time.Now().Add(2 * time.Second))
	_, _ = c.Write([]byte(`{"t":"hello"}` + "\n"))
	if _, err := bufio.NewReader(c).ReadBytes('\n'); err == nil {
		t.Fatal("rejected peer must not receive a welcome")
	}
}

func TestIPCLabConsoleRateLimit(t *testing.T) {
	current := time.Unix(1800000000, 0)
	ring := newLogRing()
	s := &labService{ring: ring, now: func() time.Time { return current }}
	for n := 0; n < 30; n++ {
		s.onShell(Frame{T: "lab-console", Level: "warn", Msg: "message"})
	}
	if count := len(ring.latest(100)); count != 20 {
		t.Fatalf("expected 20 shell messages per second, got %d", count)
	}
	current = current.Add(time.Second)
	s.onShell(Frame{T: "lab-console", Level: "error", Msg: "later"})
	if count := len(ring.latest(100)); count != 21 {
		t.Fatalf("new second was not accepted: %d", count)
	}
}
