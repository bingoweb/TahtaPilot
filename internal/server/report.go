package server

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"net/http"
	"regexp"
	"strings"
	"unicode/utf8"
)

type boardCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"`
	Detail string `json:"detail"`
}

type boardReport struct {
	Version string       `json:"version"`
	Commit  string       `json:"commit"`
	Checks  []boardCheck `json:"checks"`
	At      int64        `json:"at"`
}

var reportVersionPattern = regexp.MustCompile("^\\d+\\.\\d{3}$")
var reportCommitPattern = regexp.MustCompile("^[0-9a-f]{40}$")

func validBoardReport(report boardReport) bool {
	if !reportVersionPattern.MatchString(report.Version) || !reportCommitPattern.MatchString(report.Commit) ||
		len(report.Checks) < 1 || len(report.Checks) > 9 || report.At <= 0 {
		return false
	}
	for _, check := range report.Checks {
		switch check.Name {
		case "version", "server", "clock", "shell", "office", "media", "vault", "stage", "system":
		default:
			return false
		}
		if check.State != "passed" && check.State != "failed" {
			return false
		}
		if utf8.RuneCountInString(check.Detail) > 120 {
			return false
		}
	}
	return true
}

// handleBoardReport stores an authenticated self-test and retains 50 per board.
func (s *Server) handleBoardReport(w http.ResponseWriter, r *http.Request) {
	bad := func() { writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"}) }
	body, ok := requestBody(w, r, 16*1024)
	if !ok {
		return
	}
	var result boardReport
	dec := json.NewDecoder(bytes.NewReader(body))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&result); err != nil || dec.Decode(new(any)) != io.EOF || !validBoardReport(result) {
		bad()
		return
	}
	board := authenticatedBoard(r)
	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	_, err = tx.ExecContext(r.Context(),
		"INSERT INTO board_reports (board_id, received_at, body) VALUES (?, ?, ?)",
		board, s.now().Unix(), string(body))
	if err == nil {
		_, err = tx.ExecContext(r.Context(), "DELETE FROM board_reports WHERE board_id = ? AND id NOT IN (SELECT id FROM board_reports WHERE board_id = ? ORDER BY id DESC LIMIT 50)", board, board)
	}
	if err != nil || tx.Commit() != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	var failed []string
	for _, check := range result.Checks {
		if check.State == "failed" {
			failed = append(failed, check.Name)
		}
	}
	s.log.Info("field selftest", "board", board[:8], "version", result.Version, "failed", strings.Join(failed, ","))
	var passed int64
	if len(failed) == 0 {
		passed = 1
	}
	s.recordField(board, "selftest", passed, strings.Join(failed, ","))
	s.writeSigned(w, r, http.StatusNoContent, nil)
	if s.cfg.GitHubStatusToken != "" {
		var boardName string
		if err := s.db.QueryRowContext(r.Context(), "SELECT name FROM boards WHERE id = ?", board).Scan(&boardName); err != nil {
			s.log.Warn("board report status name unavailable")
			return
		}
		go func() {
			if err := s.postGitHubStatus(context.Background(), boardName, result); err != nil {
				s.log.Warn("GitHub commit status delivery failed")
			}
		}()
	}
}
