package server

import (
	"bytes"
	"context"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"regexp"
	"strconv"
	"sync/atomic"
	"testing"
	"time"

	"github.com/coder/websocket"
	"github.com/taylansoylu/tahtapilot/internal/identity"
)

func model2State(t *testing.T, s *Server, board string) int {
	t.Helper()
	var model int
	if err := s.db.QueryRow("SELECT state_model FROM boards WHERE id = ?", board).Scan(&model); err != nil {
		t.Fatal(err)
	}
	return model
}

func TestPollRecordsStateModel(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = time.Millisecond
	if got := model2State(t, s, board); got != 1 {
		t.Fatalf("new board model = %d", got)
	}
	poll := func(uri string) int {
		return pollSigned(t, s, id, board, *clock, "GET", uri, nil).Code
	}
	if code := poll("/v1/board/poll?cursor=0&model=2"); code != http.StatusOK {
		t.Fatalf("model=2 poll = %d", code)
	}
	if got := model2State(t, s, board); got != 2 {
		t.Fatalf("after model=2 poll model = %d", got)
	}
	for _, uri := range []string{
		"/v1/board/poll?cursor=0&model=1",
		"/v1/board/poll?cursor=0&model=3",
		"/v1/board/poll?cursor=0&model=2&model=2",
		"/v1/board/poll?cursor=0&model=",
	} {
		if code := poll(uri); code != http.StatusBadRequest {
			t.Fatalf("%s = %d", uri, code)
		}
	}
	if got := model2State(t, s, board); got != 2 {
		t.Fatalf("a refused poll changed the model to %d", got)
	}
	// A board that falls back to the Go service polls without the flag.
	if code := poll("/v1/board/poll?cursor=0"); code != http.StatusOK {
		t.Fatalf("plain poll = %d", code)
	}
	if got := model2State(t, s, board); got != 1 {
		t.Fatalf("after plain poll model = %d", got)
	}
}

type model2Pairing struct {
	s         *Server
	id        *identity.Identity
	board     string
	clock     *time.Time
	pairingID string
	code      string
}

var confirmIP atomic.Int32

var fourDigits = regexp.MustCompile(`^[0-9]{4}$`)

func newModel2Pairing(t *testing.T) model2Pairing {
	t.Helper()
	s, id, board, clock := authFixture(t)
	if _, err := s.db.Exec("UPDATE boards SET state_model = 2 WHERE id = ?", board); err != nil {
		t.Fatal(err)
	}
	invite := pairTestInvite(t, s, id, board, *clock)
	reply := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": "Ayşe'nin telefonu",
	}, "203.0.113.20")
	if reply.Code != http.StatusOK {
		t.Fatalf("redeem = %d %s", reply.Code, reply.Body.String())
	}
	var result map[string]string
	if err := json.Unmarshal(reply.Body.Bytes(), &result); err != nil || len(result) != 3 ||
		result["status"] != PairingPending || result["confirm"] != "code" {
		t.Fatalf("redeem reply = %v %v", result, err)
	}
	queued := leaseTestEnvelopes(t, s, board)
	if len(queued) != 1 || queued[0].Type != "system.approval" {
		t.Fatalf("queued = %+v", queued)
	}
	var args map[string]string
	if err := json.Unmarshal(queued[0].Args, &args); err != nil || len(args) != 3 ||
		args["pairingId"] != result["pairingId"] || args["deviceName"] != "Ayşe'nin telefonu" ||
		!fourDigits.MatchString(args["code"]) {
		t.Fatalf("approval args = %v %v", args, err)
	}
	return model2Pairing{s: s, id: id, board: board, clock: clock, pairingID: result["pairingId"], code: args["code"]}
}

func (p model2Pairing) wrongCode() string {
	n, _ := strconv.Atoi(p.code)
	return fmt.Sprintf("%04d", (n+1)%10000)
}

func (p model2Pairing) confirm(t *testing.T, values map[string]any) *httptest.ResponseRecorder {
	t.Helper()
	body, err := json.Marshal(values)
	if err != nil {
		t.Fatal(err)
	}
	r := httptest.NewRequest("POST", "/v1/pair/confirm", bytes.NewReader(body))
	// A fresh address per call: these tests are not about the rate limit.
	r.Header.Set("CF-Connecting-IP", fmt.Sprintf("198.51.100.%d", confirmIP.Add(1)%250+1))
	w := httptest.NewRecorder()
	p.s.Handler().ServeHTTP(w, r)
	return w
}

func (p model2Pairing) try(t *testing.T, code string) *httptest.ResponseRecorder {
	t.Helper()
	return p.confirm(t, map[string]any{"pairingId": p.pairingID, "code": code})
}

