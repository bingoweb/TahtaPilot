package server

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/coder/websocket"
	"github.com/coder/websocket/wsjson"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type controllerTestFixture struct {
	server *Server
	board  string
	clock  *time.Time
	http   *httptest.Server
}

func newControllerTestFixture(t *testing.T) controllerTestFixture {
	t.Helper()
	s, _, board, clock := authFixture(t)
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	return controllerTestFixture{server: s, board: board, clock: clock, http: ts}
}

func controllerTestKey(t *testing.T) *ecdsa.PrivateKey {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	return key
}

func controllerTestDevice(t *testing.T, f controllerTestFixture, key *ecdsa.PrivateKey, name string) string {
	t.Helper()
	id, err := newPairToken()
	if err != nil {
		t.Fatal(err)
	}
	raw := elliptic.Marshal(elliptic.P256(), key.PublicKey.X, key.PublicKey.Y)
	if _, err := f.server.db.Exec("INSERT INTO devices (id, board_id, public_key, name, approved_at) VALUES (?, ?, ?, ?, ?)",
		id, f.board, raw, name, f.clock.Unix()); err != nil {
		t.Fatal(err)
	}
	return id
}

func controllerTestDial(t *testing.T, f controllerTestFixture) *websocket.Conn {
	t.Helper()
	url := "ws" + strings.TrimPrefix(f.http.URL, "http") + "/v1/controller/ws"
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	conn, _, err := websocket.Dial(ctx, url, nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = conn.CloseNow() })
	return conn
}

func controllerTestRead(t *testing.T, c *websocket.Conn) map[string]json.RawMessage {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 4*time.Second)
	defer cancel()
	var msg map[string]json.RawMessage
	if err := wsjson.Read(ctx, c, &msg); err != nil {
		t.Fatal(err)
	}
	return msg
}

func controllerTestSend(t *testing.T, c *websocket.Conn, v any) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	if err := wsjson.Write(ctx, c, v); err != nil {
		t.Fatal(err)
	}
}

func controllerTestType(t *testing.T, msg map[string]json.RawMessage, want string) {
	t.Helper()
	if got := string(msg["t"]); got != strconv.Quote(want) {
		t.Fatalf("message type = %s, want %q: %v", got, want, msg)
	}
}

func controllerTestAuth(t *testing.T, c *websocket.Conn, key *ecdsa.PrivateKey, corrupt bool) {
	t.Helper()
	challenge := controllerTestRead(t, c)
	controllerTestType(t, challenge, "challenge")
	var nonce string
	if err := json.Unmarshal(challenge["nonce"], &nonce); err != nil {
		t.Fatal(err)
	}
	if len(nonce) != 43 {
		t.Fatalf("nonce length = %d", len(nonce))
	}
	sum := sha256.Sum256([]byte("tahtapilot-controller-v1\n" + nonce))
	r, s, err := ecdsa.Sign(rand.Reader, key, sum[:])
	if err != nil {
		t.Fatal(err)
	}
	sig := make([]byte, 64)
	r.FillBytes(sig[:32])
	s.FillBytes(sig[32:])
	if corrupt {
		sig[0] ^= 0xff
	}
	pub := elliptic.Marshal(elliptic.P256(), key.PublicKey.X, key.PublicKey.Y)
	controllerTestSend(t, c, map[string]any{
		"t": "auth", "devicePublicKey": base64.RawURLEncoding.EncodeToString(pub),
		"signature": base64.RawURLEncoding.EncodeToString(sig),
	})
}

func controllerTestReady(t *testing.T, c *websocket.Conn) map[string]json.RawMessage {
	t.Helper()
	ready := controllerTestRead(t, c)
	controllerTestType(t, ready, "ready")
	controllerTestType(t, controllerTestRead(t, c), "board")
	return ready
}

func controllerTestClose(t *testing.T, c *websocket.Conn, code websocket.StatusCode) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 13*time.Second)
	defer cancel()
	var msg map[string]json.RawMessage
	err := wsjson.Read(ctx, c, &msg)
	if got := websocket.CloseStatus(err); got != code {
		t.Fatalf("close status = %d, want %d, err %v, msg %v", got, code, err, msg)
	}
}

