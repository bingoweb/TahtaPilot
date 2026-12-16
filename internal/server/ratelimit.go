package server

import (
	"net/http"
	"net/netip"
	"sync"
	"time"
)

// clientLimiter allows each client (Cloudflare's single CF-Connecting-IP, else
// one shared "unknown" key) a fixed number of requests per minute.
type clientLimiter struct {
	mu       sync.Mutex
	attempts map[string]enrollWindow
	limit    int
}

func (l *clientLimiter) allow(r *http.Request, now time.Time) bool {
	client := "unknown"
	if ip, err := netip.ParseAddr(r.Header.Get("CF-Connecting-IP")); err == nil && len(r.Header.Values("CF-Connecting-IP")) == 1 {
		client = ip.Unmap().String()
	}
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.attempts == nil {
		l.attempts = make(map[string]enrollWindow)
	}
	for key, window := range l.attempts {
		if !now.Before(window.start.Add(time.Minute)) {
			delete(l.attempts, key)
		}
	}
	window, exists := l.attempts[client]
	if !exists {
		if len(l.attempts) >= 4096 {
			return false
		}
		window.start = now
	}
	limit := l.limit
	if limit <= 0 {
		limit = 30
	}
	if window.count >= limit {
		return false
	}
	window.count++
	l.attempts[client] = window
	return true
}
