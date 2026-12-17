package server

import (
	"context"
	"encoding/json"
	"log/slog"
	"net/http"
	"strings"
	"sync"
	"testing"
	"testing/synctest"
	"time"
)

func TestFieldSummary(t *testing.T) {
	s, _, board, clock := labFixture(t)
	for i := int64(1); i <= 20; i++ {
		kind := "window.focus"
		if i > 10 {
			kind = "desktop.show"
		}
		s.recordField(board, "ack", i*10, kind)
		s.recordField(board, "phone_ready", i*20, "")
		s.recordField(board, "phone_gap", i*30, "")
	}
	for i := int64(1); i <= 55; i++ {
		s.recordField(board, "board_gap", i, "")
		*clock = clock.Add(time.Second)
	}
	for i := range 21 {
		value, detail := int64(1), ""
		if i == 20 {
			value, detail = 0, "office,media"
		}
		s.recordField(board, "selftest", value, detail)
		*clock = clock.Add(time.Second)
	}
	s.recordField(strings.Repeat("a", 64), "ack", 9999, "desktop.show")
	if _, err := s.db.Exec("INSERT INTO field_events (board_id, at, kind, value) VALUES (?, ?, 'ack', 9999)", board, clock.Add(-25*time.Hour).UnixMilli()); err != nil {
		t.Fatal(err)
	}
	s.flushField(t.Context())
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/field", testLabToken, nil)
	var got struct {
		Board    string
		From, To int64
		Acks     struct {
			Count, P50, P95, Max int
			ByType               map[string]struct{ Count, P95 int }
		}
		BoardGaps struct {
			Count, LongestS int
			Last            []struct{ At, S int64 }
		}
		PhoneReady struct{ Count, P50, P95, Max int }
		PhoneGaps  struct{ Count, P95, Max int }
		Selftests  []struct {
			At     int64
			OK     bool
			Failed []string
		}
	}
	if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &got) != nil {
		t.Fatalf("field response = %d %s", w.Code, w.Body.String())
	}
	if got.Board != board || got.From != clock.Add(-24*time.Hour).UnixMilli() || got.To != clock.UnixMilli() {
		t.Fatalf("field window = %+v", got)
	}
	if got.Acks.Count != 20 || got.Acks.P50 != 100 || got.Acks.P95 != 190 || got.Acks.Max != 200 ||
		got.Acks.ByType["window.focus"].Count != 10 || got.Acks.ByType["window.focus"].P95 != 100 ||
		got.Acks.ByType["desktop.show"].Count != 10 || got.Acks.ByType["desktop.show"].P95 != 200 {
		t.Fatalf("acks = %+v", got.Acks)
	}
	if got.PhoneReady.Count != 20 || got.PhoneReady.P50 != 200 || got.PhoneReady.P95 != 380 || got.PhoneReady.Max != 400 ||
		got.PhoneGaps.Count != 20 || got.PhoneGaps.P95 != 570 || got.PhoneGaps.Max != 600 {
		t.Fatalf("phone = %+v %+v", got.PhoneReady, got.PhoneGaps)
	}
	if got.BoardGaps.Count != 55 || got.BoardGaps.LongestS != 55 || len(got.BoardGaps.Last) != 50 ||
		got.BoardGaps.Last[0].S != 55 || got.BoardGaps.Last[49].S != 6 {
		t.Fatalf("board gaps = %+v", got.BoardGaps)
	}
	if len(got.Selftests) != 20 || got.Selftests[0].OK || strings.Join(got.Selftests[0].Failed, ",") != "office,media" ||
		!got.Selftests[1].OK || got.Selftests[0].At != clock.Add(-time.Second).UnixMilli() {
		t.Fatalf("selftests = %+v", got.Selftests)
	}
}

func TestFieldHoursAndAuthorization(t *testing.T) {
	s, _, board, _ := labFixture(t)
	route := "/v1/lab/boards/" + board + "/field"
	for _, hours := range []string{"0", "169", "x", ""} {
		w := labCall(t, s, "GET", route+"?hours="+hours, testLabToken, nil)
		var body map[string]string
		if w.Code != http.StatusBadRequest || json.Unmarshal(w.Body.Bytes(), &body) != nil || body["error"] != "bad_hours" {
			t.Fatalf("hours %q = %d %s", hours, w.Code, w.Body.String())
		}
	}
	if w := labCall(t, s, "GET", route, "", nil); w.Code != http.StatusUnauthorized {
		t.Fatalf("field without token = %d", w.Code)
	}
	w := labCall(t, s, "GET", route+"?hours=168", testLabToken, nil)
	if w.Code != http.StatusOK {
		t.Fatalf("168 hours = %d %s", w.Code, w.Body.String())
	}
}

func TestFieldPrunesOldEvents(t *testing.T) {
	s, _, board, clock := labFixture(t)
	*clock = clock.Add(-8 * 24 * time.Hour)
	s.recordField(board, "ack", 25, "desktop.show")
	*clock = clock.Add(8 * 24 * time.Hour)
	s.recordField(board, "ack", 50, "desktop.show")
	s.flushField(t.Context())
	var count, value int
	if err := s.db.QueryRow("SELECT count(*), max(value) FROM field_events WHERE board_id = ?", board).Scan(&count, &value); err != nil || count != 1 || value != 50 {
		t.Fatalf("retained events = %d, max = %d, err = %v", count, value, err)
	}
}

