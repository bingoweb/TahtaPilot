package server

import (
	"bytes"
	"crypto/ecdh"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func pairTestKey(t *testing.T) string {
	t.Helper()
	key, err := ecdh.P256().GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	return base64.RawURLEncoding.EncodeToString(key.PublicKey().Bytes())
}

func pairTestInvite(t *testing.T, s *Server, id *identity.Identity, board string, at time.Time) string {
	t.Helper()
	w := pollSigned(t, s, id, board, at, "POST", "/v1/board/invite", nil)
	if w.Code != http.StatusOK {
		t.Fatalf("invite status %d: %s", w.Code, w.Body.String())
	}
	var reply InviteResponse
	if err := json.Unmarshal(w.Body.Bytes(), &reply); err != nil {
		t.Fatal(err)
	}
	return reply.Invite
}

func pairTestRedeem(t *testing.T, s *Server, values map[string]any, ip string) *httptest.ResponseRecorder {
	t.Helper()
	body, err := json.Marshal(values)
	if err != nil {
		t.Fatal(err)
	}
	r := httptest.NewRequest("POST", "/v1/pair/redeem", bytes.NewReader(body))
	r.Header.Set("Content-Type", "application/json")
	r.Header.Set("CF-Connecting-IP", ip)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	return w
}

func pairTestStatus(t *testing.T, s *Server, pairingID string) *httptest.ResponseRecorder {
	t.Helper()
	r := httptest.NewRequest("GET", "/v1/pair/status/"+pairingID, nil)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	return w
}

func TestPairRedeemQueuesApprovalAndConsumesInvite(t *testing.T) {
	s, id, board, clock := authFixture(t)
	invite := pairTestInvite(t, s, id, board, *clock)
	deviceName := "Ayşe'nin telefonu"
	reply := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": deviceName,
	}, "203.0.113.10")
	if reply.Code != 200 {
		t.Fatalf("redeem status %d: %s", reply.Code, reply.Body.String())
	}
	var result struct {
		PairingID string `json:"pairingId"`
		Status    string `json:"status"`
	}
	if err := json.Unmarshal(reply.Body.Bytes(), &result); err != nil ||
		len(result.PairingID) != 22 || result.Status != "pending_approval" {
		t.Fatalf("redeem result %+v: %v", result, err)
	}
	var payload []byte
	if err := s.db.QueryRow("SELECT envelope FROM queue WHERE board_id = ?", board).Scan(&payload); err != nil {
		t.Fatal(err)
	}
	env, err := protocol.Decode(payload)
	if err != nil || env.Kind != protocol.KindIntent || env.Type != "system.approval" ||
		env.BaseRev == nil || *env.BaseRev != 0 || len(env.ID) != 22 {
		t.Fatalf("invalid approval envelope: %+v %v", env, err)
	}
	var args map[string]string
	if err := json.Unmarshal(env.Args, &args); err != nil || len(args) != 2 ||
		args["deviceName"] != deviceName || args["pairingId"] != result.PairingID {
		t.Fatalf("approval args invalid: %v %v", args, err)
	}
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("queued envelopes = %d: %v", count, err)
	}
	again := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": deviceName,
	}, "203.0.113.10")
	if again.Code != 410 || !strings.Contains(again.Body.String(), "invite_gone") {
		t.Fatalf("reused invite = %d: %s", again.Code, again.Body.String())
	}
}

