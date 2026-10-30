package server

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"os"
	"regexp"
)

const MaxUpdateHookBody = 1 << 20

var (
	updateHookSignaturePattern = regexp.MustCompile(`^sha256=[0-9a-f]{64}$`)
	updateHookTagPattern       = regexp.MustCompile(`^v\d+\.\d{3}$`)
)

// handleUpdateHook authenticates a release event but trusts it only to wake polls.
// Package URLs, versions to install and commands never come from the webhook.
func (s *Server) handleUpdateHook(w http.ResponseWriter, r *http.Request) {
	if s.cfg.UpdateHookSecret == "" {
		http.NotFound(w, r)
		return
	}
	if !s.hookLimiter.allow(r, s.now()) {
		w.Header().Set("Retry-After", "60")
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	raw, err := io.ReadAll(http.MaxBytesReader(w, r.Body, MaxUpdateHookBody))
	if err != nil {
		var tooBig *http.MaxBytesError
		if errors.As(err, &tooBig) {
			writeJSON(w, http.StatusRequestEntityTooLarge, map[string]string{"error": "too_large"})
		} else {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		}
		return
	}
	headers := r.Header.Values("X-Hub-Signature-256")
	if len(headers) != 1 || !updateHookSignaturePattern.MatchString(headers[0]) {
		writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "bad_signature"})
		return
	}
	signature, err := hex.DecodeString(headers[0][len("sha256="):])
	if err != nil {
		writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "bad_signature"})
		return
	}
	mac := hmac.New(sha256.New, []byte(s.cfg.UpdateHookSecret))
	_, _ = mac.Write(raw)
	if !hmac.Equal(signature, mac.Sum(nil)) {
		writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "bad_signature"})
		return
	}

	event := r.Header.Get("X-GitHub-Event")
	var action, tag string
	if event == "release" {
		var release struct {
			Action  string `json:"action"`
			Release struct {
				TagName string `json:"tag_name"`
			} `json:"release"`
		}
		if json.Unmarshal(raw, &release) == nil {
			action, tag = release.Action, release.Release.TagName
			if (action == "published" || action == "released" || action == "edited") && updateHookTagPattern.MatchString(tag) {
				s.advanceUpdateSignal()
				s.hub.notifyAll()
				if err := os.WriteFile("/run/tahtapilot-server/update-now", nil, 0600); err != nil {
					s.log.Warn("server update wake signal failed", "err", err)
				}
			}
		}
	}
	s.log.Info("update hook", "event", event, "action", action, "tag", tag)
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(http.StatusNoContent)
}

// advanceUpdateSignal is monotone even for concurrent GitHub notifications.
func (s *Server) advanceUpdateSignal() {
	for {
		previous := s.updateSignal.Load()
		next := max(previous+1, s.now().UnixMilli())
		if s.updateSignal.CompareAndSwap(previous, next) {
			return
		}
	}
}
