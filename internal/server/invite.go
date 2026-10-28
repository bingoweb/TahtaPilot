package server

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"strings"
	"time"
)

// InviteTTL is how long a QR invite stays valid (ADR 0005).
const InviteTTL = 60 * time.Second

// InviteResponse is the signed body of POST /v1/board/invite.
type InviteResponse struct {
	Invite    string `json:"invite"`
	URL       string `json:"url"`
	ExpiresAt int64  `json:"expiresAt"`
}

// inviteID is the stored form of an invite token: the database never holds
// the token itself, so a leaked database cannot be replayed into a pairing.
func inviteID(token string) string {
	sum := sha256.Sum256([]byte(token))
	return hex.EncodeToString(sum[:])
}

// handleInvite issues a new single-use invite and retires the board's unused ones.
func (s *Server) handleInvite(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	if body, err := io.ReadAll(r.Body); err != nil || len(body) != 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	raw := make([]byte, 16)
	if _, err := rand.Read(raw); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	token := base64.RawURLEncoding.EncodeToString(raw)
	expires := s.now().Add(InviteTTL).Unix()

	tx, err := s.db.BeginTx(r.Context(), nil)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer func() { _ = tx.Rollback() }()
	if _, err := tx.ExecContext(r.Context(), "DELETE FROM invites WHERE board_id = ? AND used_at IS NULL", board); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if _, err := tx.ExecContext(r.Context(), "INSERT INTO invites (id, board_id, expires_at) VALUES (?, ?, ?)",
		inviteID(token), board, expires); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := tx.Commit(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	body, err := json.Marshal(InviteResponse{
		Invite:    token,
		URL:       strings.TrimRight(s.cfg.PublicURL, "/") + "/e/" + token,
		ExpiresAt: expires,
	})
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	s.writeSigned(w, r, http.StatusOK, body)
}
