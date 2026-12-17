package server

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func jpegBytes(size int) []byte {
	data := bytes.Repeat([]byte{0x42}, size)
	copy(data, []byte{0xFF, 0xD8, 0xFF, 0xE0})
	return data
}

func TestPollCarriesLabOnlyWithLabParam(t *testing.T) {
	s, id, board, clock := labFixture(t)
	cmd := labCommandID(t, s, board, `{"kind":"info","args":{}}`)
	w := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&model=2", nil)
	if w.Code != 200 || strings.Contains(w.Body.String(), `"lab"`) {
		t.Fatalf("poll without lab=1 = %d %s", w.Code, w.Body.String())
	}
	*clock = clock.Add(time.Second)
	w = pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&clock=1&lab=1&model=2", nil)
	var got protocol.PollResponse
	if w.Code != 200 || json.Unmarshal(w.Body.Bytes(), &got) != nil || len(got.Lab) != 1 || !strings.Contains(string(got.Lab[0]), cmd) {
		t.Fatalf("poll with lab=1 = %d %s", w.Code, w.Body.String())
	}
	s.cfg.LabToken = ""
	*clock = clock.Add(time.Second)
	labCommandIDDirect(t, s, board)
	w = pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&clock=1&lab=1&model=2", nil)
	if strings.Contains(w.Body.String(), `"lab"`) {
		t.Fatalf("disabled lab still delivered: %s", w.Body.String())
	}
}

// labCommandIDDirect stores a command without the API (the lab may be disabled).
func labCommandIDDirect(t *testing.T, s *Server, board string) string {
	t.Helper()
	id, _ := newPairToken()
	if err := s.labInsert(context.Background(), labCommand{ID: id, Board: board, Kind: "info", Args: json.RawMessage(`{}`), CreatedAt: s.now().Unix()}); err != nil {
		t.Fatal(err)
	}
	return id
}

func TestLabCommandWakesHeldPoll(t *testing.T) {
	s, id, board, clock := labFixture(t)
	s.cfg.PollHold = 5 * time.Second
	done := make(chan *httptest.ResponseRecorder, 1)
	go func() {
		done <- pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&clock=1&lab=1&model=2", nil)
	}()
	time.Sleep(100 * time.Millisecond)
	cmd := labCommandID(t, s, board, `{"kind":"shot","args":{}}`)
	select {
	case w := <-done:
		if w.Code != 200 || !strings.Contains(w.Body.String(), cmd) {
			t.Fatalf("woken poll = %d %s", w.Code, w.Body.String())
		}
	case <-time.After(3 * time.Second):
		t.Fatal("new lab command did not wake the held poll")
	}
}

func TestLabResendAndExpire(t *testing.T) {
	s, _, board, clock := labFixture(t)
	ctx := context.Background()
	cmd := labCommandID(t, s, board, `{"kind":"info","args":{}}`)
	for delivery := 1; delivery <= 3; delivery++ {
		got, err := s.labDue(ctx, board)
		if err != nil || len(got) != 1 {
			t.Fatalf("delivery %d = %d %v", delivery, len(got), err)
		}
		if again, _ := s.labDue(ctx, board); len(again) != 0 {
			t.Fatalf("delivery %d resent before 120 s", delivery)
		}
		*clock = clock.Add(labResendAfter)
	}
	if got, _ := s.labDue(ctx, board); len(got) != 0 {
		t.Fatal("fourth delivery")
	}
	c, err := s.labGet(ctx, cmd)
	if err != nil || c.status() != "expired" {
		t.Fatalf("after 3 deliveries = %s %v", c.status(), err)
	}
	old := labCommandID(t, s, board, `{"kind":"info","args":{}}`)
	*clock = clock.Add(labQueuedMaxAge + time.Second)
	if c, _ := s.labGet(ctx, old); c.status() != "expired" {
		t.Fatalf("never-delivered command = %s", c.status())
	}
}