func controllerTestIntent(id, typ string) protocol.Envelope {
	baseRev := int64(0)
	return protocol.Envelope{
		V: protocol.Version, Kind: protocol.KindIntent, ID: id,
		BaseRev: &baseRev, Type: typ, Args: json.RawMessage("{}"),
	}
}

func controllerTestOut(t *testing.T, c *websocket.Conn) protocol.Envelope {
	t.Helper()
	msg := controllerTestRead(t, c)
	controllerTestType(t, msg, "out")
	var env protocol.Envelope
	if err := json.Unmarshal(msg["env"], &env); err != nil {
		t.Fatal(err)
	}
	return env
}

func TestControllerConnectsToLastScannedBoard(t *testing.T) {
	s, boardKey, boardA, clock := authFixture(t)
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	f := controllerTestFixture{server: s, board: boardA, clock: clock, http: ts}
	phoneKey := controllerTestKey(t)
	controllerTestDevice(t, f, phoneKey, "Teacher phone")

	boardBKey, err := identity.Generate(*clock)
	if err != nil {
		t.Fatal(err)
	}
	enrolledB := enroll(t, s, protocol.EnrollmentRequest{
		ActivationCode: s.cfg.ActivationCode,
		PublicKey:      boardBKey.PublicKeyBase64(),
		Name:           "Board B",
	}, "203.0.113.71")
	var boardB protocol.EnrollmentResponse
	if enrolledB.Code != http.StatusOK || json.Unmarshal(enrolledB.Body.Bytes(), &boardB) != nil || boardB.BoardID == boardA {
		t.Fatalf("second board enrollment = %d: %s", enrolledB.Code, enrolledB.Body.String())
	}
	phonePublicKey := elliptic.Marshal(elliptic.P256(), phoneKey.PublicKey.X, phoneKey.PublicKey.Y)
	deviceB, err := newPairToken()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := s.db.Exec("INSERT INTO devices (id, board_id, public_key, name, approved_at) VALUES (?, ?, ?, ?, ?)",
		deviceB, boardB.BoardID, phonePublicKey, "Teacher phone", clock.Unix()+1); err != nil {
		t.Fatal(err)
	}

	*clock = clock.Add(2 * time.Second)
	inviteA := pairTestInvite(t, s, boardKey, boardA, *clock)
	redeemed := pairTestRedeem(t, s, map[string]any{
		"invite":          inviteA,
		"devicePublicKey": base64.RawURLEncoding.EncodeToString(phonePublicKey),
		"deviceName":      "Teacher phone",
	}, "203.0.113.72")
	var result struct {
		Status string `json:"status"`
	}
	if redeemed.Code != http.StatusOK || json.Unmarshal(redeemed.Body.Bytes(), &result) != nil || result.Status != PairingApproved {
		t.Fatalf("repeat A scan = %d: %s", redeemed.Code, redeemed.Body.String())
	}

	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, phoneKey, false)
	ready := controllerTestReady(t, c)
	if got := string(ready["boardName"]); got != strconv.Quote("Board") {
		t.Fatalf("connected board = %s, want Board A after rescan: %v", got, ready)
	}
}

func TestControllerAuthAndLease(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	device := controllerTestDevice(t, f, key, "Teacher phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	ready := controllerTestReady(t, c)
	if string(ready["boardName"]) != strconv.Quote("Board") || string(ready["deviceName"]) != strconv.Quote("Teacher phone") {
		t.Fatalf("ready = %v", ready)
	}
	var id string
	if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND device_id = ? AND ended_at IS NULL",
		f.board, device).Scan(&id); err != nil || id == "" {
		t.Fatalf("active lease = %q, %v", id, err)
	}
	queued := leaseTestEnvelopes(t, f.server, f.board)
	if len(queued) != 2 || queued[0].Type != "system.controller" || queued[1].Kind != protocol.KindSync {
		t.Fatalf("queued = %+v", queued)
	}
}

