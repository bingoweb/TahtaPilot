package server

import (
	"context"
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
	count, err := s.revokeDevices(r.Context(), board, "")
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.log.Info("devices forgotten", "count", count)
	s.writeSigned(w, r, http.StatusNoContent, nil)
}

// revokeDevices revokes one phone or, for an empty device ID, every phone on the board.
func (s *Server) revokeDevices(ctx context.Context, board, device string) (int64, error) {
	now := s.now().Unix()
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback() }()
	result, err := tx.ExecContext(ctx,
		"UPDATE devices SET revoked_at = ? WHERE board_id = ? AND revoked_at IS NULL AND (? = '' OR id = ?)", now, board, device, device)
	if err != nil {
		return 0, err
	}
	count, err := result.RowsAffected()
	if err != nil {
		return 0, err
	}
	if device != "" && count == 0 {
		return 0, nil
	}
	leases, err := tx.ExecContext(ctx,
		"UPDATE leases SET ended_at = ?, end_reason = 'board' WHERE board_id = ? AND ended_at IS NULL AND (? = '' OR device_id = ?)", now, board, device, device)
	if err != nil {
		return 0, err
	}
	ended, err := leases.RowsAffected()
	if err != nil {
		return 0, err
	}
	if device == "" {
		if _, err := tx.ExecContext(ctx,
			"UPDATE pairings SET status = 'rejected' WHERE board_id = ? AND status = 'pending_approval'", board); err != nil {
			return 0, err
		}
		if _, err := tx.ExecContext(ctx,
			"DELETE FROM invites WHERE board_id = ? AND used_at IS NULL", board); err != nil {
			return 0, err
		}
	}
	if err := tx.Commit(); err != nil {
		return 0, err
	}
	if device == "" {
		s.controllers.forget(board)
	} else {
		s.controllers.forgetDevice(board, device)
	}
	if device == "" || ended > 0 {
		_ = s.enqueueController(ctx, board, map[string]any{"name": nil})
	}
	return count, nil
}
