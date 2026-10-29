package server

import (
	"crypto/sha256"
	"crypto/subtle"
	"database/sql"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"mime"
	"net/http"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func (s *Server) handleEnroll(w http.ResponseWriter, r *http.Request) {
	if s.cfg.EnrollmentMode != "open" && s.cfg.ActivationCode == "" {
		writeJSON(w, http.StatusServiceUnavailable, map[string]string{"error": "enrollment_disabled"})
		return
	}
	if !s.allowEnrollment(r, s.now()) {
		w.Header().Set("Retry-After", "60")
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	media, _, err := mime.ParseMediaType(r.Header.Get("Content-Type"))
	if err != nil || media != "application/json" {
		writeJSON(w, http.StatusUnsupportedMediaType, map[string]string{"error": "bad_request"})
		return
	}
	body, ok := requestBody(w, r, protocol.MaxEnrollmentBytes)
	if !ok {
		return
	}
	value, err := protocol.DecodeEnrollmentRequest(body)
	if err != nil || strings.TrimSpace(value.Name) == "" {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	if s.cfg.EnrollmentMode == "open" {
		s.handleOpenEnroll(w, r, value)
		return
	}
	// Equal-sized digests avoid leaking the configured code's length in the comparison.
	got, want := sha256.Sum256([]byte(value.ActivationCode)), sha256.Sum256([]byte(s.cfg.ActivationCode))
	if subtle.ConstantTimeCompare(got[:], want[:]) != 1 {
		writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "unauthorized"})
		return
	}
	pub, _ := base64.RawURLEncoding.DecodeString(value.PublicKey)
	sum := sha256.Sum256(pub)
	board := hex.EncodeToString(sum[:])
	_, err = s.db.ExecContext(r.Context(), `INSERT INTO boards (id, public_key, name, enrolled_at)
		VALUES (?, ?, ?, ?) ON CONFLICT(public_key) DO NOTHING`, board, pub, value.Name, s.now().Unix())
	if err != nil {
		writeJSON(w, 500, map[string]string{"error": "internal"})
		return
	}
	if err := s.db.QueryRowContext(r.Context(), "SELECT id FROM boards WHERE public_key = ?", pub).Scan(&board); err != nil {
		writeJSON(w, 500, map[string]string{"error": "internal"})
		return
	}
	writeJSON(w, http.StatusOK, protocol.EnrollmentResponse{BoardID: board, ServerPublicKey: s.key.PublicKeyBase64()})
}

// handleOpenEnroll serializes the existing-key check, board cap, and insert
// on the same SQLite transaction. The server uses one database connection.
func (s *Server) handleOpenEnroll(w http.ResponseWriter, r *http.Request, value protocol.EnrollmentRequest) {
	pub, _ := base64.RawURLEncoding.DecodeString(value.PublicKey)
	sum := sha256.Sum256(pub)
	board := hex.EncodeToString(sum[:])
	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer tx.Rollback()
	var existing string
	err = tx.QueryRowContext(r.Context(), "SELECT id FROM boards WHERE public_key = ?", pub).Scan(&existing)
	if err == nil {
		writeJSON(w, http.StatusOK, protocol.EnrollmentResponse{BoardID: existing, ServerPublicKey: s.key.PublicKeyBase64()})
		return
	}
	if !errors.Is(err, sql.ErrNoRows) {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	var count int
	if err := tx.QueryRowContext(r.Context(), "SELECT COUNT(*) FROM boards").Scan(&count); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if count >= s.cfg.MaxBoards {
		writeJSON(w, http.StatusServiceUnavailable, map[string]string{"error": "enrollment_full"})
		return
	}
	_, err = tx.ExecContext(r.Context(), `INSERT INTO boards (id, public_key, name, enrolled_at)
		VALUES (?, ?, ?, ?) ON CONFLICT(public_key) DO NOTHING`, board, pub, value.Name, s.now().Unix())
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	writeJSON(w, http.StatusOK, protocol.EnrollmentResponse{BoardID: board, ServerPublicKey: s.key.PublicKeyBase64()})
}