func TestControllerDatabaseErrorIsNotForgotten(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	if err := f.server.db.Close(); err != nil {
		t.Fatal(err)
	}
	controllerTestAuth(t, c, key, false)
	controllerTestClose(t, c, websocket.StatusInternalError)
}

func TestControllerReadyWhenNoticeQueueFull(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	device := controllerTestDevice(t, f, key, "Phone")
	for i := 1; i <= MaxQueuedPerBoard; i++ {
		if _, err := f.server.Enqueue(context.Background(), f.board, intentForPoll(t, i)); err != nil {
			t.Fatalf("enqueue %d: %v", i, err)
		}
	}
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	var id string
	if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND device_id = ? AND ended_at IS NULL",
		f.board, device).Scan(&id); err != nil || id == "" {
		t.Fatalf("active lease = %q, %v", id, err)
	}
}

func TestControllerRejectsBadAuth(t *testing.T) {
	f := newControllerTestFixture(t)
	t.Run("bad signature", func(t *testing.T) {
		key := controllerTestKey(t)
		controllerTestDevice(t, f, key, "Phone")
		c := controllerTestDial(t, f)
		controllerTestAuth(t, c, key, true)
		controllerTestClose(t, c, websocket.StatusCode(4401))
	})
	t.Run("unknown device", func(t *testing.T) {
		key := controllerTestKey(t)
		c := controllerTestDial(t, f)
		controllerTestAuth(t, c, key, false)
		controllerTestClose(t, c, websocket.StatusCode(4401))
	})
	t.Run("revoked device", func(t *testing.T) {
		key := controllerTestKey(t)
		id := controllerTestDevice(t, f, key, "Revoked")
		if _, err := f.server.db.Exec("UPDATE devices SET revoked_at = ? WHERE id = ?", f.clock.Unix(), id); err != nil {
			t.Fatal(err)
		}
		c := controllerTestDial(t, f)
		controllerTestAuth(t, c, key, false)
		controllerTestClose(t, c, websocket.StatusCode(4401))
	})
	t.Run("auth timeout", func(t *testing.T) {
		c := controllerTestDial(t, f)
		controllerTestType(t, controllerTestRead(t, c), "challenge")
		controllerTestClose(t, c, websocket.StatusCode(4401))
	})
}

func TestControllerIntentRouting(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", f.clock.Unix(), f.board); err != nil {
		t.Fatal(err)
	}
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	env := controllerTestIntent("IntentRouting0001", "desktop.show")
	controllerTestSend(t, c, map[string]any{"t": "intent", "env": env})
	deadline := time.Now().Add(2 * time.Second)
	var queued protocol.Envelope
	for {
		items := leaseTestEnvelopes(t, f.server, f.board)
		if len(items) == 3 {
			queued = items[2]
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("intent not queued: %+v", items)
		}
		time.Sleep(10 * time.Millisecond)
	}
	if queued.Lease == "" || queued.ID != env.ID || queued.Type != env.Type {
		t.Fatalf("queued intent = %+v", queued)
	}
	rev, ok := int64(1), true
	ack, _ := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: env.ID, OK: &ok, Rev: &rev})
	f.server.events.Publish(f.board, []json.RawMessage{ack})
	if out := controllerTestOut(t, c); out.ID != env.ID || out.OK == nil || !*out.OK {
		t.Fatalf("routed ack = %+v", out)
	}
	state, _ := json.Marshal(map[string]any{"v": 1, "kind": "state", "rev": 1, "snapshot": map[string]any{"scene": map[string]string{"kind": "idle"}}})
	f.server.events.Publish(f.board, []json.RawMessage{state})
	if out := controllerTestOut(t, c); out.Kind != protocol.KindState || out.Rev == nil || *out.Rev != 1 {
		t.Fatalf("routed state = %+v", out)
	}
}

