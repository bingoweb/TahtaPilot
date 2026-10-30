package board

import (
	"bufio"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"net"
	"os"
	"testing"
	"time"
)

func TestIPCClockBeforeWelcomeAndAfterHello(t *testing.T) {
	path := shortSocketPath(t)
	s := &IPCServer{
		Path: path, Policy: AllowAnyForDev, BoardName: "Board",
		Log: slog.New(slog.NewTextHandler(io.Discard, nil)),
	}
	s.SetClockOffset(-1500)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go func() { _ = s.Serve(ctx) }()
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
	_ = c.SetDeadline(time.Now().Add(2 * time.Second))
	if _, err := c.Write([]byte("{\"t\":\"hello\"}\n")); err != nil {
		t.Fatal(err)
	}
	r := bufio.NewReader(c)
	var welcome Frame
	if line, err := r.ReadBytes('\n'); err != nil {
		t.Fatal(err)
	} else if err := json.Unmarshal(line, &welcome); err != nil {
		t.Fatal(err)
	}
	if welcome.T != "welcome" || welcome.ClockOffset == nil || *welcome.ClockOffset != -1500 {
		t.Fatalf("welcome clock = %+v", welcome)
	}
	s.SetClockOffset(2300)
	var clock Frame
	if line, err := r.ReadBytes('\n'); err != nil {
		t.Fatal(err)
	} else if err := json.Unmarshal(line, &clock); err != nil {
		t.Fatal(err)
	}
	if clock.T != "clock" || clock.ClockOffset == nil || *clock.ClockOffset != 2300 {
		t.Fatalf("clock frame = %+v", clock)
	}
}
