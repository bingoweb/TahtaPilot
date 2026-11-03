package board

import (
	"context"
	"fmt"
	"log/slog"
	"strings"
	"sync"
	"time"
)

const labRingCapacity = 1000
const labLogMaxChars = 500

type logEntry struct {
	T     int64  `json:"t"`
	Src   string `json:"src"`
	Level string `json:"level"`
	Msg   string `json:"msg"`
}

// LogRing holds the most recent daemon and shell records without writing them to disk.
type LogRing struct {
	mu      sync.Mutex
	entries [labRingCapacity]logEntry
	next    int
	count   int
}

func NewLogRing() *LogRing { return &LogRing{} }
func newLogRing() *LogRing { return NewLogRing() }

func trimLog(s string) string {
	r := []rune(s)
	if len(r) > labLogMaxChars {
		return string(r[:labLogMaxChars])
	}
	return s
}

func (r *LogRing) add(item logEntry) {
	if r == nil {
		return
	}
	item.Msg = trimLog(item.Msg)
	r.mu.Lock()
	r.entries[r.next] = item
	r.next = (r.next + 1) % labRingCapacity
	if r.count < labRingCapacity {
		r.count++
	}
	r.mu.Unlock()
}

func (r *LogRing) latest(lines int) []logEntry {
	if r == nil || lines <= 0 {
		return []logEntry{}
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	n := min(lines, r.count)
	out := make([]logEntry, n)
	start := (r.next - n + labRingCapacity) % labRingCapacity
	for i := range out {
		out[i] = r.entries[(start+i)%labRingCapacity]
	}
	return out
}

type logRingHandler struct {
	next   slog.Handler
	ring   *LogRing
	attrs  []slog.Attr
	groups []string
}

func NewLogRingHandler(next slog.Handler, ring *LogRing) slog.Handler {
	return &logRingHandler{next: next, ring: ring}
}

func newLogRingHandler(next slog.Handler, ring *LogRing) slog.Handler {
	return NewLogRingHandler(next, ring)
}

func (h *logRingHandler) Enabled(ctx context.Context, level slog.Level) bool {
	return h.next.Enabled(ctx, level)
}

func (h *logRingHandler) Handle(ctx context.Context, record slog.Record) error {
	var msg strings.Builder
	msg.WriteString(record.Message)
	appendAttr := func(attr slog.Attr) {
		if attr.Key == "" {
			return
		}
		msg.WriteByte(' ')
		for _, group := range h.groups {
			msg.WriteString(group)
			msg.WriteByte('.')
		}
		msg.WriteString(attr.Key)
		msg.WriteByte('=')
		msg.WriteString(fmt.Sprint(attr.Value.Any()))
	}
	for _, attr := range h.attrs {
		appendAttr(attr)
	}
	record.Attrs(func(attr slog.Attr) bool { appendAttr(attr); return true })
	at := record.Time
	if at.IsZero() {
		at = time.Now()
	}
	h.ring.add(logEntry{T: at.UnixMilli(), Src: "daemon", Level: strings.ToLower(record.Level.String()), Msg: msg.String()})
	return h.next.Handle(ctx, record)
}

func (h *logRingHandler) WithAttrs(attrs []slog.Attr) slog.Handler {
	copy := *h
	copy.next = h.next.WithAttrs(attrs)
	copy.attrs = append(append([]slog.Attr{}, h.attrs...), attrs...)
	return &copy
}

func (h *logRingHandler) WithGroup(name string) slog.Handler {
	copy := *h
	copy.next = h.next.WithGroup(name)
	copy.groups = append(append([]string{}, h.groups...), name)
	return &copy
}