func TestControllerIntentWhileBoardOffline(t *testing.T) {
	for _, typ := range []string{"desktop.show", "lease.end"} {
		t.Run(typ, func(t *testing.T) {
			f := newControllerTestFixture(t)
			key := controllerTestKey(t)
			controllerTestDevice(t, f, key, "Phone")
			if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?",
				f.clock.Add(-90*time.Second).Unix(), f.board); err != nil {
				t.Fatal(err)
			}
			c := controllerTestDial(t, f)
			controllerTestAuth(t, c, key, false)
			controllerTestReady(t, c)
			var before int
			if err := f.server.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", f.board).Scan(&before); err != nil {
				t.Fatal(err)
			}
			id := "OfflineIntent0001"
			controllerTestSend(t, c, map[string]any{"t": "intent", "env": controllerTestIntent(id, typ)})
			out := controllerTestOut(t, c)
			if out.Kind != protocol.KindAck || out.ID != id || out.OK == nil || *out.OK || out.Code != protocol.CodeShellOffline {
				t.Fatalf("offline ack = %+v", out)
			}
			added := leaseTestEnvelopes(t, f.server, f.board)[before:]
			for _, env := range added {
				if env.ID == id {
					t.Fatalf("offline phone intent queued: %+v", env)
				}
			}
			// D138: the phone's envelope is never queued, but a lease the phone
			// ended while the board was away must still clear the board's badge
			// and screen overlay when it comes back.
			if typ == "lease.end" {
				if len(added) != 1 || added[0].Type != "system.controller" || string(added[0].Args) != `{"name":null}` {
					t.Fatalf("offline lease.end queued %+v, want one system.controller {name:null}", added)
				}
			} else if len(added) != 0 {
				t.Fatalf("offline intent queued: %+v", added)
			}
			var active int
			if err := f.server.db.QueryRow("SELECT COUNT(*) FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board).Scan(&active); err != nil {
				t.Fatal(err)
			}
			wantActive := 1
			if typ == "lease.end" {
				wantActive = 0
			}
			if active != wantActive {
				t.Fatalf("active leases after %s = %d, want %d", typ, active, wantActive)
			}
		})
	}
}

func TestControllerUploadRequiresLease(t *testing.T) {
	f, c := uploadConnected(t)
	var active string
	if err := f.server.db.QueryRow(
		"SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board,
	).Scan(&active); err != nil {
		t.Fatal(err)
	}
	if !f.server.EndLease(context.Background(), active, "phone") {
		t.Fatal("lease did not end")
	}
	data := []byte("%PDF-1.7\nno lease")
	response := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	controllerTestType(t, response, "upload-error")
	if string(response["code"]) != `"lease_invalid"` {
		t.Fatalf("closed lease accepted upload: %v", response)
	}
}

func TestControllerForbidsSystemIntents(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	before := len(leaseTestEnvelopes(t, f.server, f.board))
	for i, typ := range []string{"system.controller", "system.approval", "approval.decide"} {
		id := "ForbiddenIntent0" + string(rune('0'+i)) + "01"
		controllerTestSend(t, c, map[string]any{"t": "intent", "env": controllerTestIntent(id, typ)})
		out := controllerTestOut(t, c)
		if out.Kind != protocol.KindAck || out.OK == nil || *out.OK || out.Code != protocol.CodeForbidden || out.ID != id {
			t.Fatalf("forbidden ack = %+v", out)
		}
		if got := len(leaseTestEnvelopes(t, f.server, f.board)); got != before {
			t.Fatalf("forbidden intent queued: %d != %d", got, before)
		}
	}
}

