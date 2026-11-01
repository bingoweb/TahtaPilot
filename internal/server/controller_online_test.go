package server

import (
	"context"
	"testing"
	"time"
)

func TestControllerBoardOnlinePollHoldBoundaries(t *testing.T) {
	f := newControllerTestFixture(t)
	for _, tc := range []struct {
		name       string
		pollHold   time.Duration
		ageSeconds int64
		wantOnline bool
	}{
		{name: "25s_hold_65s_seen_online", pollHold: 25 * time.Second, ageSeconds: 65, wantOnline: true},
		{name: "25s_hold_66s_seen_offline", pollHold: 25 * time.Second, ageSeconds: 66, wantOnline: false},
		{name: "90s_hold_130s_seen_online", pollHold: 90 * time.Second, ageSeconds: 130, wantOnline: true},
		{name: "90s_hold_131s_seen_offline", pollHold: 90 * time.Second, ageSeconds: 131, wantOnline: false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f.server.cfg.PollHold = tc.pollHold
			seenAt := f.clock.Add(-time.Duration(tc.ageSeconds) * time.Second).Unix()
			if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", seenAt, f.board); err != nil {
				t.Fatal(err)
			}
			got, err := f.server.controllerBoardOnline(context.Background(), f.board)
			if err != nil {
				t.Fatal(err)
			}
			if got != tc.wantOnline {
				t.Fatalf("PollHold=%v age=%ds: online=%v, want %v", tc.pollHold, tc.ageSeconds, got, tc.wantOnline)
			}
		})
	}
}