// A root command runs at most once: one that restarts the board service
// answers nothing, and a resend would run it again (hakem, 2026-12-17).
func TestLabRootIsDeliveredOnce(t *testing.T) {
	s, _, board, clock := labFixture(t)
	ctx := context.Background()
	cmd := labCommandID(t, s, board, `{"kind":"root","args":{"cmd":"systemctl restart tahtapilotd","timeoutS":100}}`)
	if got, err := s.labDue(ctx, board); err != nil || len(got) != 1 {
		t.Fatalf("first delivery = %d %v", len(got), err)
	}
	*clock = clock.Add(159 * time.Second)
	if got, _ := s.labDue(ctx, board); len(got) != 0 {
		t.Fatal("root command resent")
	}
	if c, _ := s.labGet(ctx, cmd); c.status() != "delivered" {
		t.Fatalf("within timeoutS + 60 s = %s", c.status())
	}
	*clock = clock.Add(time.Second)
	if got, _ := s.labDue(ctx, board); len(got) != 0 {
		t.Fatal("root command resent")
	}
	if c, _ := s.labGet(ctx, cmd); c.status() != "expired" {
		t.Fatalf("after timeoutS + 60 s = %s", c.status())
	}
}

func TestLabResultFromOtherBoardIs404(t *testing.T) {
	s, id, board, clock := labFixture(t)
	other := strings.Repeat("a", 64)
	if _, err := s.db.Exec("INSERT INTO boards (id, public_key, name, enrolled_at) VALUES (?, ?, 'Other', 0)", other, bytes.Repeat([]byte{1}, 32)); err != nil {
		t.Fatal(err)
	}
	foreign := labCommandIDDirect(t, s, other)
	body := []byte(`{"id":"` + foreign + `","ok":true,"error":"","data":{}}`)
	if w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/lab/result", body); w.Code != http.StatusNotFound {
		t.Fatalf("other board's result = %d %s", w.Code, w.Body.String())
	}
	own := labCommandIDDirect(t, s, board)
	*clock = clock.Add(time.Second)
	body = []byte(`{"id":"` + own + `","ok":false,"error":"shell_offline","data":null}`)
	if w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/lab/result", body); w.Code != http.StatusNoContent {
		t.Fatalf("own result = %d %s", w.Code, w.Body.String())
	}
	if c, _ := s.labGet(context.Background(), own); c.status() != "failed" || c.Error.String != "shell_offline" {
		t.Fatalf("stored = %s %q", c.status(), c.Error.String)
	}
}

func TestLabShotLimitsAndMagic(t *testing.T) {
	s, id, board, clock := labFixture(t)
	cmd := labCommandIDDirect(t, s, board)
	post := func(part string, body []byte) int {
		*clock = clock.Add(time.Second)
		return pollSigned(t, s, id, board, *clock, "POST", "/v1/board/lab/shot?id="+cmd+"&part="+part, body).Code
	}
	if code := post("full", jpegBytes(3<<20)); code != http.StatusNoContent {
		t.Fatalf("3 MiB full = %d", code)
	}
	if _, err := os.Stat(filepath.Join(s.labDir(board), cmd+".jpg")); err != nil {
		t.Fatalf("full shot not stored: %v", err)
	}
	if code := post("full", jpegBytes(4<<20+1)); code != http.StatusRequestEntityTooLarge {
		t.Fatalf("4 MiB + 1 = %d", code)
	}
	if code := post("live", jpegBytes(201<<10)); code != http.StatusRequestEntityTooLarge {
		t.Fatalf("201 KiB live = %d", code)
	}
	if code := post("full", []byte("not a jpeg")); code != http.StatusUnsupportedMediaType {
		t.Fatalf("bad magic = %d", code)
	}
	w := labCall(t, s, "GET", "/v1/lab/commands/"+cmd, testLabToken, nil)
	if !strings.Contains(w.Body.String(), `"shot":"/v1/lab/shots/`+cmd+`"`) {
		t.Fatalf("command shot link = %s", w.Body.String())
	}
	if g := labCall(t, s, "GET", "/v1/lab/shots/"+cmd, testLabToken, nil); g.Code != 200 || g.Header().Get("Content-Type") != "image/jpeg" || g.Body.Len() != 3<<20 {
		t.Fatalf("shot get = %d %s %d", g.Code, g.Header().Get("Content-Type"), g.Body.Len())
	}
}