func TestPairRedeemRejectsBadInput(t *testing.T) {
	s, id, board, clock := authFixture(t)
	invite := pairTestInvite(t, s, id, board, *clock)
	key := pairTestKey(t)
	for i, tc := range []struct {
		name   string
		values map[string]any
	}{
		{"short invite", map[string]any{"invite": "short", "devicePublicKey": key, "deviceName": "Ayşe"}},
		{"invalid P-256 point", map[string]any{"invite": invite, "devicePublicKey": base64.RawURLEncoding.EncodeToString(make([]byte, 65)), "deviceName": "Ayşe"}},
		{"empty name", map[string]any{"invite": invite, "devicePublicKey": key, "deviceName": ""}},
		{"blank name", map[string]any{"invite": invite, "devicePublicKey": key, "deviceName": "   "}},
		{"invisible name", map[string]any{"invite": invite, "devicePublicKey": key, "deviceName": " ​"}},
		{"41 UTF-16 units", map[string]any{"invite": invite, "devicePublicKey": key, "deviceName": strings.Repeat("ş", 41)}},
		{"unexpected field", map[string]any{"invite": invite, "devicePublicKey": key, "deviceName": "Ayşe", "extra": true}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			w := pairTestRedeem(t, s, tc.values, "203.0.113."+string(rune('1'+i)))
			if w.Code != 400 || !strings.Contains(w.Body.String(), "bad_request") {
				t.Fatalf("invalid input = %d: %s", w.Code, w.Body.String())
			}
		})
	}
	*clock = clock.Add(61 * time.Second)
	expired := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": key, "deviceName": "Ayşe",
	}, "203.0.113.20")
	if expired.Code != 410 || !strings.Contains(expired.Body.String(), "invite_gone") {
		t.Fatalf("expired invite = %d %s", expired.Code, expired.Body.String())
	}
	unknown := pairTestRedeem(t, s, map[string]any{
		"invite": "Qm9hcmRQYWlyaW5nMDAwMg", "devicePublicKey": key, "deviceName": "Ayşe",
	}, "203.0.113.21")
	if unknown.Code != 410 || !strings.Contains(unknown.Body.String(), "invite_gone") {
		t.Fatalf("unknown invite = %d %s", unknown.Code, unknown.Body.String())
	}
	for i := range 6 {
		w := pairTestRedeem(t, s, map[string]any{"invite": "short", "devicePublicKey": key, "deviceName": "Ayşe"}, "203.0.113.99")
		want := 400
		if i == 5 {
			want = 429
		}
		if w.Code != want {
			t.Fatalf("attempt %d = %d; want %d", i+1, w.Code, want)
		}
	}
}

func TestPairingDecideRegistersDevice(t *testing.T) {
	s, id, board, clock := authFixture(t)
	key := pairTestKey(t)
	invite := pairTestInvite(t, s, id, board, *clock)
	red := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": key, "deviceName": "Ayşe'nin telefonu",
	}, "203.0.113.30")
	var created struct {
		PairingID string `json:"pairingId"`
		Status    string `json:"status"`
	}
	if red.Code != 200 || json.Unmarshal(red.Body.Bytes(), &created) != nil ||
		created.Status != "pending_approval" {
		t.Fatalf("initial redeem = %d %s", red.Code, red.Body.String())
	}
	before := pairTestStatus(t, s, created.PairingID)
	if before.Code != 200 || strings.TrimSpace(before.Body.String()) != `{"status":"pending_approval"}` {
		t.Fatalf("initial status = %d %s", before.Code, before.Body.String())
	}
	body, _ := json.Marshal(map[string]any{"pairingId": created.PairingID, "accept": true})
	decision := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/pairing/decide", body)
	if decision.Code != 200 || decision.Body.String() != `{"status":"approved"}` {
		t.Fatalf("approval = %d: %s", decision.Code, decision.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", "/v1/board/pairing/decide", *clock, body, decision)
	var count int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE board_id = ? AND revoked_at IS NULL", board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("active devices = %d %v", count, err)
	}
	after := pairTestStatus(t, s, created.PairingID)
	if after.Code != 200 || strings.TrimSpace(after.Body.String()) != `{"status":"approved"}` {
		t.Fatalf("approved status = %d %s", after.Code, after.Body.String())
	}
	*clock = clock.Add(time.Second)
	duplicate := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/pairing/decide", body)
	if duplicate.Code != 409 || !strings.Contains(duplicate.Body.String(), "already_decided") {
		t.Fatalf("duplicate decision = %d %s", duplicate.Code, duplicate.Body.String())
	}
	*clock = clock.Add(time.Second)
	newInvite := pairTestInvite(t, s, id, board, *clock)
	second := pairTestRedeem(t, s, map[string]any{
		"invite": newInvite, "devicePublicKey": key, "deviceName": "Ayşe'nin telefonu",
	}, "203.0.113.30")
	var known struct {
		PairingID string `json:"pairingId"`
		Status    string `json:"status"`
	}
	if second.Code != 200 || json.Unmarshal(second.Body.Bytes(), &known) != nil || known.Status != "approved" {
		t.Fatalf("known device = %d %s", second.Code, second.Body.String())
	}
	if err := s.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", board).Scan(&count); err != nil || count != 1 {
		t.Fatalf("known device enqueued approval: %d %v", count, err)
	}
}