// closeQueued reports whether the board was told to close this pairing's
// notification with that outcome.
func (p model2Pairing) closeQueued(t *testing.T, outcome string) bool {
	t.Helper()
	want := `{"outcome":"` + outcome + `","pairingId":"` + p.pairingID + `"}`
	for _, env := range leaseTestEnvelopes(t, p.s, p.board) {
		if env.Type == "system.approval" && string(env.Args) == want {
			return true
		}
	}
	return false
}

func TestPairCodeApprovesAfterOneWrongTry(t *testing.T) {
	p := newModel2Pairing(t)
	wrong := p.try(t, p.wrongCode())
	if wrong.Code != http.StatusForbidden || wrong.Body.String() != `{"error":"wrong_code","left":2}`+"\n" {
		t.Fatalf("wrong code = %d %q", wrong.Code, wrong.Body.String())
	}
	if p.closeQueued(t, PairingRejected) || p.closeQueued(t, PairingApproved) {
		t.Fatal("a wrong code must not close the notification")
	}
	ok := p.try(t, p.code)
	if ok.Code != http.StatusOK || ok.Body.String() != `{"status":"approved"}`+"\n" {
		t.Fatalf("right code = %d %q", ok.Code, ok.Body.String())
	}
	var devices int
	if err := p.s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE board_id = ? AND name = ? AND revoked_at IS NULL",
		p.board, "Ayşe'nin telefonu").Scan(&devices); err != nil || devices != 1 {
		t.Fatalf("devices = %d %v", devices, err)
	}
	if status := pairTestStatus(t, p.s, p.pairingID); status.Body.String() != `{"status":"approved"}`+"\n" {
		t.Fatalf("status = %s", status.Body.String())
	}
	if !p.closeQueued(t, PairingApproved) {
		t.Fatal("approval did not close the board notification")
	}
	again := p.try(t, p.code)
	if again.Code != http.StatusConflict || again.Body.String() != `{"error":"already_decided","status":"approved"}`+"\n" {
		t.Fatalf("second confirm = %d %q", again.Code, again.Body.String())
	}
}

func TestPairCodeRejectsAfterThreeWrongTries(t *testing.T) {
	p := newModel2Pairing(t)
	for left := 2; left >= 0; left-- {
		w := p.try(t, p.wrongCode())
		want := fmt.Sprintf(`{"error":"wrong_code","left":%d}`, left) + "\n"
		if w.Code != http.StatusForbidden || w.Body.String() != want {
			t.Fatalf("try with %d left = %d %q", left, w.Code, w.Body.String())
		}
	}
	if status := pairTestStatus(t, p.s, p.pairingID); status.Body.String() != `{"status":"rejected"}`+"\n" {
		t.Fatalf("status = %s", status.Body.String())
	}
	if !p.closeQueued(t, PairingRejected) {
		t.Fatal("rejection did not close the board notification")
	}
	late := p.try(t, p.code)
	if late.Code != http.StatusConflict || late.Body.String() != `{"error":"already_decided","status":"rejected"}`+"\n" {
		t.Fatalf("right code after rejection = %d %q", late.Code, late.Body.String())
	}
	var devices int
	if err := p.s.db.QueryRow("SELECT COUNT(*) FROM devices WHERE board_id = ?", p.board).Scan(&devices); err != nil || devices != 0 {
		t.Fatalf("devices = %d %v", devices, err)
	}
}

func TestPairCodeExpires(t *testing.T) {
	p := newModel2Pairing(t)
	*p.clock = p.clock.Add(PairingTTL + time.Second)
	w := p.try(t, p.code)
	if w.Code != http.StatusConflict || w.Body.String() != `{"error":"expired"}`+"\n" {
		t.Fatalf("expired confirm = %d %q", w.Code, w.Body.String())
	}
}

func TestPairConfirmRefusesBadInput(t *testing.T) {
	p := newModel2Pairing(t)
	for _, values := range []map[string]any{
		{"pairingId": p.pairingID, "code": "12a4"},
		{"pairingId": p.pairingID, "code": "12345"},
		{"pairingId": p.pairingID, "code": 1234},
		{"pairingId": p.pairingID},
		{"pairingId": "short", "code": p.code},
		{"pairingId": p.pairingID, "code": p.code, "extra": true},
	} {
		if w := p.confirm(t, values); w.Code != http.StatusBadRequest {
			t.Fatalf("%v = %d %s", values, w.Code, w.Body.String())
		}
	}
	unknown := p.confirm(t, map[string]any{"pairingId": "UGFpcmluZ1Vua25vd24wMQ", "code": p.code})
	if unknown.Code != http.StatusNotFound {
		t.Fatalf("unknown pairing = %d", unknown.Code)
	}
	if status := pairTestStatus(t, p.s, p.pairingID); status.Body.String() != `{"status":"pending_approval"}`+"\n" {
		t.Fatalf("bad input changed the pairing: %s", status.Body.String())
	}
}

