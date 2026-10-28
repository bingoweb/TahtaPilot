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
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func TestIPCSnapshotPersistAndForward(t *testing.T) {
	dir := t.TempDir()
	path := shortSocketPath(t)
	srv := &IPCServer{Path: path, Policy: AllowAnyForDev, BoardName: "B", StateDir: dir, Log: slog.New(slog.NewTextHandler(io.Discard, nil))}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go func() { _ = srv.Serve(ctx) }()
	for i := 0; i < 200; i++ {
		if _, err := os.Stat(path); err == nil {
			break
		}
		time.Sleep(10 * time.Millisecond)
	}
	if err := srv.ForwardIntent("controller", json.RawMessage(`{}`)); !errors.Is(err, ErrShellOffline) {
		t.Fatal(err)
	}
	c, _ := net.Dial("unix", path)
	r := bufio.NewReader(c)
	_, _ = c.Write([]byte(`{"t":"persist","snapshot":{ "rev" : 3 }}` + "\n"))
	_, _ = c.Write([]byte(`{"t":"persist","snapshot":[1]}` + "\n"))
	_, _ = c.Write([]byte(`{"t":"hello"}` + "\n"))
	line, err := r.ReadBytes('\n')
	if err != nil {
		t.Fatal(err)
	}
	var f Frame
	_ = json.Unmarshal(line, &f)
	if string(f.Snapshot) != `{"rev":3}` {
		t.Fatalf("welcome %s", line)
	}
	data, _ := os.ReadFile(filepath.Join(dir, SnapshotFile))
	if string(data) != "{\"rev\":3}\n" {
		t.Fatalf("file %q", data)
	}
	if err := srv.ForwardIntent("board", json.RawMessage(`{}`)); err == nil {
		t.Fatal("board origin accepted")
	}
	if err := srv.ForwardIntent("controller", json.RawMessage(`{"a":1}`)); err != nil {
		t.Fatal(err)
	}
	line, _ = r.ReadBytes('\n')
	if string(line) != `{"t":"intent","origin":"controller","env":{"a":1}}`+"\n" {
		t.Fatalf("intent %s", line)
	}
	// Stop reading: writes must time out and drop the shell.
	big := json.RawMessage(`{"x":"` + strings.Repeat("a", 60*1024) + `"}`)
	deadline := time.Now().Add(15 * time.Second)
	for srv.Connected() && time.Now().Before(deadline) {
		_ = srv.ForwardIntent("controller", big)
	}
	if srv.Connected() {
		t.Fatal("stuck shell not dropped")
	}
	_ = os.WriteFile(filepath.Join(dir, SnapshotFile), []byte("corrupt"), 0o600)
	c2, _ := net.Dial("unix", path)
	_, _ = c2.Write([]byte(`{"t":"hello"}` + "\n"))
	line, _ = bufio.NewReader(c2).ReadBytes('\n')
	f = Frame{}
	_ = json.Unmarshal(line, &f)
	if f.T != "welcome" || f.Snapshot != nil {
		t.Fatalf("corrupt welcome %s", line)
	}
}
