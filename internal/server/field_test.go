package server

import (
	"encoding/json"
	"log/slog"
	"net/http"
	"strings"
	"testing"
	"time"
)

func TestFieldSummary(t *testing.T) {
	s, _, board, clock := labFixture(t)
	for i := int64(1); i <= 20; i++ {
		kind := "attention.show"
		if i > 10 {
			kind = "timer.start"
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
	s.recordField(strings.Repeat("a", 64), "ack", 9999, "timer.start")
	if _, err := s.db.Exec("INSERT INTO field_events (board_id, at, kind, value) VALUES (?, ?, 'ack', 9999)", board, clock.Add(-25*time.Hour).UnixMilli()); err != nil {
		t.Fatal(err)
	}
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
		got.Acks.ByType["attention.show"].Count != 10 || got.Acks.ByType["attention.show"].P95 != 100 ||
		got.Acks.ByType["timer.start"].Count != 10 || got.Acks.ByType["timer.start"].P95 != 200 {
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
	s.recordField(board, "ack", 25, "timer.start")
	*clock = clock.Add(8 * 24 * time.Hour)
	s.recordField(board, "ack", 50, "timer.start")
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
	s.recordField(board, "ack", 25, "timer.start")
	s.recordField(board, "ack", 50, "timer.start")
	*clock = clock.Add(59 * time.Second)
	s.recordField(board, "ack", 75, "timer.start")
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 1 {
		t.Fatalf("warnings within one minute = %d, want 1", got)
	}
	*clock = clock.Add(time.Second)
	s.recordField(board, "ack", 100, "timer.start")
	if got := len(fieldLogs(t, &logs, "field record failed")); got != 2 {
		t.Fatalf("warnings after one minute = %d, want 2", got)
	}
}