func TestPairModelOneBoardHasNoCode(t *testing.T) {
	s, id, board, clock := authFixture(t)
	invite := pairTestInvite(t, s, id, board, *clock)
	reply := pairTestRedeem(t, s, map[string]any{
		"invite": invite, "devicePublicKey": pairTestKey(t), "deviceName": "Ali",
	}, "203.0.113.21")
	var result map[string]string
	if err := json.Unmarshal(reply.Body.Bytes(), &result); err != nil || len(result) != 2 || result["confirm"] != "" {
		t.Fatalf("model-1 redeem reply = %v %v", result, err)
	}
	p := model2Pairing{s: s, board: board, clock: clock, pairingID: result["pairingId"]}
	if w := p.try(t, "0000"); w.Code != http.StatusConflict || w.Body.String() != `{"error":"no_code"}`+"\n" {
		t.Fatalf("model-1 confirm = %d %q", w.Code, w.Body.String())
	}
}

// frameTestPost moves the clock a second first: the same signed request twice
// is a replay.
func frameTestPost(t *testing.T, s *Server, id *identity.Identity, board string, clock *time.Time, uri string, body []byte) *httptest.ResponseRecorder {
	t.Helper()
	*clock = clock.Add(time.Second)
	return pollSigned(t, s, id, board, *clock, "POST", uri, body)
}

