package server

import (
	"bytes"
	"encoding/json"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const reportTestCommit = "0123456789abcdef0123456789abcdef01234567"

func validReport() boardReport {
	return boardReport{
		Version: "0.023", Commit: reportTestCommit, At: 1793394000,
		Checks: []boardCheck{
			{Name: "version", State: "passed", Detail: "matched"},
			{Name: "server", State: "passed", Detail: "connected"},
			{Name: "shell", State: "passed", Detail: "connected"},
			{Name: "office", State: "passed", Detail: "10 ms, 2 pages"},
			{Name: "media", State: "passed", Detail: "ornek-h264.mp4, ornek.mp3"},
		},
	}
}

func TestBoardReportAcceptsClockAndVaultButRejectsOther(t *testing.T) {
	s, id, board, now := authFixture(t)
	report := validReport()
	report.Checks = append(report.Checks,
		boardCheck{Name: "clock", State: "passed", Detail: "+1500 ms"},
		boardCheck{Name: "vault", State: "passed", Detail: "readable by the session"},
		boardCheck{Name: "stage", State: "passed", Detail: "pdf 2 pages, video ok, audio ok"},
		boardCheck{Name: "system", State: "passed", Detail: "upgraded 2026-11-01T00:00:00Z"})
	if !validBoardReport(report) {
		t.Fatal("all nine self-test checks must be supported")
	}
	body, err := json.Marshal(report)
	if err != nil {
		t.Fatal(err)
	}
	if w := sendReport(t, s, id, board, *now, body); w.Code != http.StatusNoContent {
		t.Fatalf("clock and vault report: %d %s", w.Code, w.Body.String())
	}
	report.Checks = append(report.Checks, boardCheck{Name: "system", State: "passed"})
	if validBoardReport(report) {
		t.Fatal("ten checks accepted")
	}
	report.Checks = report.Checks[:9]
	report.Checks[8].Name = "other"
	if validBoardReport(report) {
		t.Fatal("unrecognized check name accepted")
	}
	body, err = json.Marshal(report)
	if err != nil {
		t.Fatal(err)
	}
	if w := sendReport(t, s, id, board, *now, body); w.Code != http.StatusBadRequest {
		t.Fatalf("unknown check name: %d %s", w.Code, w.Body.String())
	}
}

func TestBoardReportWritesReadableFieldLog(t *testing.T) {
	s, id, board, clock := authFixture(t)
	var output bytes.Buffer
	s.log = slog.New(slog.NewJSONHandler(&output, nil))
	report := validReport()
	report.Checks[2].State = "failed"
	report.Checks[3].State = "failed"
	raw, err := json.Marshal(report)
	if err != nil {
		t.Fatal(err)
	}
	if w := sendReport(t, s, id, board, *clock, raw); w.Code != http.StatusNoContent {
		t.Fatalf("report status = %d %s", w.Code, w.Body.String())
	}
	var lines []map[string]any
	for _, line := range strings.Split(strings.TrimSpace(output.String()), "\n") {
		if line == "" {
			continue
		}
		var record map[string]any
		if err := json.Unmarshal([]byte(line), &record); err != nil {
			t.Fatal(err)
		}
		if record["msg"] == "field selftest" {
			lines = append(lines, record)
		}
	}
	if len(lines) != 1 || lines[0]["board"] != board[:8] || lines[0]["version"] != report.Version || lines[0]["failed"] != "shell,office" {
		t.Fatalf("field selftest logs = %+v", lines)
	}
	if strings.Contains(output.String(), board) || strings.Contains(output.String(), report.Commit) {
		t.Fatal("field log includes full board id or source commit")
	}
}

func sendReport(t *testing.T, s *Server, id *identity.Identity, board string, at time.Time, data []byte) *httptest.ResponseRecorder {
	t.Helper()
	return pollSigned(t, s, id, board, at, "POST", "/v1/board/report", data)
}

func TestBoardReportStoresLast50(t *testing.T) {
	s, id, board, clock := authFixture(t)
	for i := 0; i < 55; i++ {
		v := validReport()
		v.At += int64(i)
		body, err := json.Marshal(v)
		if err != nil {
			t.Fatal(err)
		}
		w := sendReport(t, s, id, board, *clock, body)
		if w.Code != http.StatusNoContent {
			t.Fatalf("report %d: %d %s", i, w.Code, w.Body.String())
		}
		verifyPollSigned(t, s, id, board, "POST", "/v1/board/report", *clock, body, w)
	}
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM board_reports WHERE board_id = ?", board).Scan(&count); err != nil || count != 50 {
		t.Fatalf("retention count=%d err=%v", count, err)
	}
	var oldest string
	if err := s.db.QueryRow("SELECT body FROM board_reports WHERE board_id = ? ORDER BY id LIMIT 1", board).Scan(&oldest); err != nil {
		t.Fatal(err)
	}
	var result boardReport
	if err := json.Unmarshal([]byte(oldest), &result); err != nil || result.At != 1793394005 {
		t.Fatalf("wrong retained oldest report: %+v, %v", result, err)
	}
}

