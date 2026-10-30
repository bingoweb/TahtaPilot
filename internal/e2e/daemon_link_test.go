package e2e

import (
	"bufio"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"net"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/board"
	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/server"
)

func TestDaemonForwardsServerIntentsToShell(t *testing.T) {
	scfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	scfg.DBPath = filepath.Join(t.TempDir(), "server.db")
	scfg.ActivationCode = "e2e-link-only"
	scfg.PollHold = 5 * time.Second
	s, err := server.New(scfg, slog.New(slog.NewTextHandler(io.Discard, nil)), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	ts := httptest.NewServer(s.Handler())
	defer ts.Close()
	key, err := identity.Load(filepath.Join(filepath.Dir(scfg.DBPath), "server_key.json"))
	if err != nil {
		t.Fatal(err)
	}
	u, err := url.Parse(ts.URL)
	if err != nil {
		t.Fatal(err)
	}
	socketDir, err := os.MkdirTemp("", "tp-link-")
	if err != nil {
		t.Fatal(err)
	}
	defer os.RemoveAll(socketDir)
	bcfg := config.Board{
		ServerURLs:      []*url.URL{u},
		StateDir:        t.TempDir(),
		IPCSocket:       filepath.Join(socketDir, "s.sock"),
		ActivationCode:  scfg.ActivationCode,
		ServerPublicKey: base64.RawURLEncoding.EncodeToString(key.Public),
		BoardName:       "E2E Board",
		Dev:             true,
	}
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	enrollment, err := board.Enroll(ctx, bcfg, board.NewEndpointSelector(bcfg.ServerURLs, nil))
	if err != nil {
		t.Fatal(err)
	}
	done := make(chan error, 1)
	go func() {
		done <- (&board.Daemon{Cfg: bcfg, Log: slog.New(slog.NewTextHandler(io.Discard, nil))}).Run(ctx)
	}()
	var conn net.Conn
	deadline := time.Now().Add(3 * time.Second)
	for {
		conn, err = net.Dial("unix", bcfg.IPCSocket)
		if err == nil {
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("daemon IPC unavailable: %v", err)
		}
		time.Sleep(10 * time.Millisecond)
	}
	defer conn.Close()
	if err := conn.SetDeadline(time.Now().Add(7 * time.Second)); err != nil {
		t.Fatal(err)
	}
	if _, err := io.WriteString(conn, "{\"t\":\"hello\"}\n"); err != nil {
		t.Fatal(err)
	}
	reader := bufio.NewReader(conn)
	for {
		line, err := reader.ReadBytes(10)
		if err != nil {
			t.Fatal(err)
		}
		var welcome board.Frame
		if json.Unmarshal(line, &welcome) != nil || welcome.T != "welcome" {
			t.Fatalf("unexpected welcome frame: %s", line)
		}
		if welcome.Enrollment == "registered" {
			break
		}
		if welcome.Enrollment != "unregistered" {
			t.Fatalf("unexpected enrollment state: %s", line)
		}
	}
	rev := int64(0)
	intents := []protocol.Envelope{
		{V: 1, Kind: protocol.KindIntent, ID: "abcdefghijklmnop", BaseRev: &rev,
			Type: "timer.start", Args: json.RawMessage(`{"durationMs":60000}`)},
		{V: 1, Kind: protocol.KindIntent, ID: "qrstuvwxyzABCDEF", BaseRev: &rev,
			Type: "system.approval", Args: json.RawMessage(`{"pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","deviceName":"Ayşe"}`)},
	}
	for _, env := range intents {
		raw, err := json.Marshal(env)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := s.Enqueue(ctx, enrollment.BoardID, raw); err != nil {
			t.Fatal(err)
		}
	}
	for i, origin := range []string{"controller", "system"} {
		var line []byte
		for {
			var err error
			line, err = reader.ReadBytes(10)
			if err != nil {
				t.Fatalf("read intent %d: %v", i, err)
			}
			var frame board.Frame
			if json.Unmarshal(line, &frame) == nil && (frame.T == "welcome" || frame.T == "clock") {
				continue
			}
			break
		}
		var f board.Frame
		if err := json.Unmarshal(line, &f); err != nil || f.T != "intent" || f.Origin != origin {
			t.Fatalf("intent frame %d: %s (%v)", i, line, err)
		}
		decoded, err := protocol.Decode(f.Env)
		if err != nil || decoded.ID != intents[i].ID || decoded.Type != intents[i].Type {
			t.Fatalf("forwarded intent %d: %+v (%v)", i, decoded, err)
		}
		ok := true
		rev := int64(i + 1)
		ack, err := json.Marshal(protocol.Envelope{
			V: 1, Kind: protocol.KindAck, ID: decoded.ID, OK: &ok, Rev: &rev,
		})
		if err != nil {
			t.Fatal(err)
		}
		out, err := json.Marshal(board.Frame{T: "out", Env: ack})
		if err != nil {
			t.Fatal(err)
		}
		if _, err := fmt.Fprintln(conn, string(out)); err != nil {
			t.Fatal(err)
		}
	}
	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatalf("daemon stopped with error: %v", err)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("daemon did not stop after context cancellation")
	}
}