// trackingReader records whether the handler read the body at all.
type trackingReader struct{ read bool }

func (r *trackingReader) Read(p []byte) (int, error) {
	r.read = true
	return 0, nil
}

func TestShotRouteUnknownBoardNotRead(t *testing.T) {
	s, id, _, clock := labFixture(t)
	body := &trackingReader{}
	req := httptest.NewRequest("POST", "/v1/board/lab/shot?id=AAAAAAAAAAAAAAAAAAAAAA&part=full", body)
	ts, sig := reqsign.Sign(id.Private, "POST", req.URL.RequestURI(), *clock, nil)
	req.Header.Set(reqsign.HeaderBoard, strings.Repeat("b", 64))
	req.Header.Set(reqsign.HeaderTime, ts)
	req.Header.Set(reqsign.HeaderSig, sig)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, req)
	if w.Code != http.StatusUnauthorized || body.read {
		t.Fatalf("unknown board = %d, body read %v", w.Code, body.read)
	}
}

func TestOtherSignedRoutesKeep64KiB(t *testing.T) {
	s, id, board, clock := labFixture(t)
	for _, uri := range []string{"/v1/board/lab/result", "/v1/board/events", "/v1/board/report"} {
		*clock = clock.Add(time.Second)
		if w := pollSigned(t, s, id, board, *clock, "POST", uri, bytes.Repeat([]byte("x"), 64*1024+1)); w.Code != http.StatusRequestEntityTooLarge {
			t.Fatalf("%s with 64 KiB + 1 = %d", uri, w.Code)
		}
	}
}

func TestLabLiveKeepsNewest(t *testing.T) {
	s, id, board, clock := labFixture(t)
	cmd := labCommandIDDirect(t, s, board)
	for i, size := range []int{1000, 2000} {
		*clock = clock.Add(time.Second)
		if w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/lab/shot?id="+cmd+"&part=live", jpegBytes(size)); w.Code != http.StatusNoContent {
			t.Fatalf("live %d = %d", i, w.Code)
		}
	}
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/live", testLabToken, nil)
	if w.Code != 200 || w.Body.Len() != 2000 || w.Header().Get("X-TP-Shot-At") == "" {
		t.Fatalf("live = %d len %d", w.Code, w.Body.Len())
	}
	*clock = clock.Add(labLiveFresh + time.Second)
	if w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/live", testLabToken, nil); w.Code != http.StatusNotFound {
		t.Fatalf("stale live = %d", w.Code)
	}
}

func TestLabAckOfLabIntentNotRoutedToPhone(t *testing.T) {
	s, _, board, _ := labFixture(t)
	cmd := labCommandID(t, s, board, `{"kind":"intent","args":{"type":"timer.start","args":{"durationMs":60000}}}`)
	ok, rev := true, int64(4)
	ack, _ := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: cmd, OK: &ok, Rev: &rev})
	s.controllers.mu.Lock()
	s.controllers.pending[board] = map[string]controllerPending{cmd: {expires: s.now().Add(time.Minute)}}
	s.controllers.mu.Unlock()
	s.controllers.Publish(board, []json.RawMessage{ack})
	s.controllers.mu.Lock()
	_, stillPending := s.controllers.pending[board][cmd]
	s.controllers.mu.Unlock()
	if !stillPending {
		t.Fatal("lab ack was routed through the phone path")
	}
	if c, _ := s.labGet(context.Background(), cmd); c.status() != "done" {
		t.Fatalf("lab intent status = %s", c.status())
	}
}

