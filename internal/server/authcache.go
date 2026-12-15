package server

import (
	"container/heap"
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

type replayExpiry struct {
	key replayKey
	at  time.Time
}

type replayExpirations []replayExpiry

func (h replayExpirations) Len() int           { return len(h) }
func (h replayExpirations) Less(i, j int) bool { return h[i].at.Before(h[j].at) }
func (h replayExpirations) Swap(i, j int)      { h[i], h[j] = h[j], h[i] }
func (h *replayExpirations) Push(value any)    { *h = append(*h, value.(replayExpiry)) }
func (h *replayExpirations) Pop() any {
	last := len(*h) - 1
	value := (*h)[last]
	(*h)[last] = replayExpiry{}
	*h = (*h)[:last]
	return value
}

type boardAuthState struct {
	started  time.Time // immutable, including subsecond precision
	mu       sync.Mutex
	seen     map[replayKey]time.Time
	expires  replayExpirations
	attempts map[[32]byte]enrollWindow
}

func (s *Server) rememberRequest(key replayKey, now time.Time) (accepted, full bool) {
	// A restarted server has no prior in-memory replay cache. Reject timestamps
	// from before this instance, even within the same Unix second.
	if time.Unix(key.unix, 0).Before(s.auth.started) {
		return false, false
	}
	s.auth.mu.Lock()
	defer s.auth.mu.Unlock()
	// A min-heap also handles requests completing out of clock-sample order.
	// The six-minute expiry itself remains live (inclusive boundary).
	for len(s.auth.expires) > 0 && now.After(s.auth.expires[0].at) {
		expired := heap.Pop(&s.auth.expires).(replayExpiry)
		delete(s.auth.seen, expired.key)
	}
	if _, exists := s.auth.seen[key]; exists {
		return false, false
	}
	// Never evict an unexpired signature to make room: fail closed instead.
	if len(s.auth.seen) >= s.replayCapacity() {
		return false, true
	}
	expiry := now.Add(6 * time.Minute)
	s.auth.seen[key] = expiry
	heap.Push(&s.auth.expires, replayExpiry{key: key, at: expiry})
	return true, false
}

// replayCapacity leaves room for every enrolled board's polls and reports
// plus a full frame bucket (FrameBurst + six minutes of refill) per board,
// up to replayCeiling so the fail-closed bound still bounds memory.
func (s *Server) replayCapacity() int {
	return min(replayCeiling, max(16384, s.cfg.MaxBoards*(FrameBurst+int(6*time.Minute/FrameRefill)+64)))
}

// replayCeiling is about 300 MB of replay entries (≈ 3000 boards at full rate).
const replayCeiling = 1 << 20

func (s *Server) allowEnrollment(r *http.Request, now time.Time) bool {
	return s.allowPerIP(r, now, "enroll")
}

func (s *Server) allowPerIP(r *http.Request, now time.Time, scope string) bool {
	// All missing/malformed headers share a bucket; neither RemoteAddr nor XFF is trusted.
	ip, err := netip.ParseAddr(r.Header.Get("CF-Connecting-IP"))
	client := "unknown"
	if err == nil && len(r.Header.Values("CF-Connecting-IP")) == 1 {
		client = ip.Unmap().String()
	}
	key := sha256.Sum256([]byte(scope + "\x00" + client))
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
