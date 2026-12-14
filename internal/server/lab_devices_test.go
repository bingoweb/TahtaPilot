package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

func TestLabDevicesList(t *testing.T) {
	s, _, board, clock := labFixture(t)
	old := leaseTestDevice(t, s, board, "Old phone", 1)
	gone := leaseTestDevice(t, s, board, "Disconnected phone", 2)
	current := leaseTestDevice(t, s, board, "Current phone", 3)
	// Distinct pairing times and a known disconnect time, without changing the
	// fixture clock while a controller goroutine is running.
	for _, entry := range []struct {
		id string
		at int64
	}{
		{old, clock.Unix() - 30},
		{gone, clock.Unix() - 20},
		{current, clock.Unix() - 10},
	} {
		if _, err := s.db.Exec("UPDATE devices SET approved_at = ? WHERE id = ?", entry.at, entry.id); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := s.db.Exec("UPDATE devices SET revoked_at = ? WHERE id = ?", clock.Unix()-5, old); err != nil {
		t.Fatal(err)
	}
	if _, err := s.AcquireLease(context.Background(), board, current); err != nil {
		t.Fatal(err)
	}
	s.controllers.mu.Lock()
	s.controllers.active[board] = &controllerConn{board: board, deviceID: current}
	s.controllers.gone[gone] = clock.Add(-time.Minute)
	s.controllers.mu.Unlock()
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/devices", testLabToken, nil)
	var result struct {
		Devices []struct {
			ID, Name   string
			ApprovedAt int64
			RevokedAt  *int64
			HoldsLease bool
			LastSeenAt *int64
		}
	}
	if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &result) != nil || len(result.Devices) != 3 {
		t.Fatalf("list = %d %s", w.Code, w.Body.String())
	}
	a, b, c := result.Devices[0], result.Devices[1], result.Devices[2]
	if a.ID != current || a.Name != "Current phone" || a.ApprovedAt != clock.Unix()-10 ||
		a.RevokedAt != nil || !a.HoldsLease || a.LastSeenAt == nil || *a.LastSeenAt != clock.Unix() {
		t.Fatalf("current = %+v", a)
	}
	if b.ID != gone || b.Name != "Disconnected phone" || b.RevokedAt != nil || b.HoldsLease ||
		b.LastSeenAt == nil || *b.LastSeenAt != clock.Add(-time.Minute).Unix() {
		t.Fatalf("disconnected = %+v", b)
	}
	if c.ID != old || c.Name != "Old phone" || c.RevokedAt == nil || *c.RevokedAt != clock.Unix()-5 ||
		c.HoldsLease || c.LastSeenAt != nil {
		t.Fatalf("revoked = %+v", c)
	}
	var raw struct {
		Devices []map[string]json.RawMessage
	}
	if err := json.Unmarshal(w.Body.Bytes(), &raw); err != nil {
		t.Fatal(err)
	}
	for i, row := range raw.Devices {
		for field := range row {
			switch field {
			case "id", "name", "approvedAt", "revokedAt", "holdsLease", "lastSeenAt":
			default:
				t.Fatalf("unexpected field %q", field)
			}
		}
		if i == 2 && row["lastSeenAt"] != nil {
			t.Fatal("unknown lastSeenAt must be omitted")
		}
	}
}

