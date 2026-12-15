package server

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"math/big"
	"net/http"
	"regexp"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// PairCodeTries wrong codes reject a pairing (ADR 0020 §6).
const PairCodeTries = 3

var pairCodePattern = regexp.MustCompile(`^[0-9]{4}$`)

type pairConfirmRequest struct {
	PairingID string `json:"pairingId"`
	Code      string `json:"code"`
}

// newPairCode draws a uniform 4-digit code.
func newPairCode() (string, error) {
	n, err := rand.Int(rand.Reader, big.NewInt(10000))
	if err != nil {
		return "", err
	}
	return fmt.Sprintf("%04d", n.Int64()), nil
}

// pairCodeHash binds the code to its pairing, so a stored hash says nothing
// about another pairing's code.
func pairCodeHash(pairingID, code string) []byte {
	sum := sha256.Sum256([]byte("tahtapilot-pair-code-v1\n" + pairingID + "\n" + code))
	return sum[:]
}

// insertApprovedDevice records a paired phone; reapproving a revoked device
// does not create a second row.
func insertApprovedDevice(ctx context.Context, tx *sql.Tx, board string, pub []byte, name string, now int64) error {
	deviceID, err := newPairToken()
	if err != nil {
		return err
	}
	_, err = tx.ExecContext(ctx,
		`INSERT INTO devices (id, board_id, public_key, name, approved_at) VALUES (?, ?, ?, ?, ?)
   ON CONFLICT (board_id, public_key) DO UPDATE SET name = excluded.name, approved_at = excluded.approved_at, revoked_at = NULL`,
		deviceID, board, pub, name, now)
	return err
}

// enqueueApprovalClose closes that pairing's notification on the board; it
// still runs when the phone has already hung up. The board also closes the
// notification by itself after PairingTTL.
func (s *Server) enqueueApprovalClose(ctx context.Context, board, pairingID, outcome string) {
	ctx = context.WithoutCancel(ctx)
	intentID, err := newPairToken()
	if err == nil {
		var args, env []byte
		args, err = json.Marshal(map[string]string{"pairingId": pairingID, "outcome": outcome})
		if err == nil {
			baseRev := int64(0)
			env, err = json.Marshal(protocol.Envelope{
				V: 1, Kind: protocol.KindIntent, ID: intentID, BaseRev: &baseRev,
				Type: "system.approval", Args: args,
			})
		}
		if err == nil {
			_, err = s.Enqueue(ctx, board, env)
		}
	}
	if err != nil {
		s.log.Warn("pairing notice clear enqueue failed")
	}
}

// handlePairConfirm checks the code a model-2 board showed in its
// notification. The phone's key was already bound to the pairing at redeem.
func (s *Server) handlePairConfirm(w http.ResponseWriter, r *http.Request) {
	// Its own bucket: a teacher redeems once and may need three tries.
	if !s.allowPerIP(r, s.now(), "pair-confirm") {
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	var req pairConfirmRequest
	if !decodePairJSON(http.MaxBytesReader(w, r.Body, 4096), &req) ||
		!validPairingID(req.PairingID) || !pairCodePattern.MatchString(req.Code) {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	now := s.now().Unix()
	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	var board, status, name string
	var created int64
	var pub, codeHash []byte
	err = tx.QueryRowContext(r.Context(),
		"SELECT board_id, status, created_at, device_public_key, device_name, code_hash FROM pairings WHERE id = ?",
		req.PairingID).Scan(&board, &status, &created, &pub, &name, &codeHash)
	if errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	switch {
	case pairingStatus(status, created, now) == PairingExpired:
		writeJSON(w, http.StatusConflict, map[string]string{"error": "expired"})
		return
	case status != PairingPending:
		writeJSON(w, http.StatusConflict, map[string]string{"error": "already_decided", "status": status})
		return
	case len(codeHash) == 0:
		writeJSON(w, http.StatusConflict, map[string]string{"error": "no_code"})
		return
	}
	if subtle.ConstantTimeCompare(pairCodeHash(req.PairingID, req.Code), codeHash) != 1 {
		var tries int
		if err := tx.QueryRowContext(r.Context(),
			"UPDATE pairings SET code_tries = code_tries + 1 WHERE id = ? RETURNING code_tries",
			req.PairingID).Scan(&tries); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return
		}
		left := max(PairCodeTries-tries, 0)
		if left == 0 {
			if _, err := tx.ExecContext(r.Context(), "UPDATE pairings SET status = ? WHERE id = ?",
				PairingRejected, req.PairingID); err != nil {
				writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
				return
			}
		}
		if err := tx.Commit(); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return
		}
		if left == 0 {
			s.enqueueApprovalClose(r.Context(), board, req.PairingID, PairingRejected)
		}
		writeJSON(w, http.StatusForbidden, map[string]any{"error": "wrong_code", "left": left})
		return
	}
	if err := insertApprovedDevice(r.Context(), tx, board, pub, name, now); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if _, err := tx.ExecContext(r.Context(), "UPDATE pairings SET status = ? WHERE id = ?",
		PairingApproved, req.PairingID); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.enqueueApprovalClose(r.Context(), board, req.PairingID, PairingApproved)
	writeJSON(w, http.StatusOK, map[string]string{"status": PairingApproved})
}
