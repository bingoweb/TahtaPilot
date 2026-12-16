package server

import (
	"crypto/ecdh"
	"crypto/rand"
	"database/sql"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"regexp"
	"time"
	"unicode"
	"unicode/utf16"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// PairingTTL is how long a first-time pairing can wait for board approval.
const PairingTTL = 5 * time.Minute

const (
	PairingPending  = "pending_approval"
	PairingApproved = "approved"
	PairingRejected = "rejected"
	PairingExpired  = "expired"
)

type pairRedeemRequest struct {
	Invite          string `json:"invite"`
	DevicePublicKey string `json:"devicePublicKey"`
	DeviceName      string `json:"deviceName"`
}

type pairDecisionRequest struct {
	PairingID string `json:"pairingId"`
	Accept    *bool  `json:"accept"`
}

var pairingIDPattern = regexp.MustCompile(`^[A-Za-z0-9_-]{22}$`)

func validPairingID(id string) bool {
	return pairingIDPattern.MatchString(id)
}

func newPairToken() (string, error) {
	raw := make([]byte, 16)
	if _, err := rand.Read(raw); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(raw), nil
}

func decodePairJSON(input io.Reader, target any) bool {
	dec := json.NewDecoder(input)
	dec.DisallowUnknownFields()
	if err := dec.Decode(target); err != nil {
		return false
	}
	var extra any
	return dec.Decode(&extra) == io.EOF
}

func pairingStatus(status string, created, now int64) string {
	if status == PairingPending && now-created > int64(PairingTTL/time.Second) {
		return PairingExpired
	}
	return status
}

func (s *Server) handlePairRedeem(w http.ResponseWriter, r *http.Request) {
	if !s.allowPerIP(r, s.now(), "pair") {
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	var req pairRedeemRequest
	if !decodePairJSON(http.MaxBytesReader(w, r.Body, 4096), &req) ||
		!validPairingID(req.Invite) || len(req.DeviceName) == 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	pub, err := base64.RawURLEncoding.Strict().DecodeString(req.DevicePublicKey)
	if err != nil || len(pub) != 65 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	if _, err := ecdh.P256().NewPublicKey(pub); err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	// The board's notification shows this name: it must say something.
	visible := false
	for _, r := range req.DeviceName {
		if unicode.IsControl(r) || r == '�' {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
			return
		}
		visible = visible || (unicode.IsGraphic(r) && !unicode.IsSpace(r))
	}
	if !visible {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	n := len(utf16.Encode([]rune(req.DeviceName)))
	if n < 1 || n > 40 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	pairingID, err := newPairToken()
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	now := s.now().Unix()
	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	var board string
	// Atomically redeem the invite; an unknown, used or expired invite is identical.
	err = tx.QueryRowContext(r.Context(),
		"UPDATE invites SET used_at = ? WHERE id = ? AND used_at IS NULL AND expires_at >= ? RETURNING board_id",
		now, inviteID(req.Invite), now).Scan(&board)
	if errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusGone, map[string]string{"error": "invite_gone"})
		return
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	status := PairingPending
	var existingID string
	err = tx.QueryRowContext(r.Context(),
		"SELECT id FROM devices WHERE board_id = ? AND public_key = ? AND revoked_at IS NULL",
		board, pub).Scan(&existingID)
	if err == nil {
		status = PairingApproved
		if _, err := tx.ExecContext(r.Context(), "UPDATE devices SET approved_at = ? WHERE id = ?", now, existingID); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return
		}
	} else if !errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	// A model-2 board shows a code the teacher types on the phone (ADR 0020 §6).
	var code string
	var codeHash any
	if status == PairingPending {
		var model int
		if err := tx.QueryRowContext(r.Context(), "SELECT state_model FROM boards WHERE id = ?", board).Scan(&model); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return
		}
		if model == 2 {
			if code, err = newPairCode(); err != nil {
				writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
				return
			}
			codeHash = pairCodeHash(pairingID, code)
		}
	}
	if _, err := tx.ExecContext(r.Context(),
		"INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at, code_hash) VALUES (?, ?, ?, ?, ?, ?, ?)",
		pairingID, board, pub, req.DeviceName, status, now, codeHash); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if status == PairingPending {
		expireFailed := func() {
			_, _ = s.db.ExecContext(r.Context(), "UPDATE pairings SET status = ? WHERE id = ?", PairingExpired, pairingID)
			s.log.Warn("pairing approval enqueue failed")
			writeJSON(w, http.StatusServiceUnavailable, map[string]string{"error": "board_unavailable"})
		}
		intentID, err := newPairToken()
		if err != nil {
			expireFailed()
			return
		}
		fields := map[string]string{"pairingId": pairingID, "deviceName": req.DeviceName}
		if code != "" {
			fields["code"] = code
		}
		args, err := json.Marshal(fields)
		if err != nil {
			expireFailed()
			return
		}
		baseRev := int64(0)
		env, err := json.Marshal(protocol.Envelope{
			V: 1, Kind: protocol.KindIntent, ID: intentID, BaseRev: &baseRev,
			Type: "system.approval", Args: args,
		})
		if err != nil {
			expireFailed()
			return
		}
		if _, err := s.Enqueue(r.Context(), board, env); err != nil {
			expireFailed()
			return
		}
	}
	reply := map[string]string{"pairingId": pairingID, "status": status}
	if code != "" {
		reply["confirm"] = "code"
	}
	writeJSON(w, http.StatusOK, reply)
}

func (s *Server) handlePairStatus(w http.ResponseWriter, r *http.Request) {
	pairingID := r.PathValue("pairingId")
	if !validPairingID(pairingID) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	var status string
	var created int64
	err := s.db.QueryRowContext(r.Context(), "SELECT status, created_at FROM pairings WHERE id = ?", pairingID).Scan(&status, &created)
	if errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": pairingStatus(status, created, s.now().Unix())})
}

func (s *Server) handlePairDecide(w http.ResponseWriter, r *http.Request) {
	var req pairDecisionRequest
	if !decodePairJSON(r.Body, &req) || !validPairingID(req.PairingID) || req.Accept == nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	board := authenticatedBoard(r)
	now := s.now().Unix()
	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	var status, name string
	var created int64
	var pub, codeHash []byte
	err = tx.QueryRowContext(r.Context(),
		"SELECT status, created_at, device_public_key, device_name, code_hash FROM pairings WHERE id = ? AND board_id = ?",
		req.PairingID, board).Scan(&status, &created, &pub, &name, &codeHash)
	if errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if pairingStatus(status, created, now) == PairingExpired {
		writeJSON(w, http.StatusConflict, map[string]string{"error": "expired"})
		return
	}
	if status != PairingPending {
		writeJSON(w, http.StatusConflict, map[string]string{"error": "already_decided"})
		return
	}
	// A code pairing is approved only by the code on the phone; the board's
	// notification can only reject it (its Reddet button, ADR 0020 §6).
	if *req.Accept && len(codeHash) > 0 {
		body, _ := json.Marshal(map[string]string{"error": "code_required"})
		s.writeSigned(w, r, http.StatusConflict, body)
		return
	}
	decided := PairingRejected
	if *req.Accept {
		decided = PairingApproved
		if err := insertApprovedDevice(r.Context(), tx, board, pub, name, now); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return
		}
	}
	if _, err := tx.ExecContext(r.Context(), "UPDATE pairings SET status = ? WHERE id = ? AND board_id = ?",
		decided, req.PairingID, board); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	body, err := json.Marshal(map[string]string{"status": decided})
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.writeSigned(w, r, http.StatusOK, body)
}
