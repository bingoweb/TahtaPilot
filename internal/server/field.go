package server

import (
	"context"
	"net/http"
	"slices"
	"strconv"
	"strings"
	"time"
)

const fieldBufferLimit = 4096

type fieldEvent struct {
	board  string
	at     int64
	kind   string
	value  int64
	detail string
}

func (s *Server) recordField(board, kind string, value int64, detail string) {
	event := fieldEvent{board: board, at: s.now().UnixMilli(), kind: kind, value: value, detail: detail}
	s.fieldBufMu.Lock()
	defer s.fieldBufMu.Unlock()
	if len(s.fieldBuf) == fieldBufferLimit {
		copy(s.fieldBuf, s.fieldBuf[1:])
		s.fieldBuf = s.fieldBuf[:fieldBufferLimit-1]
		s.fieldDropped++
	}
	s.fieldBuf = append(s.fieldBuf, event)
}

func (s *Server) insertFieldEvents(ctx context.Context, events []fieldEvent) error {
	if len(events) == 0 {
		return nil
	}
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()
	stmt, err := tx.PrepareContext(ctx,
		"INSERT INTO field_events (board_id, at, kind, value, detail) VALUES (?, ?, ?, ?, ?)")
	if err != nil {
		return err
	}
	defer stmt.Close()
	for _, event := range events {
		if _, err := stmt.ExecContext(ctx, event.board, event.at, event.kind, event.value, event.detail); err != nil {
			return err
		}
	}
	return tx.Commit()
}

// flushField writes the buffered events. The caller's cancellation never applies:
// the buffer is already taken, so an abandoned lab request must not drop it.
func (s *Server) flushField(ctx context.Context) {
	ctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), 5*time.Second)
	defer cancel()
	s.fieldFlushMu.Lock()
	defer s.fieldFlushMu.Unlock()

	s.fieldBufMu.Lock()
	events, dropped := s.fieldBuf, s.fieldDropped
	s.fieldBuf, s.fieldDropped = nil, 0
	s.fieldBufMu.Unlock()

	if dropped > 0 {
		s.log.Warn("field events dropped", "n", dropped)
	}
	now := s.now()
	err := s.insertFieldEvents(ctx, events)
	if s.fieldPrunedAt.IsZero() || now.Sub(s.fieldPrunedAt) >= time.Hour {
		s.fieldPrunedAt = now
		_, pruneErr := s.db.ExecContext(ctx, "DELETE FROM field_events WHERE at < ?", now.Add(-7*24*time.Hour).UnixMilli())
		if err == nil {
			err = pruneErr
		}
	}
	if err != nil && (s.fieldWarnedAt.IsZero() || now.Sub(s.fieldWarnedAt) >= time.Minute) {
		s.fieldWarnedAt = now
		s.log.Warn("field record failed", "n", len(events), "err", err)
	}
}

// RunFieldWriter flushes buffered measurements every second and on shutdown.
func (s *Server) RunFieldWriter(ctx context.Context) {
	ticker := time.NewTicker(time.Second)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			s.flushField(ctx)
			return
		case <-ticker.C:
			s.flushField(ctx)
		}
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
	s.flushField(r.Context())
	now := s.now()
	out, err := s.fieldSummary(r.Context(), board, now.Add(-time.Duration(hours)*time.Hour).UnixMilli(), now.UnixMilli())
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, "field"
	}
	writeJSON(w, http.StatusOK, out)
	return board, "field"
}