func TestBoardFrameReachesOnlyTheLeaseHolder(t *testing.T) {
	s, id, board, clock := authFixture(t)
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	f := controllerTestFixture{server: s, board: board, clock: clock, http: ts}
	jpeg := append([]byte{0xFF, 0xD8, 0xFF, 0xE0}, bytes.Repeat([]byte{7}, 1000)...)

	uri := "/v1/board/frame?seq=41"
	none := frameTestPost(t, s, id, board, clock, uri, jpeg)
	if none.Code != http.StatusConflict || none.Body.String() != `{"error":"no_viewer"}` {
		t.Fatalf("frame without phone = %d %q", none.Code, none.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", uri, *clock, jpeg, none)

	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)

	sent := frameTestPost(t, s, id, board, clock, uri, jpeg)
	if sent.Code != http.StatusNoContent {
		t.Fatalf("frame = %d %s", sent.Code, sent.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", uri, *clock, jpeg, sent)
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	typ, data, err := c.Read(ctx)
	if err != nil || typ != websocket.MessageBinary || len(data) != 8+len(jpeg) ||
		binary.BigEndian.Uint64(data[:8]) != 41 || !bytes.Equal(data[8:], jpeg) {
		t.Fatalf("phone got type %v, %d bytes, err %v", typ, len(data), err)
	}

	if _, err := s.db.Exec("UPDATE leases SET ended_at = ?, end_reason = 'board' WHERE board_id = ?", clock.Unix(), board); err != nil {
		t.Fatal(err)
	}
	ended := frameTestPost(t, s, id, board, clock, uri, jpeg)
	if ended.Code != http.StatusConflict {
		t.Fatalf("frame after the lease ended = %d", ended.Code)
	}
}

func TestBoardFrameRefusesBadInput(t *testing.T) {
	s, id, board, clock := authFixture(t)
	jpeg := []byte{0xFF, 0xD8, 0xFF, 0xDB, 1, 2, 3}
	for _, tc := range []struct {
		uri  string
		body []byte
		code int
	}{
		{"/v1/board/frame", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=0", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=01", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=-1", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=9007199254740992", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=1&seq=2", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=1&x=1", jpeg, http.StatusBadRequest},
		{"/v1/board/frame?seq=1", []byte("\x89PNG\r\n"), http.StatusUnsupportedMediaType},
		{"/v1/board/frame?seq=1", append(bytes.Clone(jpeg), make([]byte, FrameMaxBytes)...), http.StatusRequestEntityTooLarge},
	} {
		if w := frameTestPost(t, s, id, board, clock, tc.uri, tc.body); w.Code != tc.code {
			t.Fatalf("%s (%d bytes) = %d, want %d: %s", tc.uri, len(tc.body), w.Code, tc.code, w.Body.String())
		}
	}
	unsigned := httptest.NewRequest("POST", "/v1/board/frame?seq=1", bytes.NewReader(jpeg))
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, unsigned)
	if w.Code != http.StatusUnauthorized {
		t.Fatalf("unsigned frame = %d", w.Code)
	}
}

func TestPairConfirmRateLimitPerAddress(t *testing.T) {
	p := newModel2Pairing(t)
	send := func(target model2Pairing) int {
		body, _ := json.Marshal(map[string]string{"pairingId": target.pairingID, "code": "12a4"})
		r := httptest.NewRequest("POST", "/v1/pair/confirm", bytes.NewReader(body))
		r.Header.Set("CF-Connecting-IP", "192.0.2.77")
		w := httptest.NewRecorder()
		target.s.Handler().ServeHTTP(w, r)
		return w.Code
	}
	for i := range 5 {
		if code := send(p); code != http.StatusBadRequest {
			t.Fatalf("request %d = %d", i+1, code)
		}
	}
	if code := send(p); code != http.StatusTooManyRequests {
		t.Fatalf("sixth request = %d", code)
	}
}

func TestBoardCanOnlyRejectACodePairing(t *testing.T) {
	p := newModel2Pairing(t)
	decide := func(accept bool) *httptest.ResponseRecorder {
		body, _ := json.Marshal(map[string]any{"pairingId": p.pairingID, "accept": accept})
		*p.clock = p.clock.Add(time.Second)
		return pollSigned(t, p.s, p.id, p.board, *p.clock, "POST", "/v1/board/pairing/decide", body)
	}
	if w := decide(true); w.Code != http.StatusConflict || w.Body.String() != `{"error":"code_required"}` {
		t.Fatalf("board accept = %d %q", w.Code, w.Body.String())
	}
	if status := pairTestStatus(t, p.s, p.pairingID); status.Body.String() != `{"status":"pending_approval"}`+"\n" {
		t.Fatalf("board accept changed the pairing: %s", status.Body.String())
	}
	if w := decide(false); w.Code != http.StatusOK {
		t.Fatalf("board reject = %d %s", w.Code, w.Body.String())
	}
	if w := p.try(t, p.code); w.Code != http.StatusConflict || w.Body.String() != `{"error":"already_decided","status":"rejected"}`+"\n" {
		t.Fatalf("code after the board rejected = %d %q", w.Code, w.Body.String())
	}
}

func TestBoardFrameBucket(t *testing.T) {
	s, id, board, clock := authFixture(t)
	jpeg := []byte{0xFF, 0xD8, 0xFF, 0xDB, 1, 2, 3}
	uri := "/v1/board/frame?seq=1"
	// frameTestPost moves the clock one second, which refills half a token.
	sent := 0
	for ; sent < 400; sent++ {
		w := frameTestPost(t, s, id, board, clock, uri, jpeg)
		if w.Code == http.StatusTooManyRequests {
			if w.Body.String() != `{"error":"rate_limited"}` || w.Header().Get("Retry-After") != "1" {
				t.Fatalf("over the bucket = %q, Retry-After %q", w.Body.String(), w.Header().Get("Retry-After"))
			}
			verifyPollSigned(t, s, id, board, "POST", uri, *clock, jpeg, w)
			break
		}
		if w.Code != http.StatusConflict {
			t.Fatalf("frame %d = %d", sent+1, w.Code)
		}
	}
	// 60 tokens, plus half a token per second while they are spent.
	if sent < FrameBurst || sent > 2*FrameBurst+1 {
		t.Fatalf("bucket let %d frames through", sent)
	}
	// A refused frame is counted too: it holds a replay entry like any other.
	bad := frameTestPost(t, s, id, board, clock, "/v1/board/frame", jpeg)
	if bad.Code != http.StatusTooManyRequests && bad.Code != http.StatusBadRequest {
		t.Fatalf("bad frame = %d", bad.Code)
	}
	*clock = clock.Add(FrameBurst * FrameRefill)
	if w := frameTestPost(t, s, id, board, clock, uri, jpeg); w.Code != http.StatusConflict {
		t.Fatalf("frame after a full refill = %d", w.Code)
	}
}

func TestReplayCapacityCoversFrames(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.MaxBoards = 200
	perBoard := FrameBurst + int(6*time.Minute/FrameRefill) + 12 // full bucket and polls
	if got := s.replayCapacity(); got < 200*perBoard {
		t.Fatalf("replay capacity = %d, below %d", got, 200*perBoard)
	}
	s.cfg.MaxBoards = 100000
	if got := s.replayCapacity(); got != replayCeiling {
		t.Fatalf("large fleet capacity = %d", got)
	}
	s.cfg.MaxBoards = 10
	if got := s.replayCapacity(); got != 16384 {
		t.Fatalf("small fleet capacity = %d", got)
	}
}
