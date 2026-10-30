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
	"runtime"
	"testing"
	"time"
)

func TestForgetPairedWelcome(t *testing.T) {
	stateDir := t.TempDir()
	path := shortSocketPath(t)
	srv := &IPCServer{Path: path, Policy: AllowAnyForDev, StateDir: stateDir,
		Log: slog.New(slog.NewTextHandler(io.Discard, nil))}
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
	_ = c.SetDeadline(time.Now().Add(3 * time.Second))
	read := func(reader *bufio.Reader) Frame {
		t.Helper()
		line, err := reader.ReadBytes('\n')
		if err != nil {
			t.Fatal(err)
		}
		var f Frame
		if err := json.Unmarshal(line, &f); err != nil {
			t.Fatal(err)
		}
		return f
	}
	reader := bufio.NewReader(c)
	_, _ = c.Write([]byte("{\"t\":\"hello\"}\n"))
	if f := read(reader); f.Paired == nil || *f.Paired {
		t.Fatalf("initial welcome = %+v", f)
	}
	if err := srv.MarkPaired(); err != nil {
		t.Fatal(err)
	}
	if f := read(reader); f.Paired == nil || !*f.Paired {
		t.Fatalf("paired welcome = %+v", f)
	}
	if err := srv.ForgetPaired(); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(stateDir, "owner.json")); !os.IsNotExist(err) {
		t.Fatalf("owner file remains: %v", err)
	}
	if f := read(reader); f.T != "welcome" || f.Paired == nil || *f.Paired {
		t.Fatalf("forgotten welcome = %+v", f)
	}
}

func TestMarkPairedWelcome(t *testing.T) {
	stateDir := t.TempDir()
	path := shortSocketPath(t)
	srv := &IPCServer{
		Path: path, Policy: AllowAnyForDev, BoardName: "Board",
		StateDir: stateDir, Log: slog.New(slog.NewTextHandler(io.Discard, nil)),
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go func() { _ = srv.Serve(ctx) }()
	for i := 0; i < 200; i++ {
		if _, err := os.Stat(path); err == nil {
			break
		}
		time.Sleep(10 * time.Millisecond)
	}
	read := func(reader *bufio.Reader) Frame {
		t.Helper()
		data, err := reader.ReadBytes('\n')
		if err != nil {
			t.Fatal(err)
		}
		var f Frame
		if err := json.Unmarshal(data, &f); err != nil {
			t.Fatal(err)
		}
		return f
	}
	c, err := net.Dial("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	_ = c.SetDeadline(time.Now().Add(3 * time.Second))
	reader := bufio.NewReader(c)
	_, _ = c.Write([]byte("{\"t\":\"hello\"}\n"))
	f := read(reader)
	if f.T != "welcome" || f.Paired == nil || *f.Paired {
		t.Fatalf("initial welcome = %+v", f)
	}
	if err := srv.MarkPaired(); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(filepath.Join(stateDir, "owner.json"))
	if err != nil || string(data) != "{\"paired\":true}\n" {
		t.Fatalf("owner file=%q, error=%v", data, err)
	}
	if runtime.GOOS != "windows" {
		info, err := os.Stat(filepath.Join(stateDir, "owner.json"))
		if err != nil || info.Mode().Perm() != 0o600 {
			t.Fatalf("owner mode=%v, err=%v", info.Mode().Perm(), err)
		}
	}
	f = read(reader)
	if f.T != "welcome" || f.Paired == nil || !*f.Paired {
		t.Fatalf("paired welcome = %+v", f)
	}
	_ = c.Close()
	for i := 0; i < 200 && srv.Connected(); i++ {
		time.Sleep(10 * time.Millisecond)
	}
	second, err := net.Dial("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	defer second.Close()
	_ = second.SetDeadline(time.Now().Add(3 * time.Second))
	_, _ = second.Write([]byte("{\"t\":\"hello\"}\n"))
	f = read(bufio.NewReader(second))
	if f.T != "welcome" || f.Paired == nil || !*f.Paired {
		t.Fatalf("reconnected welcome = %+v", f)
	}
	empty := &IPCServer{}
	if empty.welcomeLocked().Paired != nil {
		t.Fatal("empty StateDir must omit paired")
	}
}