func TestFieldWriteFailuresAreRateLimited(t *testing.T) {
	s, _, board, clock := labFixture(t)
	var logs fieldLogBuffer
	s.log = slog.New(slog.NewJSONHandler(&logs, nil))
	if _, err := s.db.Exec("DROP TABLE field_events"); err != nil {
		t.Fatal(err)
	}
	s.recordField(board, "ack", 25, "desktop.show")
	s.flushField(t.Context())
	s.recordField(board, "ack", 50, "desktop.show")
	s.flushField(t.Context())
	*clock = clock.Add(59 * time.Second)
	s.recordField(board, "ack", 75, "desktop.show")
	s.flushField(t.Context())
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 1 {
		t.Fatalf("warnings within one minute = %d, want 1", got)
	}
	*clock = clock.Add(time.Second)
	s.recordField(board, "ack", 100, "desktop.show")
	s.flushField(t.Context())
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 2 {
		t.Fatalf("warnings after one minute = %d, want 2", got)
	}
}

func TestFieldRecordAfterDatabaseClose(t *testing.T) {
	s, _, board, _ := labFixture(t)
	var logs fieldLogBuffer
	s.log = slog.New(slog.NewJSONHandler(&logs, nil))
	if err := s.db.Close(); err != nil {
		t.Fatal(err)
	}
	s.recordField(board, "ack", 25, "desktop.show")
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 0 {
		t.Fatalf("record touched the closed database: %d warnings", got)
	}
	s.flushField(t.Context())
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 1 {
		t.Fatalf("flush warnings = %d, want 1", got)
	}
}

func TestFieldBufferKeepsNewestEvents(t *testing.T) {
	s, _, board, _ := labFixture(t)
	var logs fieldLogBuffer
	s.log = slog.New(slog.NewJSONHandler(&logs, nil))
	for i := range 4100 {
		s.recordField(board, "ack", int64(i), "desktop.show")
	}
	var count, first, last int
	if err := s.db.QueryRowContext(t.Context(), "SELECT count(*) FROM field_events WHERE board_id = ?", board).Scan(&count); err != nil || count != 0 {
		t.Fatalf("events before flush = %d, err = %v", count, err)
	}
	s.flushField(t.Context())
	if err := s.db.QueryRowContext(t.Context(), "SELECT count(*), min(value), max(value) FROM field_events WHERE board_id = ?", board).Scan(&count, &first, &last); err != nil || count != 4096 || first != 4 || last != 4099 {
		t.Fatalf("retained events = %d, range = %d..%d, err = %v", count, first, last, err)
	}
	warnings := fieldLogs(t, &logs, "field events dropped")
	if len(warnings) != 1 || warnings[0]["n"] != float64(4) {
		t.Fatalf("drop warnings = %+v", warnings)
	}
}

func TestFieldRecordingDoesNotWaitForDatabase(t *testing.T) {
	s, _, board, _ := labFixture(t)
	s.db.SetMaxOpenConns(1)
	conn, err := s.db.Conn(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	var wg sync.WaitGroup
	defer func() {
		_ = conn.Close()
		wg.Wait()
	}()
	done := make(chan struct{})
	wg.Go(func() {
		for i := range 1000 {
			s.recordField(board, "ack", int64(i), "desktop.show")
		}
		close(done)
	})
	select {
	case <-done:
	case <-time.After(100 * time.Millisecond):
		t.Fatal("recordField waited for the held database connection")
	}
}

func TestFieldLabFlushesPendingEvents(t *testing.T) {
	s, _, board, _ := labFixture(t)
	s.recordField(board, "ack", 42, "desktop.show")
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/field", testLabToken, nil)
	var got fieldSummary
	if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &got) != nil || got.Acks.Count != 1 || got.Acks.Max != 42 {
		t.Fatalf("field response = %d %s", w.Code, w.Body.String())
	}
}

func TestFieldFlushSurvivesCancelledCaller(t *testing.T) {
	s, _, board, _ := labFixture(t)
	s.recordField(board, "ack", 25, "desktop.show")
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	s.flushField(ctx)
	var count int
	if err := s.db.QueryRowContext(t.Context(), "SELECT count(*) FROM field_events WHERE board_id = ?", board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("events after a cancelled caller's flush = %d, err = %v", count, err)
	}
}

func TestFieldWriterFlushesOnTickAndCancellation(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		s, _, board, _ := labFixture(t)
		s.now = time.Now
		ctx, cancel := context.WithCancel(t.Context())
		var wg sync.WaitGroup
		wg.Go(func() { s.RunFieldWriter(ctx) })
		defer func() {
			cancel()
			wg.Wait()
		}()
		synctest.Wait()
		s.recordField(board, "ack", 25, "desktop.show")
		var count, value int
		synctest.Sleep(999 * time.Millisecond)
		if err := s.db.QueryRowContext(t.Context(), "SELECT count(*) FROM field_events WHERE board_id = ?", board).Scan(&count); err != nil || count != 0 {
			t.Fatalf("events before the first tick = %d, err = %v", count, err)
		}
		synctest.Sleep(time.Millisecond)
		if err := s.db.QueryRowContext(t.Context(), "SELECT count(*), max(value) FROM field_events WHERE board_id = ?", board).Scan(&count, &value); err != nil || count != 1 || value != 25 {
			t.Fatalf("events after tick = %d, max = %d, err = %v", count, value, err)
		}
		s.recordField(board, "ack", 50, "desktop.show")
		cancel()
		wg.Wait()
		if err := s.db.QueryRowContext(t.Context(), "SELECT count(*), max(value) FROM field_events WHERE board_id = ?", board).Scan(&count, &value); err != nil || count != 2 || value != 50 {
			t.Fatalf("events after cancellation = %d, max = %d, err = %v", count, value, err)
		}
	})
}