func TestControllerReacquiresAfterTimeout(t *testing.T) {
	for _, mode := range []string{"ping", "intent"} {
		t.Run(mode, func(t *testing.T) {
			f := newControllerTestFixture(t)
			key := controllerTestKey(t)
			device := controllerTestDevice(t, f, key, "Phone")
			if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", f.clock.Unix(), f.board); err != nil {
				t.Fatal(err)
			}
			c := controllerTestDial(t, f)
			controllerTestAuth(t, c, key, false)
			controllerTestReady(t, c)
			var first string
			if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board).Scan(&first); err != nil {
				t.Fatal(err)
			}
			*f.clock = f.clock.Add(121 * time.Second)
			f.server.sweepLeases(context.Background())
			var reason string
			if err := f.server.db.QueryRow("SELECT end_reason FROM leases WHERE id = ?", first).Scan(&reason); err != nil || reason != "timeout" {
				t.Fatalf("expired lease reason = %q, %v", reason, err)
			}
			before := len(leaseTestEnvelopes(t, f.server, f.board))
			switch mode {
			case "ping":
				controllerTestSend(t, c, map[string]any{"t": "ping"})
				controllerTestType(t, controllerTestRead(t, c), "pong")
			case "intent":
				if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", f.clock.Unix(), f.board); err != nil {
					t.Fatal(err)
				}
				controllerTestSend(t, c, map[string]any{"t": "intent", "env": controllerTestIntent("ReacquiredIntent01", "desktop.show")})
			}
			var current string
			deadline := time.Now().Add(2 * time.Second)
			for {
				err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND device_id = ? AND ended_at IS NULL",
					f.board, device).Scan(&current)
				if err == nil && current != first && current != "" {
					break
				}
				if time.Now().After(deadline) {
					t.Fatalf("reacquired lease = %q, previous = %q, err = %v", current, first, err)
				}
				time.Sleep(10 * time.Millisecond)
			}
			want := before + 1
			if mode == "intent" {
				want++
			}
			var queued []protocol.Envelope
			for {
				queued = leaseTestEnvelopes(t, f.server, f.board)
				if len(queued) >= want {
					break
				}
				if time.Now().After(deadline) {
					t.Fatalf("queued envelopes = %d, want %d", len(queued), want)
				}
				time.Sleep(10 * time.Millisecond)
			}
			if len(queued) < before+1 || queued[before].Type != "system.controller" {
				t.Fatalf("new owner not queued: before=%d, queued=%+v", before, queued)
			}
			if args := leaseTestController(t, queued[before]); args["name"] != "Phone" {
				t.Fatalf("new owner = %+v", args)
			}
			if mode == "intent" {
				if len(queued) != before+2 || queued[before+1].Type != "desktop.show" || queued[before+1].Lease != current {
					t.Fatalf("reacquired intent not routed: %+v", queued)
				}
			}
		})
	}
}

func TestControllerEndedByBoardCloses4410(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	var lease string
	if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board).Scan(&lease); err != nil {
		t.Fatal(err)
	}
	if !f.server.EndLease(context.Background(), lease, "board") {
		t.Fatal("board did not end lease")
	}
	controllerTestSend(t, c, map[string]any{"t": "ping"})
	controllerTestType(t, controllerTestRead(t, c), "ended")
	controllerTestClose(t, c, websocket.StatusCode(4410))
}

func TestControllerTimeoutButReplacedCloses4409(t *testing.T) {
	f := newControllerTestFixture(t)
	original, replacement := controllerTestKey(t), controllerTestKey(t)
	controllerTestDevice(t, f, original, "First")
	second := controllerTestDevice(t, f, replacement, "Second")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, original, false)
	controllerTestReady(t, c)
	*f.clock = f.clock.Add(121 * time.Second)
	f.server.sweepLeases(context.Background())
	newLease, err := f.server.AcquireLease(context.Background(), f.board, second)
	if err != nil {
		t.Fatal(err)
	}
	controllerTestSend(t, c, map[string]any{"t": "ping"})
	controllerTestType(t, controllerTestRead(t, c), "replaced")
	controllerTestClose(t, c, websocket.StatusCode(4409))
	var active string
	if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board).Scan(&active); err != nil || active != newLease {
		t.Fatalf("another device's lease replaced: %q, want %q, err %v", active, newLease, err)
	}
}

func TestControllerEndedByPhoneCloses1000(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	var lease string
	if err := f.server.db.QueryRow("SELECT id FROM leases WHERE board_id = ? AND ended_at IS NULL", f.board).Scan(&lease); err != nil {
		t.Fatal(err)
	}
	if !f.server.EndLease(context.Background(), lease, "phone") {
		t.Fatal("phone did not end lease")
	}
	controllerTestSend(t, c, map[string]any{"t": "ping"})
	controllerTestClose(t, c, websocket.StatusNormalClosure)
}

