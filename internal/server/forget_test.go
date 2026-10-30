package server

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestForgetDevicesRevokesEverything(t *testing.T) {
	s, id, board, clock := authFixture(t)
	first := leaseTestDevice(t, s, board, "First", 1)
	leaseID, err := s.AcquireLease(context.Background(), board, first)
	if err != nil {
		t.Fatal(err)
	}
	leaseTestDevice(t, s, board, "Second", 2)
	if _, err := s.db.Exec("INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at) VALUES (?, ?, ?, ?, ?, ?)",
		"pending-one", board, []byte{3}, "Waiting", "pending_approval", clock.Unix()); err != nil {
		t.Fatal(err)
	}
	if _, err := s.db.Exec("INSERT INTO invites (id, board_id, expires_at) VALUES (?, ?, ?)",
		"unused-one", board, clock.Add(60).Unix()); err != nil {
		t.Fatal(err)
	}
	const path = "/v1/board/devices/forget"
	w := pollSigned(t, s, id, board, *clock, "POST", path, nil)
	if w.Code != http.StatusNoContent || w.Body.Len() != 0 {
		t.Fatalf("forget response = %d %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", path, *clock, nil, w)
	var revoked, total int
	if err := s.db.QueryRow("SELECT COUNT(*), COUNT(revoked_at) FROM devices WHERE board_id = ?", board).Scan(&total, &revoked); err != nil || total != 2 || revoked != 2 {
		t.Fatalf("devices total=%d revoked=%d err=%v", total, revoked, err)
	}
	var reason string
	var endedAt int64
	if err := s.db.QueryRow("SELECT end_reason, ended_at FROM leases WHERE id = ?", leaseID).Scan(&reason, &endedAt); err != nil || reason != "board" || endedAt != clock.Unix() {
		t.Fatalf("lease end=%d reason=%q err=%v", endedAt, reason, err)
	}
	var status string
	if err := s.db.QueryRow("SELECT status FROM pairings WHERE id = ?", "pending-one").Scan(&status); err != nil || status != "rejected" {
		t.Fatalf("pairing=%q err=%v", status, err)
	}
	var invites int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM invites WHERE id = ?", "unused-one").Scan(&invites); err != nil || invites != 0 {
		t.Fatalf("unused invite count=%d err=%v", invites, err)
	}
	queued := leaseTestEnvelopes(t, s, board)
	if len(queued) != 2 || queued[1].Type != "system.controller" || leaseTestController(t, queued[1])["name"] != nil {
		t.Fatalf("controller clearing envelope = %+v", queued)
	}
}

func TestForgetDevicesClosesController(t *testing.T) {
	s, id, board, clock := authFixture(t)
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	f := controllerTestFixture{server: s, board: board, clock: clock, http: ts}
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/devices/forget", nil)
	if w.Code != http.StatusNoContent {
		t.Fatalf("forget status=%d %s", w.Code, w.Body.String())
	}
	controllerTestClose(t, c, 4401)
	second := controllerTestDial(t, f)
	controllerTestAuth(t, second, key, false)
	controllerTestClose(t, second, 4401)
}

func TestForgetDevicesRejectsBody(t *testing.T) {
	s, id, board, clock := authFixture(t)
	device := leaseTestDevice(t, s, board, "Phone", 1)
	const path = "/v1/board/devices/forget"
	w := pollSigned(t, s, id, board, *clock, "POST", path, []byte("x"))
	if w.Code != http.StatusBadRequest {
		t.Fatalf("body accepted: %d %s", w.Code, w.Body.String())
	}
	var revoked int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE id = ? AND revoked_at IS NOT NULL", device).Scan(&revoked); err != nil || revoked != 0 {
		t.Fatalf("body changed devices: %d %v", revoked, err)
	}
	unsigned := httptest.NewRecorder()
	s.Handler().ServeHTTP(unsigned, httptest.NewRequest("POST", path, nil))
	if unsigned.Code != http.StatusUnauthorized {
		t.Fatalf("unsigned forget = %d", unsigned.Code)
	}
}
