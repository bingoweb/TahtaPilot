package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func leaseTestDevice(t *testing.T, s *Server, board, name string, key byte) string {
	t.Helper()
	id, err := newPairToken()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := s.db.Exec("INSERT INTO devices (id, board_id, public_key, name, approved_at) VALUES (?, ?, ?, ?, ?)",
		id, board, []byte{key}, name, s.now().Unix()); err != nil {
		t.Fatal(err)
	}
	return id
}

func leaseTestEnvelopes(t *testing.T, s *Server, board string) []protocol.Envelope {
	t.Helper()
	rows, err := s.db.Query("SELECT envelope FROM queue WHERE board_id = ? ORDER BY seq", board)
	if err != nil {
		t.Fatal(err)
	}
	defer rows.Close()
	var out []protocol.Envelope
	for rows.Next() {
		var raw []byte
		if err := rows.Scan(&raw); err != nil {
			t.Fatal(err)
		}
		env, err := protocol.Decode(raw)
		if err != nil {
			t.Fatal(err)
		}
		out = append(out, *env)
	}
	if err := rows.Err(); err != nil {
		t.Fatal(err)
	}
	return out
}

func leaseTestController(t *testing.T, env protocol.Envelope) map[string]any {
	t.Helper()
	if env.Kind != protocol.KindIntent || env.Type != "system.controller" ||
		env.BaseRev == nil || *env.BaseRev != 0 || len(env.ID) != 22 {
		t.Fatalf("invalid controller envelope: %+v", env)
	}
	var args map[string]any
	if err := json.Unmarshal(env.Args, &args); err != nil {
		t.Fatal(err)
	}
	return args
}

func TestAcquireLeaseQueuesController(t *testing.T) {
	s, _, board, clock := authFixture(t)
	device := leaseTestDevice(t, s, board, "Ayşe'nin telefonu", 1)
	id, err := s.AcquireLease(context.Background(), board, device)
	if err != nil || len(id) != 22 {
		t.Fatalf("acquire = %q, %v", id, err)
	}
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM leases WHERE board_id = ? AND ended_at IS NULL",
		board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("active lease = %d, %v", count, err)
	}
	envelopes := leaseTestEnvelopes(t, s, board)
	if len(envelopes) != 1 {
		t.Fatalf("controller envelope count %d", len(envelopes))
	}
	args := leaseTestController(t, envelopes[0])
	since, ok := args["since"].(string)
	parsed, err := time.Parse(time.RFC3339, since)
	if args["name"] != "Ayşe'nin telefonu" || !ok || err != nil ||
		since != clock.UTC().Format(time.RFC3339) || !parsed.Equal(clock.UTC()) {
		t.Fatalf("controller args = %+v, err = %v", args, err)
	}
}

func TestAcquireLeaseReplacesPrevious(t *testing.T) {
	s, _, board, _ := authFixture(t)
	first := leaseTestDevice(t, s, board, "Telefon", 1)
	second := leaseTestDevice(t, s, board, "Tablet", 2)
	one, err := s.AcquireLease(context.Background(), board, first)
	if err != nil {
		t.Fatal(err)
	}
	two, err := s.AcquireLease(context.Background(), board, second)
	if err != nil || one == two {
		t.Fatalf("second lease = %q %v", two, err)
	}
	var reason sql.NullString
	if err := s.db.QueryRow("SELECT end_reason FROM leases WHERE id = ?", one).Scan(&reason); err != nil ||
		!reason.Valid || reason.String != "replaced" {
		t.Fatalf("first lease close reason = %v %v", reason, err)
	}
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM leases WHERE board_id = ? AND ended_at IS NULL", board).
		Scan(&count); err != nil || count != 1 {
		t.Fatalf("active leases = %d %v", count, err)
	}
	var active string
	if err := s.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", board).
		Scan(&active); err != nil || active != two {
		t.Fatalf("active lease = %q %v", active, err)
	}
	envelopes := leaseTestEnvelopes(t, s, board)
	if len(envelopes) != 2 || leaseTestController(t, envelopes[1])["name"] != "Tablet" {
		t.Fatal("replacement did not queue new owner")
	}
}

func TestAcquireLeaseRejectsUnknownDevice(t *testing.T) {
	s, _, board, _ := authFixture(t)
	revoked := leaseTestDevice(t, s, board, "Eski telefon", 1)
	if _, err := s.db.Exec("UPDATE devices SET revoked_at = ? WHERE id = ?", s.now().Unix(), revoked); err != nil {
		t.Fatal(err)
	}
	for _, id := range []string{"non-existent-device", revoked} {
		got, err := s.AcquireLease(context.Background(), board, id)
		if !errors.Is(err, ErrDeviceUnknown) || got != "" {
			t.Fatalf("unknown/revoked device = %q, %v", got, err)
		}
	}
	if len(leaseTestEnvelopes(t, s, board)) != 0 {
		t.Fatal("unknown device queued controller")
	}
}