func TestLabRetentionDeletesOldShots(t *testing.T) {
	s, _, board, clock := labFixture(t)
	dir := s.labDir(board)
	if err := os.MkdirAll(dir, 0700); err != nil {
		t.Fatal(err)
	}
	oldShot, newShot := filepath.Join(dir, "old.jpg"), filepath.Join(dir, "new.jpg")
	for _, p := range []string{oldShot, newShot} {
		if err := os.WriteFile(p, jpegBytes(10), 0600); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Chtimes(oldShot, clock.Add(-25*time.Hour), clock.Add(-25*time.Hour)); err != nil {
		t.Fatal(err)
	}
	if err := os.Chtimes(newShot, clock.Add(-time.Hour), clock.Add(-time.Hour)); err != nil {
		t.Fatal(err)
	}
	oldRow := labCommandIDDirect(t, s, board)
	if _, err := s.db.Exec("UPDATE lab_commands SET created_at = ? WHERE id = ?", clock.Add(-31*24*time.Hour).Unix(), oldRow); err != nil {
		t.Fatal(err)
	}
	fresh := labCommandIDDirect(t, s, board)
	s.labSweep(context.Background())
	if _, err := os.Stat(oldShot); !os.IsNotExist(err) {
		t.Fatal("25 h old shot kept")
	}
	if _, err := os.Stat(newShot); err != nil {
		t.Fatal("1 h old shot deleted")
	}
	if _, err := s.labGet(context.Background(), oldRow); err != errLabNotFound {
		t.Fatal("31 day old row kept")
	}
	if _, err := s.labGet(context.Background(), fresh); err != nil {
		t.Fatal("fresh row deleted")
	}
}

func TestLabStateFollowsPatches(t *testing.T) {
	s, _, board, _ := labFixture(t)
	rev := int64(5)
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Snapshot: json.RawMessage(`{"rev":5,"scene":{"kind":"idle"},"overlays":{"timer":null}}`),
	}, nil)
	rev = 6
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Patch: []protocol.PatchOp{
			{Op: "replace", Path: "/scene/kind", Value: json.RawMessage(`"attention"`)},
			{Op: "replace", Path: "/rev", Value: json.RawMessage("6")},
		},
	}, nil)
	rev = 7
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Patch: []protocol.PatchOp{
			{Op: "add", Path: "/scene/message", Value: json.RawMessage(`"Listen"`)},
			{Op: "replace", Path: "/rev", Value: json.RawMessage("7")},
		},
	}, nil)
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/state", testLabToken, nil)
	var got map[string]any
	if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &got) != nil {
		t.Fatalf("lab state = %d %s", w.Code, w.Body.String())
	}
	if w.Header().Get("X-TP-Rev") != "7" || w.Header().Get("Cache-Control") != "no-store" {
		t.Fatalf("lab state headers = %#v", w.Header())
	}
	scene, ok := got["scene"].(map[string]any)
	if !ok || scene["kind"] != "attention" || scene["message"] != "Listen" || got["rev"] != float64(7) {
		t.Fatalf("lab state was not reconstructed: %#v", got)
	}
	if _, hasEnvelope := got["kind"]; hasEnvelope {
		t.Fatalf("lab state is an envelope: %#v", got)
	}
}

