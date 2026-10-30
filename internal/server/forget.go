package server

import (
	"io"
	"net/http"
)

// handleForgetDevices revokes every phone using an authenticated, bodyless board request.
func (s *Server) handleForgetDevices(w http.ResponseWriter, r *http.Request) {
	body, err := io.ReadAll(io.LimitReader(r.Body, 1))
	if err != nil || len(body) != 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	board := authenticatedBoard(r)
	ctx := r.Context()
	now := s.now().Unix()
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	result, err := tx.ExecContext(ctx,
		"UPDATE devices SET revoked_at = ? WHERE board_id = ? AND revoked_at IS NULL", now, board)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	count, err := result.RowsAffected()
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if _, err := tx.ExecContext(ctx,
		"UPDATE leases SET ended_at = ?, end_reason = 'board' WHERE board_id = ? AND ended_at IS NULL", now, board); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if _, err := tx.ExecContext(ctx,
		"UPDATE pairings SET status = 'rejected' WHERE board_id = ? AND status = 'pending_approval'", board); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if _, err := tx.ExecContext(ctx,
		"DELETE FROM invites WHERE board_id = ? AND used_at IS NULL", board); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.controllers.forget(board)
	_ = s.enqueueController(ctx, board, map[string]any{"name": nil})
	s.log.Info("devices forgotten", "count", count)
	s.writeSigned(w, r, http.StatusNoContent, nil)
}
