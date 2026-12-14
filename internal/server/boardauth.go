package server

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"database/sql"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

type boardContextKey struct{}

func authenticatedBoard(r *http.Request) string {
	id, _ := r.Context().Value(boardContextKey{}).(string)
	return id
}

func (s *Server) withBoardAuth(next http.Handler) http.Handler {
	return s.withBoardAuthLimit(64*1024, next)
}

// withBoardAuthLimit is withBoardAuth with a route-specific body limit (P-27).
// The board lookup still happens before the body is read.
func (s *Server) withBoardAuthLimit(limit int64, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		unauthorized := func() { writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "unauthorized"}) }
		board, ts, sig := r.Header.Get(reqsign.HeaderBoard), r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig)
		for _, key := range []string{reqsign.HeaderBoard, reqsign.HeaderTime, reqsign.HeaderSig} {
			if len(r.Header.Values(key)) != 1 {
				unauthorized()
				return
			}
		}
		if len(board) != 64 || len(ts) > 32 || len(sig) > 100 {
			unauthorized()
			return
		}
		var pub []byte
		err := s.db.QueryRowContext(r.Context(), "SELECT public_key FROM boards WHERE id = ?", board).Scan(&pub)
		if errors.Is(err, sql.ErrNoRows) || (err == nil && len(pub) != ed25519.PublicKeySize) {
			unauthorized()
			return
		}
		if err != nil {
			writeJSON(w, 500, map[string]string{"error": "internal"})
			return
		}
		body, ok := requestBody(w, r, limit)
		if !ok {
			return
		}
		now := s.now()
		// RequestURI includes the escaped path and query: cursor changes must invalidate the signature.
		if err := reqsign.Verify(pub, r.Method, r.URL.RequestURI(), ts, sig, body, now); err != nil {
			if errors.Is(err, reqsign.ErrSkew) {
				answer, _ := json.Marshal(protocol.ClockSkew{Error: "clock_skew", ServerTime: s.now().UnixMilli()})
				s.writeSigned(w, r, http.StatusUnauthorized, answer)
				return
			}
			unauthorized()
			return
		}
		unix, _ := strconv.ParseInt(ts, 10, 64)
		decoded, _ := base64.RawURLEncoding.DecodeString(sig)
		key := replayKey{board: board, unix: unix}
		copy(key.signature[:], decoded)
		accepted, full := s.rememberRequest(key, now)
		if !accepted {
			if full {
				writeJSON(w, 503, map[string]string{"error": "busy"})
			} else {
				unauthorized()
			}
			return
		}
		s.fieldMu.Lock()
		if previous, ok := s.boardSeen[board]; ok && now.Sub(previous) > s.cfg.PollHold+15*time.Second {
			s.log.Info("field board gap", "board", board[:8], "s", int64(now.Sub(previous)/time.Second))
			s.recordField(board, "board_gap", int64(now.Sub(previous)/time.Second), "")
		}
		s.boardSeen[board] = now
		s.fieldMu.Unlock()
		if _, err := s.db.ExecContext(r.Context(), "UPDATE boards SET last_seen_at = ? WHERE id = ? AND (last_seen_at IS NULL OR last_seen_at <= ?)", now.Unix(), board, now.Unix()-30); err != nil {
			writeJSON(w, 500, map[string]string{"error": "internal"})
			return
		}
		next.ServeHTTP(w, r.WithContext(context.WithValue(r.Context(), boardContextKey{}, board)))
	})
}

func requestBody(w http.ResponseWriter, r *http.Request, limit int64) ([]byte, bool) {
	body := http.MaxBytesReader(w, r.Body, limit)
	data, err := io.ReadAll(body)
	_ = body.Close()
	if err != nil {
		status := http.StatusBadRequest
		var tooLarge *http.MaxBytesError
		if errors.As(err, &tooLarge) {
			status = http.StatusRequestEntityTooLarge
		}
		writeJSON(w, status, map[string]string{"error": "bad_request"})
		return nil, false
	}
	r.Body = io.NopCloser(bytes.NewReader(data))
	return data, true
}