func TestPairingDecideRejectAndExpiry(t *testing.T) {
	t.Run("rejected", func(t *testing.T) {
		s, id, board, clock := authFixture(t)
		invite := pairTestInvite(t, s, id, board, *clock)
		redeemed := pairTestRedeem(t, s, map[string]any{
			"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": "Ayşe",
		}, "203.0.113.40")
		var created struct {
			PairingID string `json:"pairingId"`
		}
		if redeemed.Code != 200 || json.Unmarshal(redeemed.Body.Bytes(), &created) != nil {
			t.Fatalf("redeem = %d %s", redeemed.Code, redeemed.Body.String())
		}
		body, _ := json.Marshal(map[string]any{"pairingId": created.PairingID, "accept": false})
		w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/pairing/decide", body)
		if w.Code != 200 || w.Body.String() != `{"status":"rejected"}` {
			t.Fatalf("rejection = %d %s", w.Code, w.Body.String())
		}
		var count int
		if err := s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE board_id = ?", board).Scan(&count); err != nil || count != 0 {
			t.Fatalf("unexpected devices = %d %v", count, err)
		}
	})
	t.Run("expired and missing", func(t *testing.T) {
		s, id, board, clock := authFixture(t)
		invite := pairTestInvite(t, s, id, board, *clock)
		redeemed := pairTestRedeem(t, s, map[string]any{
			"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": "Ayşe",
		}, "203.0.113.41")
		var created struct {
			PairingID string `json:"pairingId"`
		}
		if redeemed.Code != 200 || json.Unmarshal(redeemed.Body.Bytes(), &created) != nil {
			t.Fatalf("redeem = %d %s", redeemed.Code, redeemed.Body.String())
		}
		*clock = clock.Add(301 * time.Second)
		body, _ := json.Marshal(map[string]any{"pairingId": created.PairingID, "accept": true})
		w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/pairing/decide", body)
		if w.Code != 409 || !strings.Contains(w.Body.String(), "expired") {
			t.Fatalf("expired decision = %d %s", w.Code, w.Body.String())
		}
		st := pairTestStatus(t, s, created.PairingID)
		if st.Code != 200 || strings.TrimSpace(st.Body.String()) != `{"status":"expired"}` {
			t.Fatalf("expired status = %d %s", st.Code, st.Body.String())
		}
		missing := pairTestStatus(t, s, "not-a-valid-id")
		if missing.Code != 404 || !strings.Contains(missing.Body.String(), "not_found") {
			t.Fatalf("invalid status id = %d %s", missing.Code, missing.Body.String())
		}
		*clock = clock.Add(time.Second)
		unknownBody, _ := json.Marshal(map[string]any{"pairingId": "Qm9hcmRQYWlyaW5nMDAwMg", "accept": true})
		unknown := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/pairing/decide", unknownBody)
		if unknown.Code != 404 || !strings.Contains(unknown.Body.String(), "not_found") {
			t.Fatalf("missing decision id = %d %s", unknown.Code, unknown.Body.String())
		}
		var count int
		if err := s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE board_id = ?", board).Scan(&count); err != nil || count != 0 {
			t.Fatalf("unexpected devices = %d %v", count, err)
		}
	})
}