func TestBoardReportRejectsBadBody(t *testing.T) {
	for _, tc := range []struct {
		name string
		body string
		want int
	}{
		{"unknown field", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[{"name":"version","state":"passed","detail":"ok"}],"at":1,"other":true}`, 400},
		{"wrong version", `{"version":"dev","commit":"` + reportTestCommit + `","checks":[{"name":"version","state":"passed","detail":"ok"}],"at":1}`, 400},
		{"wrong commit", `{"version":"0.023","commit":"deadbeef","checks":[{"name":"version","state":"passed","detail":"ok"}],"at":1}`, 400},
		{"empty checks", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[],"at":1}`, 400},
		{"wrong name", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[{"name":"student","state":"passed","detail":"ok"}],"at":1}`, 400},
		{"wrong state", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[{"name":"server","state":"unknown","detail":"ok"}],"at":1}`, 400},
		{"unknown check field", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[{"name":"server","state":"passed","detail":"ok","extra":"x"}],"at":1}`, 400},
		{"long detail", `{"version":"0.023","commit":"` + reportTestCommit + `","checks":[{"name":"server","state":"passed","detail":"` + strings.Repeat("x", 121) + `"}],"at":1}`, 400},
		{"oversized body", strings.Repeat(" ", 17*1024), 413},
	} {
		t.Run(tc.name, func(t *testing.T) {
			s, id, board, clock := authFixture(t)
			w := sendReport(t, s, id, board, *clock, []byte(tc.body))
			if w.Code != tc.want || (w.Code == 400 && !strings.Contains(w.Body.String(), "bad_request")) {
				t.Fatalf("%s: got %d %q, want %d", tc.name, w.Code, w.Body.String(), tc.want)
			}
		})
	}
	s, id, board, clock := authFixture(t)
	v := validReport()
	v.Checks = append(v.Checks, v.Checks...)
	data, _ := json.Marshal(v)
	if w := sendReport(t, s, id, board, *clock, data); w.Code != 400 {
		t.Fatalf("nine or more checks must be rejected: %d", w.Code)
	}
}

func TestBoardReportRequiresSignature(t *testing.T) {
	s, id, board, clock := authFixture(t)
	body, err := json.Marshal(validReport())
	if err != nil {
		t.Fatal(err)
	}
	r := httptest.NewRequest("POST", "/v1/board/report", bytes.NewReader(body))
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != 401 {
		t.Fatalf("unsigned report accepted: %d", w.Code)
	}
	good := sendReport(t, s, id, board, *clock, body)
	if good.Code != 204 {
		t.Fatalf("signed report rejected: %d", good.Code)
	}
	verifyPollSigned(t, s, id, board, "POST", "/v1/board/report", *clock, body, good)
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM board_reports WHERE board_id = ?", board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("unsigned request created data: %d, %v", count, err)
	}
}
