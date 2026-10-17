package server

import (
	"net/http/httptest"
	"testing"
	"time"
)

func TestBoardReplayRejectedAfterRestart(t *testing.T) {
	t.Parallel()
	for _, elapsed := range []time.Duration{time.Second, 500 * time.Millisecond} {
		t.Run(elapsed.String(), func(t *testing.T) {
			t.Parallel()
			s, id, board, now := authFixture(t)
			original := *now
			first := httptest.NewRecorder()
			s.Handler().ServeHTTP(first, signed(id, board, original))
			if first.Code != 501 {
				t.Fatalf("original signed request failed: %d", first.Code)
			}
			if err := s.Close(); err != nil {
				t.Fatal(err)
			}
			*now = now.Add(elapsed)
			next, err := New(s.cfg, s.log, s.now)
			if err != nil {
				t.Fatal(err)
			}
			t.Cleanup(func() { _ = next.Close() })
			if next.key.PublicKeyBase64() != s.key.PublicKeyBase64() {
				t.Fatal("restart replaced the server identity")
			}
			replay := httptest.NewRecorder()
			next.Handler().ServeHTTP(replay, signed(id, board, original))
			if replay.Code != 401 {
				t.Fatalf("restart accepted a previously used signature: %d; want 401", replay.Code)
			}
			var lastSeen int64
			if err := next.db.QueryRow("SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&lastSeen); err != nil {
				t.Fatal(err)
			}
			if lastSeen != original.Unix() || len(next.auth.seen) != 0 {
				t.Fatal("pre-start request changed last-seen or consumed cache capacity")
			}
			// An exact startup timestamp is valid. A fractional startup requires
			// rounding up to the next timestamp representable in the signature.
			freshTime := now.Truncate(time.Second)
			if freshTime.Before(*now) {
				freshTime = freshTime.Add(time.Second)
			}
			*now = freshTime
			fresh := httptest.NewRecorder()
			next.Handler().ServeHTTP(fresh, signed(id, board, *now))
			if fresh.Code != 501 {
				t.Fatalf("new timestamp was not accepted after restart: %d", fresh.Code)
			}
			duplicate := httptest.NewRecorder()
			next.Handler().ServeHTTP(duplicate, signed(id, board, *now))
			if duplicate.Code != 401 {
				t.Fatal("re-signed request bypassed normal replay protection")
			}
		})
	}
}
