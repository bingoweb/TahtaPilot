package server

import (
	"bytes"
	"encoding/json"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type fieldLogBuffer struct {
	mu   sync.Mutex
	data bytes.Buffer
}

func (b *fieldLogBuffer) Write(p []byte) (int, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.data.Write(p)
}

func (b *fieldLogBuffer) contents() string {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.data.String()
}

func fieldLogs(t *testing.T, b *fieldLogBuffer, message string) []map[string]any {
	t.Helper()
	var found []map[string]any
	for line := range strings.SplitSeq(strings.TrimSpace(b.contents()), "\n") {
		if line == "" {
			continue
		}
		var entry map[string]any
		if err := json.Unmarshal([]byte(line), &entry); err != nil {
			t.Fatalf("invalid field JSON log %q: %v", line, err)
		}
		if entry["msg"] == message {
			found = append(found, entry)
		}
	}
	return found
}

func TestFieldAckLogsOnceWithTypeAndDuration(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	device := controllerTestDevice(t, f, key, "Teacher phone")
	var millis atomic.Int64
	millis.Store(f.clock.UnixMilli())
	f.server.now = func() time.Time { return time.UnixMilli(millis.Load()) }
	var logs fieldLogBuffer
	f.server.log = slog.New(slog.NewJSONHandler(&logs, nil))
	phone := controllerTestDial(t, f)
	controllerTestAuth(t, phone, key, false)
	controllerTestReady(t, phone)
	f.server.controllers.mu.Lock()
	conn := f.server.controllers.active[f.board]
	f.server.controllers.mu.Unlock()
	if conn == nil {
		t.Fatal("controller not attached")
	}
	const id = "FieldAckMetrics01"
	f.server.controllers.track(conn, id, "desktop.show")
	millis.Add(175)
	ok, rev := true, int64(1)
	ack, err := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: id, OK: &ok, Rev: &rev})
	if err != nil {
		t.Fatal(err)
	}
	f.server.controllers.Publish(f.board, []json.RawMessage{ack})
	f.server.controllers.Publish(f.board, []json.RawMessage{ack})
	found := fieldLogs(t, &logs, "field ack")
	if len(found) != 1 || found[0]["board"] != f.board[:8] ||
		found[0]["type"] != "desktop.show" || found[0]["ms"] != float64(175) || found[0]["ok"] != true {
		t.Fatalf("ack metrics = %+v", found)
	}
	if strings.Contains(logs.contents(), device) || strings.Contains(logs.contents(), id) ||
		strings.Contains(logs.contents(), "Teacher phone") {
		t.Fatal("field log leaked device metadata or intent ID")
	}
}

func TestFieldBoardGapHonorsPollHoldMargin(t *testing.T) {
	s, id, board, now := authFixture(t)
	s.cfg.PollHold = 25 * time.Second
	var logs fieldLogBuffer
	s.log = slog.New(slog.NewJSONHandler(&logs, nil))
	base := *now
	for _, elapsed := range []time.Duration{0, 35 * time.Second, 80 * time.Second} {
		*now = base.Add(elapsed)
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, signed(id, board, *now))
		if w.Code != http.StatusBadRequest {
			t.Fatalf("valid board request at %v: %d %s", elapsed, w.Code, w.Body.String())
		}
		if elapsed == 35*time.Second && len(fieldLogs(t, &logs, "field board gap")) != 0 {
			t.Fatal("gap logged below 40-second threshold")
		}
	}
	found := fieldLogs(t, &logs, "field board gap")
	if len(found) != 1 || found[0]["board"] != board[:8] || found[0]["s"] != float64(45) {
		t.Fatalf("board gap metrics = %+v", found)
	}
}

func TestFieldPhoneGapAfterReconnect(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	device := controllerTestDevice(t, f, key, "Teacher phone")
	var millis atomic.Int64
	millis.Store(f.clock.UnixMilli())
	f.server.now = func() time.Time { return time.UnixMilli(millis.Load()) }
	var logs fieldLogBuffer
	f.server.log = slog.New(slog.NewJSONHandler(&logs, nil))
	first := controllerTestDial(t, f)
	controllerTestAuth(t, first, key, false)
	controllerTestReady(t, first)
	_ = first.CloseNow()
	deadline := time.Now().Add(2 * time.Second)
	for {
		f.server.controllers.mu.Lock()
		_, found := f.server.controllers.gone[device]
		f.server.controllers.mu.Unlock()
		if found {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("first socket not detached")
		}
		time.Sleep(5 * time.Millisecond)
	}
	millis.Add(20000)
	second := controllerTestDial(t, f)
	controllerTestAuth(t, second, key, false)
	controllerTestReady(t, second)
	for len(fieldLogs(t, &logs, "field phone gap")) == 0 && time.Now().Before(deadline.Add(2*time.Second)) {
		time.Sleep(5 * time.Millisecond)
	}
	gap := fieldLogs(t, &logs, "field phone gap")
	ready := fieldLogs(t, &logs, "field phone ready")
	if len(gap) != 1 || gap[0]["board"] != f.board[:8] || gap[0]["ms"] != float64(20000) {
		t.Fatalf("phone gap metrics = %+v", gap)
	}
	if len(ready) != 2 || ready[1]["board"] != f.board[:8] || ready[1]["ms"] != float64(0) {
		t.Fatalf("phone ready metrics = %+v", ready)
	}
	if strings.Contains(logs.contents(), device) || strings.Contains(logs.contents(), "Teacher phone") {
		t.Fatal("field log leaked device metadata")
	}
}
