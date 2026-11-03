package board

import (
	"context"
	"io"
	"log/slog"
	"strconv"
	"strings"
	"testing"
	"time"
)

func TestLogRingKeeps1000(t *testing.T) {
	ring := newLogRing()
	for n := 0; n < 1005; n++ {
		ring.add(logEntry{T: int64(n), Src: "shell", Level: "warn", Msg: strconv.Itoa(n)})
	}
	got := ring.latest(1000)
	if len(got) != 1000 || got[0].Msg != "5" || got[999].Msg != "1004" {
		t.Fatalf("ring retained wrong entries: len=%d first=%+v last=%+v", len(got), got[0], got[len(got)-1])
	}
	got = ring.latest(2)
	if len(got) != 2 || got[0].Msg != "1003" || got[1].Msg != "1004" {
		t.Fatalf("newest two are not oldest-first: %+v", got)
	}
}

func TestLogRingTruncates500(t *testing.T) {
	ring := newLogRing()
	log := slog.New(newLogRingHandler(slog.NewTextHandler(io.Discard, nil), ring))
	log.LogAttrs(context.Background(), slog.LevelWarn, strings.Repeat("ş", 480), slog.String("detail", strings.Repeat("long", 100)))
	got := ring.latest(1)
	if len(got) != 1 || got[0].Src != "daemon" || got[0].Level != "warn" || len([]rune(got[0].Msg)) != 500 || !strings.Contains(got[0].Msg, "detail=") {
		t.Fatalf("invalid UTF-8-safe truncation: %+v", got)
	}
	ring.add(logEntry{T: time.Now().UnixMilli(), Src: "shell", Level: "error", Msg: strings.Repeat("é", 600)})
	got = ring.latest(1)
	if len([]rune(got[0].Msg)) != 500 {
		t.Fatalf("shell detail exceeded 500 characters: %+v", got)
	}
}
