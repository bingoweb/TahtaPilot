package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

const (
	LeaseHeartbeat     = 30 * time.Second
	LeaseTimeout       = 2 * time.Minute
	LeaseSweepInterval = 15 * time.Second
)

var ErrDeviceUnknown = errors.New("device not approved for board")

func (s *Server) enqueueController(ctx context.Context, board string, args map[string]any) error {
	id, err := newPairToken()
	if err != nil {
		return err
	}
	rawArgs, err := json.Marshal(args)
	if err != nil {
		return err
	}
	rev := int64(0)
	payload, err := json.Marshal(protocol.Envelope{
		V: protocol.Version, Kind: protocol.KindIntent, ID: id,
		BaseRev: &rev, Type: "system.controller", Args: rawArgs,
	})
	if err != nil {
		return err
	}
	_, err = s.Enqueue(ctx, board, payload)
	return err
}

// AcquireLease replaces an existing board lease atomically, then notifies the board.
func (s *Server) AcquireLease(ctx context.Context, board, deviceID string) (leaseID string, err error) {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback() }()
	var name string
	err = tx.QueryRowContext(ctx,
		"SELECT name FROM devices WHERE id = ? AND board_id = ? AND revoked_at IS NULL",
		deviceID, board).Scan(&name)
	if errors.Is(err, sql.ErrNoRows) {
		return "", ErrDeviceUnknown
	}
	if err != nil {
		return "", err
	}
	id, err := newPairToken()
	if err != nil {
		return "", err
	}
	now := s.now().Unix()
	if _, err := tx.ExecContext(ctx,
		"UPDATE leases SET ended_at = ?, end_reason = 'replaced' WHERE board_id = ? AND ended_at IS NULL",
		now, board); err != nil {
		return "", err
	}
	if _, err := tx.ExecContext(ctx,
		"INSERT INTO leases (id, board_id, device_id, granted_at, last_heartbeat_at) VALUES (?, ?, ?, ?, ?)",
		id, board, deviceID, now, now); err != nil {
		return "", err
	}
	if err := tx.Commit(); err != nil {
		return "", err
	}
	if err := s.enqueueController(ctx, board, map[string]any{
		"name":  name,
		"since": s.now().UTC().Format(time.RFC3339),
	}); err != nil {
		s.log.Warn("controller notice enqueue failed")
	}
	return id, nil
}

// Heartbeat extends only an active control lease.
func (s *Server) Heartbeat(ctx context.Context, leaseID string) bool {
	result, err := s.db.ExecContext(ctx,
		"UPDATE leases SET last_heartbeat_at = ? WHERE id = ? AND ended_at IS NULL",
		s.now().Unix(), leaseID)
	if err != nil {
		return false
	}
	count, err := result.RowsAffected()
	return err == nil && count == 1
}

func (s *Server) leaseEndReason(ctx context.Context, lease string) (reason string, open bool) {
	var endedAt sql.NullInt64
	var endReason sql.NullString
	if err := s.db.QueryRowContext(ctx,
		"SELECT ended_at, end_reason FROM leases WHERE id = ?", lease).Scan(&endedAt, &endReason); err != nil {
		return "", false
	}
	if !endedAt.Valid {
		return "", true
	}
	return endReason.String, false
}

// EndLease atomically closes an active lease and clears the board owner as needed.
func (s *Server) EndLease(ctx context.Context, leaseID, reason string) bool {
	var board string
	err := s.db.QueryRowContext(ctx,
		"UPDATE leases SET ended_at = ?, end_reason = ? WHERE id = ? AND ended_at IS NULL RETURNING board_id",
		s.now().Unix(), reason, leaseID).Scan(&board)
	if err != nil {
		return false
	}
	if reason != "phone" {
		_ = s.enqueueController(ctx, board, map[string]any{"name": nil})
	}
	return true
}

// sweepLeases reads stale identifiers before closing leases: Enqueue uses the same DB connection.
func (s *Server) sweepLeases(ctx context.Context) {
	rows, err := s.db.QueryContext(ctx,
		"SELECT id FROM leases WHERE ended_at IS NULL AND last_heartbeat_at < ?",
		s.now().Unix()-int64(LeaseTimeout/time.Second))
	if err != nil {
		return
	}
	var ids []string
	for rows.Next() {
		var id string
		if err := rows.Scan(&id); err != nil {
			_ = rows.Close()
			return
		}
		ids = append(ids, id)
	}
	if err := rows.Err(); err != nil {
		_ = rows.Close()
		return
	}
	_ = rows.Close()
	for _, id := range ids {
		if ctx.Err() != nil {
			return
		}
		s.EndLease(ctx, id, "timeout")
	}
}

// RunLeaseSweeper expires idle leases without a class- or session-length limit.
func (s *Server) RunLeaseSweeper(ctx context.Context) {
	ticker := time.NewTicker(LeaseSweepInterval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			s.sweepLeases(ctx)
		}
	}
}

// handleBoardLeaseEnd accepts only a signed, bodyless command from the board.
func (s *Server) handleBoardLeaseEnd(w http.ResponseWriter, r *http.Request) {
	body, err := io.ReadAll(io.LimitReader(r.Body, 1))
	if err != nil || len(body) != 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	board := authenticatedBoard(r)
	var id string
	err = s.db.QueryRowContext(r.Context(),
		"SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", board).Scan(&id)
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err == nil {
		s.EndLease(r.Context(), id, "board")
	}
	s.writeSigned(w, r, http.StatusNoContent, nil)
}
