package server

import (
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

const StaleIntentAge = 60 * time.Second

func (s *Server) handlePoll(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	s.fieldMu.Lock()
	s.polls[board]++
	n := s.polls[board]
	s.fieldMu.Unlock()
	defer func() {
		s.fieldMu.Lock()
		s.polls[board]--
		if s.polls[board] == 0 {
			delete(s.polls, board)
		}
		s.fieldMu.Unlock()
	}()
	if n > 1 {
		s.log.Warn("field board parallel polls", "board", board[:8], "n", n)
	}
	raw := r.URL.Query()["cursor"]
	clock := r.URL.Query()["clock"]
	labParam := r.URL.Query()["lab"]
	if len(labParam) > 1 || (len(labParam) == 1 && labParam[0] != "1") {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
		return
	}
	wantLab := len(labParam) == 1 && s.labEnabled()
	if len(clock) > 1 || (len(clock) == 1 && clock[0] != "1") {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
		return
	}
	if len(raw) != 1 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
		return
	}
	cursor, err := strconv.ParseInt(raw[0], 10, 64)
	if err != nil || cursor < 0 || cursor > protocol.MaxCursor || strconv.FormatInt(cursor, 10) != raw[0] {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
		return
	}
	// model=2 marks a Rust board (ADR 0020 §8); its absence a model-1 board, so
	// a board that falls back to the Go service is treated as model 1 again.
	modelParam := r.URL.Query()["model"]
	if len(modelParam) > 1 || (len(modelParam) == 1 && modelParam[0] != "2") {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
		return
	}
	model := 1
	if len(modelParam) == 1 {
		model = 2
	}
	if _, err := s.db.ExecContext(r.Context(), "UPDATE boards SET state_model = ? WHERE id = ? AND state_model <> ?", model, board, model); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	var head int64
	if err := s.db.QueryRowContext(r.Context(), "SELECT queue_seq FROM boards WHERE id = ?", board).Scan(&head); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if cursor > head {
		body, _ := json.Marshal(protocol.CursorAhead{Error: "cursor_ahead", Cursor: head})
		s.writeSigned(w, r, http.StatusConflict, body)
		return
	}
	if _, err := s.db.ExecContext(r.Context(), "DELETE FROM queue WHERE board_id = ? AND seq <= ?", board, cursor); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	wake := s.hub.wait(board) // before reading: an enqueue after the read still wakes us
	resp, err := s.readQueue(r.Context(), board, cursor)
	var lab []json.RawMessage
	if err == nil && wantLab {
		lab, err = s.labDue(r.Context(), board)
	}
	if err == nil && len(resp.Envelopes) == 0 && len(lab) == 0 {
		timer := time.NewTimer(s.cfg.PollHold)
		defer timer.Stop()
		select {
		case <-r.Context().Done():
			return
		case <-timer.C:
		case <-wake:
		}
		resp, err = s.readQueue(r.Context(), board, cursor)
		if err == nil && wantLab {
			lab, err = s.labDue(r.Context(), board)
		}
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	resp.Update = s.updateSignal.Load()
	if len(lab) > 0 {
		resp.Lab = lab
	}
	if len(clock) == 1 {
		resp.ServerTime = s.now().UnixMilli()
		if info, err := os.Stat(filepath.Join(filepath.Dir(s.cfg.DBPath), "selftest-request")); err == nil {
			resp.Selftest = info.ModTime().Unix()
		}
	}
	body, err := json.Marshal(resp)

	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.writeSigned(w, r, http.StatusOK, body)
}

// readQueue never keeps rows open after it returns, so the hold does not pin
// the single database connection.
func (s *Server) readQueue(ctx context.Context, board string, cursor int64) (protocol.PollResponse, error) {
	rows, err := s.db.QueryContext(ctx, "SELECT seq, envelope, created_at FROM queue WHERE board_id = ? AND seq > ? ORDER BY seq LIMIT ?",
		board, cursor, protocol.MaxPollEnvelopes)
	if err != nil {
		return protocol.PollResponse{}, err
	}
	defer rows.Close()
	out := protocol.PollResponse{Cursor: cursor, Envelopes: []json.RawMessage{}}
	for rows.Next() {
		var seq int64
		var env []byte
		var createdAt int64
		if err := rows.Scan(&seq, &env, &createdAt); err != nil {
			return protocol.PollResponse{}, err
		}
		out.Cursor = seq
		decoded, err := protocol.Decode(env)
		if err != nil {
			s.log.Warn("undecodable queue envelope skipped", "seq", seq)
			continue
		}
		if s.now().Sub(time.Unix(createdAt, 0)) > StaleIntentAge &&
			(decoded.Kind == protocol.KindSync || (decoded.Kind == protocol.KindIntent && !strings.HasPrefix(decoded.Type, "system."))) {
			continue
		}
		out.Envelopes = append(out.Envelopes, json.RawMessage(env))
	}
	return out, rows.Err()
}

func (s *Server) handleEvents(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	bad := func() { writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_envelope"}) }
	var req protocol.EventsRequest
	dec := json.NewDecoder(r.Body)
	dec.DisallowUnknownFields()
	if err := dec.Decode(&req); err != nil || dec.More() || len(req.Envelopes) == 0 || len(req.Envelopes) > protocol.MaxEventEnvelopes {
		bad()
		return
	}
	for _, raw := range req.Envelopes {
		env, err := protocol.Decode(raw)
		if err != nil || (env.Kind != protocol.KindAck && env.Kind != protocol.KindState) {
			bad()
			return
		}
	}
	s.events.Publish(board, req.Envelopes)
	s.writeSigned(w, r, http.StatusNoContent, nil)
}

func (s *Server) writeSigned(w http.ResponseWriter, r *http.Request, status int, body []byte) {
	canon := protocol.ResponseCanonical(r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderBoard),
		r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig), status, body)
	h := w.Header()
	h.Set(protocol.HeaderServerSig, base64.RawURLEncoding.EncodeToString(ed25519.Sign(s.key.Private, canon)))
	h.Set("Cache-Control", "no-store")
	if len(body) > 0 {
		h.Set("Content-Type", "application/json")
	}
	w.WriteHeader(status)
	_, _ = w.Write(body)
}
