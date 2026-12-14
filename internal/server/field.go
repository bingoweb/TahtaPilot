package server

import (
	"context"
	"net/http"
	"slices"
	"strconv"
	"strings"
	"time"
)

func (s *Server) recordField(board, kind string, value int64, detail string) {
	now := s.now()
	_, err := s.db.ExecContext(context.Background(),
		"INSERT INTO field_events (board_id, at, kind, value, detail) VALUES (?, ?, ?, ?, ?)",
		board, now.UnixMilli(), kind, value, detail)
	s.fieldRecordMu.Lock()
	defer s.fieldRecordMu.Unlock()
	if s.fieldPrunedAt.IsZero() || now.Sub(s.fieldPrunedAt) >= time.Hour {
		s.fieldPrunedAt = now
		_, pruneErr := s.db.ExecContext(context.Background(), "DELETE FROM field_events WHERE at < ?", now.Add(-7*24*time.Hour).UnixMilli())
		if err == nil {
			err = pruneErr
		}
	}
	if err != nil && (s.fieldWarnedAt.IsZero() || now.Sub(s.fieldWarnedAt) >= time.Minute) {
		s.fieldWarnedAt = now
		s.log.Warn("field record failed")
	}
}

type fieldDistribution struct {
	Count int   `json:"count"`
	P50   int64 `json:"p50"`
	P95   int64 `json:"p95"`
	Max   int64 `json:"max"`
}

type fieldTypeSummary struct {
	Count int   `json:"count"`
	P95   int64 `json:"p95"`
}

type fieldGap struct {
	At int64 `json:"at"`
	S  int64 `json:"s"`
}

type fieldSelftest struct {
	At     int64    `json:"at"`
	OK     bool     `json:"ok"`
	Failed []string `json:"failed"`
}

type fieldSummary struct {
	Board string `json:"board"`
	From  int64  `json:"from"`
	To    int64  `json:"to"`
	Acks  struct {
		fieldDistribution
		ByType map[string]fieldTypeSummary `json:"byType"`
	} `json:"acks"`
	BoardGaps struct {
		Count    int        `json:"count"`
		LongestS int64      `json:"longestS"`
		Last     []fieldGap `json:"last"`
	} `json:"boardGaps"`
	PhoneReady fieldDistribution `json:"phoneReady"`
	PhoneGaps  struct {
		Count int   `json:"count"`
		P95   int64 `json:"p95"`
		Max   int64 `json:"max"`
	} `json:"phoneGaps"`
	Selftests []fieldSelftest `json:"selftests"`
}

func summarizeFieldValues(values []int64) fieldDistribution {
	n := len(values)
	if n == 0 {
		return fieldDistribution{}
	}
	slices.Sort(values)
	return fieldDistribution{Count: n, P50: values[(n*50+99)/100-1], P95: values[(n*95+99)/100-1], Max: values[n-1]}
}

func (s *Server) fieldSummary(ctx context.Context, board string, from, to int64) (fieldSummary, error) {
	out := fieldSummary{Board: board, From: from, To: to, Selftests: []fieldSelftest{}}
	out.Acks.ByType = make(map[string]fieldTypeSummary)
	out.BoardGaps.Last = []fieldGap{}
	rows, err := s.db.QueryContext(ctx,
		"SELECT at, kind, value, detail FROM field_events WHERE board_id = ? AND at >= ? AND at <= ? ORDER BY at DESC, rowid DESC",
		board, from, to)
	if err != nil {
		return out, err
	}
	defer rows.Close()
	var acks, ready, phoneGaps []int64
	byType := make(map[string][]int64)
	for rows.Next() {
		var at, value int64
		var kind, detail string
		if err := rows.Scan(&at, &kind, &value, &detail); err != nil {
			return out, err
		}
		switch kind {
		case "ack":
			acks = append(acks, value)
			byType[detail] = append(byType[detail], value)
		case "board_gap":
			out.BoardGaps.Count++
			out.BoardGaps.LongestS = max(out.BoardGaps.LongestS, value)
			if len(out.BoardGaps.Last) < 50 {
				out.BoardGaps.Last = append(out.BoardGaps.Last, fieldGap{At: at, S: value})
			}
		case "phone_ready":
			ready = append(ready, value)
		case "phone_gap":
			phoneGaps = append(phoneGaps, value)
		case "selftest":
			if len(out.Selftests) < 20 {
				failed := []string{}
				if detail != "" {
					failed = strings.Split(detail, ",")
				}
				out.Selftests = append(out.Selftests, fieldSelftest{At: at, OK: value == 1, Failed: failed})
			}
		}
	}
	if err := rows.Err(); err != nil {
		return out, err
	}
	out.Acks.fieldDistribution = summarizeFieldValues(acks)
	for kind, values := range byType {
		summary := summarizeFieldValues(values)
		out.Acks.ByType[kind] = fieldTypeSummary{Count: summary.Count, P95: summary.P95}
	}
	out.PhoneReady = summarizeFieldValues(ready)
	gaps := summarizeFieldValues(phoneGaps)
	out.PhoneGaps.Count, out.PhoneGaps.P95, out.PhoneGaps.Max = gaps.Count, gaps.P95, gaps.Max
	return out, nil
}

func (s *Server) handleLabField(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	hours := 24
	if raw, ok := r.URL.Query()["hours"]; ok {
		var err error
		if len(raw) == 1 {
			hours, err = strconv.Atoi(raw[0])
		}
		if len(raw) != 1 || err != nil || hours < 1 || hours > 168 {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_hours"})
			return board, "field"
		}
	}
	if !s.labBoardExists(r.Context(), board) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, "field"
	}
	now := s.now()
	out, err := s.fieldSummary(r.Context(), board, now.Add(-time.Duration(hours)*time.Hour).UnixMilli(), now.UnixMilli())
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, "field"
	}
	writeJSON(w, http.StatusOK, out)
	return board, "field"
}