func TestControllerReplacedAndPing(t *testing.T) {
	f := newControllerTestFixture(t)
	one, two := controllerTestKey(t), controllerTestKey(t)
	first := controllerTestDevice(t, f, one, "First")
	second := controllerTestDevice(t, f, two, "Second")
	c1 := controllerTestDial(t, f)
	controllerTestAuth(t, c1, one, false)
	controllerTestReady(t, c1)
	c2 := controllerTestDial(t, f)
	controllerTestAuth(t, c2, two, false)
	controllerTestReady(t, c2)
	controllerTestType(t, controllerTestRead(t, c1), "replaced")
	controllerTestClose(t, c1, websocket.StatusCode(4409))
	deadline := time.Now().Add(2 * time.Second)
	for {
		f.server.controllers.mu.Lock()
		_, detached := f.server.controllers.gone[first]
		f.server.controllers.mu.Unlock()
		if detached {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("replaced controller did not detach")
		}
		time.Sleep(5 * time.Millisecond)
	}
	*f.clock = f.clock.Add(30 * time.Second)
	controllerTestSend(t, c2, map[string]any{"t": "ping"})
	controllerTestType(t, controllerTestRead(t, c2), "pong")
	var last int64
	if err := f.server.db.QueryRow("SELECT last_heartbeat_at FROM leases WHERE device_id = ? AND ended_at IS NULL", second).
		Scan(&last); err != nil || last != f.clock.Unix() {
		t.Fatalf("heartbeat = %d, %v", last, err)
	}
	var reason string
	if err := f.server.db.QueryRow("SELECT end_reason FROM leases WHERE device_id = ?", first).Scan(&reason); err != nil || reason != "replaced" {
		t.Fatalf("old lease reason = %q, %v", reason, err)
	}
}

func TestControllerBoardOnline(t *testing.T) {
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", f.clock.Add(-30*time.Second).Unix(), f.board); err != nil {
		t.Fatal(err)
	}
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestType(t, controllerTestRead(t, c), "ready")
	status := controllerTestRead(t, c)
	controllerTestType(t, status, "board")
	if string(status["online"]) != "true" {
		t.Fatalf("online status = %v", status)
	}
	if _, err := f.server.db.Exec("UPDATE boards SET last_seen_at = ? WHERE id = ?", f.clock.Add(-90*time.Second).Unix(), f.board); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 12*time.Second)
	defer cancel()
	var offline map[string]json.RawMessage
	if err := wsjson.Read(ctx, c, &offline); err != nil {
		t.Fatal(err)
	}
	controllerTestType(t, offline, "board")
	if string(offline["online"]) != "false" {
		t.Fatalf("offline status = %v", offline)
	}
}

func TestSPAFallback(t *testing.T) {
	f := newControllerTestFixture(t)
	dir := t.TempDir()
	f.server.cfg.WebDir = dir
	if err := os.WriteFile(filepath.Join(dir, "index.html"), []byte("TP_SPA_INDEX"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "main.js"), []byte("TP_ASSET"), 0600); err != nil {
		t.Fatal(err)
	}
	web := httptest.NewServer(f.server.Handler())
	defer web.Close()
	for _, tc := range []struct {
		path string
		code int
		body string
	}{
		{"/", 200, "TP_SPA_INDEX"}, {"/e/abc", 200, "TP_SPA_INDEX"},
		{"/main.js", 200, "TP_ASSET"}, {"/v1/nope", 404, ""},
	} {
		t.Run(tc.path, func(t *testing.T) {
			resp, err := http.Get(web.URL + tc.path)
			if err != nil {
				t.Fatal(err)
			}
			defer resp.Body.Close()
			data, err := io.ReadAll(resp.Body)
			if err != nil {
				t.Fatal(err)
			}
			if resp.StatusCode != tc.code || (tc.body != "" && string(data) != tc.body) {
				t.Fatalf("%s = %d %q", tc.path, resp.StatusCode, data)
			}
		})
	}
}