func TestLabDevicesRevokeOnlySelected(t *testing.T) {
	s, _, board, clock := labFixture(t)
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	f := controllerTestFixture{server: s, board: board, clock: clock, http: ts}
	key := controllerTestKey(t)
	device := controllerTestDevice(t, f, key, "Active phone")
	other := leaseTestDevice(t, s, board, "Other phone", 2)
	if _, err := s.db.Exec("INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at) VALUES (?, ?, ?, ?, ?, ?)",
		"pending-one", board, []byte{3}, "Waiting", "pending_approval", clock.Unix()); err != nil {
		t.Fatal(err)
	}
	if _, err := s.db.Exec("INSERT INTO invites (id, board_id, expires_at) VALUES (?, ?, ?)",
		"unused-one", board, clock.Add(time.Minute).Unix()); err != nil {
		t.Fatal(err)
	}
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	path := "/v1/lab/boards/" + board + "/devices/"
	w := labCall(t, s, "DELETE", path+other, testLabToken, nil)
	if w.Code != http.StatusNoContent || w.Body.Len() != 0 {
		t.Fatalf("revoke other = %d %s", w.Code, w.Body.String())
	}
	var open int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM leases WHERE device_id = ? AND ended_at IS NULL", device).Scan(&open); err != nil || open != 1 {
		t.Fatalf("active lease changed: %d %v", open, err)
	}
	s.controllers.mu.Lock()
	active := s.controllers.active[board]
	s.controllers.mu.Unlock()
	if active == nil || active.deviceID != device {
		t.Fatal("another phone's controller was removed")
	}
	for _, env := range leaseTestEnvelopes(t, s, board) {
		if env.Type == "system.controller" && leaseTestController(t, env)["name"] == nil {
			t.Fatal("another phone's badge was cleared")
		}
	}
	w = labCall(t, s, "DELETE", path+device, testLabToken, nil)
	if w.Code != http.StatusNoContent || w.Body.Len() != 0 {
		t.Fatalf("revoke active = %d %s", w.Code, w.Body.String())
	}
	controllerTestClose(t, c, 4401)
	var ended, revoked int64
	var reason string
	if err := s.db.QueryRow("SELECT ended_at, end_reason FROM leases WHERE device_id = ?", device).Scan(&ended, &reason); err != nil || ended != clock.Unix() || reason != "board" {
		t.Fatalf("lease = %d %q %v", ended, reason, err)
	}
	if err := s.db.QueryRow("SELECT revoked_at FROM devices WHERE id = ?", device).Scan(&revoked); err != nil || revoked != clock.Unix() {
		t.Fatalf("revocation = %d %v", revoked, err)
	}
	envelopes := leaseTestEnvelopes(t, s, board)
	if len(envelopes) == 0 || leaseTestController(t, envelopes[len(envelopes)-1])["name"] != nil {
		t.Fatal("controller badge was not cleared")
	}
	var status string
	if err := s.db.QueryRow("SELECT status FROM pairings WHERE id = ?", "pending-one").Scan(&status); err != nil || status != "pending_approval" {
		t.Fatalf("pairing = %q %v", status, err)
	}
	var used sql.NullInt64
	if err := s.db.QueryRow("SELECT used_at FROM invites WHERE id = ?", "unused-one").Scan(&used); err != nil || used.Valid {
		t.Fatalf("invite = %v %v", used, err)
	}
	second := controllerTestDial(t, f)
	controllerTestAuth(t, second, key, false)
	controllerTestClose(t, second, 4401)
	for _, target := range []string{device, other, strings.Repeat("Z", 22)} {
		w = labCall(t, s, "DELETE", path+target, testLabToken, nil)
		if w.Code != http.StatusNotFound || strings.TrimSpace(w.Body.String()) != `{"error":"not_found"}` {
			t.Fatalf("unknown/revoked = %d %s", w.Code, w.Body.String())
		}
	}
}

func TestLabDevicesRequireToken(t *testing.T) {
	s, _, board, _ := labFixture(t)
	device := leaseTestDevice(t, s, board, "Phone", 1)
	path := "/v1/lab/boards/" + board + "/devices"
	for _, token := range []string{"", "wrong"} {
		if w := labCall(t, s, "GET", path, token, nil); w.Code != http.StatusUnauthorized {
			t.Fatalf("list without authorization = %d", w.Code)
		}
		if w := labCall(t, s, "DELETE", path+"/"+device, token, nil); w.Code != http.StatusUnauthorized {
			t.Fatalf("revoke without authorization = %d", w.Code)
		}
	}
	var revoked sql.NullInt64
	if err := s.db.QueryRow("SELECT revoked_at FROM devices WHERE id = ?", device).Scan(&revoked); err != nil || revoked.Valid {
		t.Fatalf("unauthorized revocation = %v %v", revoked, err)
	}
}
