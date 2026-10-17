package server

import (
	"crypto/sha256"
	"net/http"
	"net/netip"
	"sync"
	"time"
)

type replayKey struct {
	board     string
	unix      int64
	signature [64]byte
}

type enrollWindow struct {
	start time.Time
	count int
}

type boardAuthState struct {
	mu       sync.Mutex
	seen     map[replayKey]time.Time
	attempts map[[32]byte]enrollWindow
}

func (s *Server) rememberRequest(key replayKey, now time.Time) (accepted, full bool) {
	s.auth.mu.Lock()
	defer s.auth.mu.Unlock()
	for k, expiry := range s.auth.seen {
		if now.After(expiry) {
			delete(s.auth.seen, k)
		}
	}
	if _, exists := s.auth.seen[key]; exists {
		return false, false
	}
	// Never evict an unexpired signature to make room: fail closed instead.
	if len(s.auth.seen) >= 16384 {
		return false, true
	}
	s.auth.seen[key] = now.Add(6 * time.Minute)
	return true, false
}

func (s *Server) allowEnrollment(r *http.Request, now time.Time) bool {
	// All missing/malformed headers share a bucket; neither RemoteAddr nor XFF is trusted.
	ip, err := netip.ParseAddr(r.Header.Get("CF-Connecting-IP"))
	client := "unknown"
	if err == nil && len(r.Header.Values("CF-Connecting-IP")) == 1 {
		client = ip.Unmap().String()
	}
	key := sha256.Sum256([]byte(client))
	s.auth.mu.Lock()
	defer s.auth.mu.Unlock()
	for k, window := range s.auth.attempts {
		if !now.Before(window.start.Add(time.Minute)) {
			delete(s.auth.attempts, k)
		}
	}
	window, exists := s.auth.attempts[key]
	if !exists {
		if len(s.auth.attempts) >= 4096 {
			return false
		}
		window.start = now
	}
	if window.count >= 5 {
		return false
	}
	window.count++
	s.auth.attempts[key] = window
	return true
}