func TestHeartbeatAndTimeout(t *testing.T) {
	s, _, board, clock := authFixture(t)
	device := leaseTestDevice(t, s, board, "Telefon", 1)
	id, err := s.AcquireLease(context.Background(), board, device)
	if err != nil {
		t.Fatal(err)
	}
	if !s.Heartbeat(context.Background(), id) || s.Heartbeat(context.Background(), "unknown") {
		t.Fatal("heartbeat did not update only an active lease")
	}
	*clock = clock.Add(119 * time.Second)
	s.sweepLeases(context.Background())
	var open int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM leases WHERE id = ? AND ended_at IS NULL", id).
		Scan(&open); err != nil || open != 1 {
		t.Fatalf("119s lease not open = %d %v", open, err)
	}
	*clock = clock.Add(2 * time.Second)
	s.sweepLeases(context.Background())
	var reason sql.NullString
	if err := s.db.QueryRow("SELECT end_reason FROM leases WHERE id = ?", id).Scan(&reason); err != nil ||
		!reason.Valid || reason.String != "timeout" {
		t.Fatalf("121s lease = %v %v", reason, err)
	}
	if s.Heartbeat(context.Background(), id) {
		t.Fatal("expired lease heartbeat accepted")
	}
	envs := leaseTestEnvelopes(t, s, board)
	if len(envs) != 2 || leaseTestController(t, envs[1])["name"] != nil {
		t.Fatalf("timeout did not queue null owner: %d", len(envs))
	}
}

func TestEndLeaseReasons(t *testing.T) {
	s, _, board, _ := authFixture(t)
	device := leaseTestDevice(t, s, board, "Telefon", 1)
	id, err := s.AcquireLease(context.Background(), board, device)
	if err != nil {
		t.Fatal(err)
	}
	if !s.EndLease(context.Background(), id, "phone") || s.EndLease(context.Background(), id, "phone") {
		t.Fatal("phone close should only succeed once")
	}
	if len(leaseTestEnvelopes(t, s, board)) != 1 {
		t.Fatal("phone close sent an extra controller event")
	}
	id, err = s.AcquireLease(context.Background(), board, device)
	if err != nil {
		t.Fatal(err)
	}
	if !s.EndLease(context.Background(), id, "board") || s.EndLease(context.Background(), id, "board") {
		t.Fatal("board close should only succeed once")
	}
	envs := leaseTestEnvelopes(t, s, board)
	if len(envs) != 3 || leaseTestController(t, envs[2])["name"] != nil {
		t.Fatalf("board close did not clear owner: %d", len(envs))
	}
	var reason string
	if err := s.db.QueryRow("SELECT end_reason FROM leases WHERE id = ?", id).Scan(&reason); err != nil ||
		reason != "board" {
		t.Fatalf("board reason %q %v", reason, err)
	}
}

func TestBoardLeaseEnd(t *testing.T) {
	s, id, board, clock := authFixture(t)
	device := leaseTestDevice(t, s, board, "Telefon", 1)
	leaseID, err := s.AcquireLease(context.Background(), board, device)
	if err != nil {
		t.Fatal(err)
	}
	const path = "/v1/board/lease/end"
	w := pollSigned(t, s, id, board, *clock, "POST", path, nil)
	if w.Code != http.StatusNoContent || w.Body.Len() != 0 {
		t.Fatalf("signed lease end = %d %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", path, *clock, nil, w)
	var reason string
	if err := s.db.QueryRow("SELECT end_reason FROM leases WHERE id = ?", leaseID).Scan(&reason); err != nil ||
		reason != "board" {
		t.Fatalf("board release = %q %v", reason, err)
	}
	*clock = clock.Add(time.Second)
	again := pollSigned(t, s, id, board, *clock, "POST", path, nil)
	if again.Code != 204 {
		t.Fatalf("no active lease must still succeed: %d", again.Code)
	}
	verifyPollSigned(t, s, id, board, "POST", path, *clock, nil, again)
	*clock = clock.Add(time.Second)
	bad := pollSigned(t, s, id, board, *clock, "POST", path, []byte("{}"))
	if bad.Code != http.StatusBadRequest {
		t.Fatalf("body allowed: %d", bad.Code)
	}
	unsigned := httptest.NewRecorder()
	s.Handler().ServeHTTP(unsigned, httptest.NewRequest("POST", path, nil))
	if unsigned.Code != http.StatusUnauthorized {
		t.Fatalf("unsigned release = %d", unsigned.Code)
	}
}
