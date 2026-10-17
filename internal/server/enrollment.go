package server

import (
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"mime"
	"net/http"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func (s *Server) handleEnroll(w http.ResponseWriter, r *http.Request) {
	if s.cfg.ActivationCode == "" {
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