// The board engine raises rev after diffing, so its patches never carry /rev;
// the lab document must still report the envelope's revision (classroom board,
// audit 2026-12-14-02: the document stayed at rev 90 while X-TP-Rev moved on).
func TestLabStateRevFollowsEnvelopeWithoutRevPatch(t *testing.T) {
	s, _, board, _ := labFixture(t)
	rev := int64(90)
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Snapshot: json.RawMessage(`{"rev":90,"scene":{"kind":"idle"}}`),
	}, nil)
	rev = 91
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Patch: []protocol.PatchOp{{Op: "replace", Path: "/scene/kind", Value: json.RawMessage(`"attention"`)}},
	}, nil)
	w := labCall(t, s, "GET", "/v1/lab/boards/"+board+"/state", testLabToken, nil)
	var got map[string]any
	if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &got) != nil {
		t.Fatalf("lab state = %d %s", w.Code, w.Body.String())
	}
	if w.Header().Get("X-TP-Rev") != "91" || got["rev"] != float64(91) {
		t.Fatalf("lab state rev = header %q doc %#v", w.Header().Get("X-TP-Rev"), got["rev"])
	}
}

func TestLabStateGapRequestsSyncOnce(t *testing.T) {
	s, _, board, clock := labFixture(t)
	rev := int64(5)
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Snapshot: json.RawMessage(`{"scene":{"kind":"idle"}}`),
	}, nil)
	rev = 7
	s.labObserve(board, protocol.Envelope{
		V: 1, Kind: protocol.KindState, Rev: &rev,
		Patch: []protocol.PatchOp{
			{Op: "replace", Path: "/scene/kind", Value: json.RawMessage(`"attention"`)},
		},
	}, nil)
	uri := "/v1/lab/boards/" + board + "/state"
	for i := range 2 {
		w := labCall(t, s, "GET", uri, testLabToken, nil)
		if w.Code != http.StatusNotFound || !strings.Contains(w.Body.String(), `"no_state"`) {
			t.Fatalf("gap state %d = %d %s", i, w.Code, w.Body.String())
		}
	}
	checkSyncs := func(want int) {
		t.Helper()
		queue, err := s.readQueue(context.Background(), board, 0)
		if err != nil || len(queue.Envelopes) != want {
			t.Fatalf("sync count = %d, want %d; err %v", len(queue.Envelopes), want, err)
		}
		for _, raw := range queue.Envelopes {
			env, err := protocol.Decode(raw)
			if err != nil || env.Kind != protocol.KindSync {
				t.Fatalf("unexpected lab sync request %s (%v)", raw, err)
			}
		}
	}
	checkSyncs(1)
	*clock = clock.Add(10 * time.Second)
	w := labCall(t, s, "GET", uri, testLabToken, nil)
	if w.Code != http.StatusNotFound {
		t.Fatalf("gap after retry interval = %d %s", w.Code, w.Body.String())
	}
	checkSyncs(2)
}

func TestLabWaitersReleased(t *testing.T) {
	s, _, board, _ := labFixture(t)
	done := labCommandIDDirect(t, s, board)
	if err := s.labFinish(context.Background(), done, board, true, "", json.RawMessage(`{}`)); err != nil {
		t.Fatal(err)
	}
	checkWaiters := func() {
		t.Helper()
		s.labWaiters.mu.Lock()
		defer s.labWaiters.mu.Unlock()
		if len(s.labWaiters.waiters) != 0 {
			t.Fatalf("retained waiters: %d", len(s.labWaiters.waiters))
		}
	}
	if w := labCall(t, s, "GET", "/v1/lab/commands/"+done+"?wait=1", testLabToken, nil); w.Code != http.StatusOK {
		t.Fatalf("finished = %d %s", w.Code, w.Body.String())
	}
	checkWaiters()
	unknown, err := newPairToken()
	if err != nil {
		t.Fatal(err)
	}
	if w := labCall(t, s, "GET", "/v1/lab/commands/"+unknown+"?wait=1", testLabToken, nil); w.Code != http.StatusNotFound {
		t.Fatalf("unknown = %d %s", w.Code, w.Body.String())
	}
	checkWaiters()
	pending := labCommandIDDirect(t, s, board)
	if w := labCall(t, s, "GET", "/v1/lab/commands/"+pending+"?wait=1", testLabToken, nil); w.Code != http.StatusOK {
		t.Fatalf("pending = %d %s", w.Code, w.Body.String())
	}
	checkWaiters()
}
