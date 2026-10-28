package board

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"net"
	"os"
	"testing"
	"time"
)

// Audit 2026-10-29 D8: an intent is forwarded only after the shell said hello.
func TestIPCForwardIntentWaitsForHello(t *testing.T) {
	path := shortSocketPath(t)
	srv := &IPCServer{Path: path, Policy: AllowAnyForDev, BoardName: "B", Log: slog.New(slog.NewTextHandler(io.Discard, nil))}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go func() { _ = srv.Serve(ctx) }()
	for i := 0; i < 200; i++ {
		if _, err := os.Stat(path); err == nil {
			break
		}
		time.Sleep(10 * time.Millisecond)
	}
	c, err := net.Dial("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	deadline := time.Now().Add(2 * time.Second)
	for !srv.Connected() && time.Now().Before(deadline) {
		time.Sleep(10 * time.Millisecond)
	}
	if err := srv.ForwardIntent("controller", json.RawMessage(`{"a":1}`)); !errors.Is(err, ErrShellOffline) {
		t.Fatalf("intent before hello: %v", err)
	}
	r := bufio.NewReader(c)
	_, _ = c.Write([]byte(`{"t":"hello"}` + "\n"))
	if _, err := r.ReadBytes('\n'); err != nil {
		t.Fatal(err)
	}
	if err := srv.ForwardIntent("controller", json.RawMessage(`{"a":1}`)); err != nil {
		t.Fatalf("intent after hello: %v", err)
	}
	line, _ := r.ReadBytes('\n')
	if string(line) != `{"t":"intent","origin":"controller","env":{"a":1}}`+"\n" {
		t.Fatalf("intent %s", line)
	}
}
