package server

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

const testLabToken = "lab-test-token-0123456789-abcdefghijklmnopqrstuv"

func labFixture(t *testing.T) (*Server, *identity.Identity, string, *time.Time) {
	t.Helper()
	s, id, board, clock := authFixture(t)
	s.cfg.LabToken = testLabToken
	s.cfg.PollHold = 20 * time.Millisecond
	return s, id, board, clock
}

func labCall(t *testing.T, s *Server, method, uri, token string, body []byte) *httptest.ResponseRecorder {
	t.Helper()
	r := httptest.NewRequest(method, uri, bytes.NewReader(body))
	r.Header.Set("CF-Connecting-IP", "198.51.100.7")
	if token != "" {
		r.Header.Set("Authorization", "Bearer "+token)
	}
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	return w
}

func labCommandID(t *testing.T, s *Server, board, body string) string {
	t.Helper()
	w := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/commands", testLabToken, []byte(body))
	if w.Code != http.StatusAccepted {
		t.Fatalf("command %s = %d %s", body, w.Code, w.Body.String())
	}
	var out struct{ ID string }
	if err := json.Unmarshal(w.Body.Bytes(), &out); err != nil || !validPairingID(out.ID) {
		t.Fatalf("command id = %q %v", out.ID, err)
	}
	return out.ID
}

func TestLabDisabledWithoutToken(t *testing.T) {
	s, _, board, _ := authFixture(t)
	for _, uri := range []string{"/v1/lab/boards", "/v1/lab/boards/" + board + "/live"} {
		if w := labCall(t, s, "GET", uri, testLabToken, nil); w.Code != http.StatusNotFound {
			t.Fatalf("%s without TP_LAB_TOKEN = %d", uri, w.Code)
		}
	}
}

func TestLabRejectsWrongToken(t *testing.T) {
	s, _, _, _ := labFixture(t)
	if w := labCall(t, s, "GET", "/v1/lab/boards", "", nil); w.Code != http.StatusUnauthorized {
		t.Fatalf("missing token = %d", w.Code)
	}
	for i := 2; i <= 10; i++ {
		if w := labCall(t, s, "GET", "/v1/lab/boards", "wrong-token", nil); w.Code != http.StatusUnauthorized {
			t.Fatalf("wrong token %d = %d", i, w.Code)
		}
	}
	if w := labCall(t, s, "GET", "/v1/lab/boards", testLabToken, nil); w.Code != http.StatusTooManyRequests {
		t.Fatalf("after 10 failures = %d", w.Code)
	}
}

func TestLabBoardsList(t *testing.T) {
	s, _, board, _ := labFixture(t)
	w := labCall(t, s, "GET", "/v1/lab/boards", testLabToken, nil)
	var list []struct {
		Board, Short, Name string
		Online, Controlled bool
		Selftest           *json.RawMessage
	}
	if w.Code != 200 || json.Unmarshal(w.Body.Bytes(), &list) != nil || len(list) != 1 {
		t.Fatalf("boards = %d %s", w.Code, w.Body.String())
	}
	if list[0].Board != board || list[0].Short != board[:8] || list[0].Name != "Board" || list[0].Controlled || list[0].Selftest != nil {
		t.Fatalf("board item = %+v", list[0])
	}
}

func TestLabCommandValidation(t *testing.T) {
	s, _, board, _ := labFixture(t)
	bad := []string{
		`{"kind":"rm","args":{}}`,
		`{"kind":"shot","args":{"x":1}}`,
		`{"kind":"probe","args":{"x":1}}`,
		`{"kind":"live","args":{"seconds":601}}`,
		`{"kind":"live","args":{"seconds":-1}}`,
		`{"kind":"logs","args":{"lines":0}}`,
		`{"kind":"logs","args":{"lines":501}}`,
		`{"kind":"journal","args":{"lines":0}}`,
		`{"kind":"journal","args":{"lines":501}}`,
		`{"kind":"journal","args":{"lines":500,"extra":1}}`,
		`{"kind":"press","args":{"target":"qr.close"}}`,
		`{"kind":"reload","args":{}}`,
		`{"kind":"intent","args":{"type":"content.page","args":{"delta":1}}}`,
		`{"kind":"intent","args":{"type":"approval.decide","args":{}}}`,
		`{"kind":"intent","args":{"type":"lease.end","args":{}}}`,
		`{"kind":"intent","args":{"type":"system.incoming","args":{}}}`,
		`{"kind":"shot","args":{},"extra":1}`,
		`{"kind":"root","args":{"cmd":"","timeoutS":5}}`,
		`{"kind":"root","args":{"cmd":"  ","timeoutS":5}}`,
		`{"kind":"root","args":{"cmd":"id","timeoutS":0}}`,
		`{"kind":"root","args":{"cmd":"id","timeoutS":301}}`,
		`{"kind":"root","args":{"cmd":"id"}}`,
		`{"kind":"root","args":{"cmd":"a\u0000b","timeoutS":5}}`,
		`{"kind":"root","args":{"cmd":"` + strings.Repeat("a", 4097) + `","timeoutS":5}}`,
	}
	for _, body := range bad {
		if w := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/commands", testLabToken, []byte(body)); w.Code != http.StatusBadRequest {
			t.Fatalf("%s = %d", body, w.Code)
		}
	}
	for _, body := range []string{`{"kind":"shot","args":{}}`, `{"kind":"live","args":{"seconds":600}}`,
		`{"kind":"probe","args":{}}`,
		`{"kind":"logs","args":{"lines":500}}`, `{"kind":"journal","args":{"lines":500}}`,
		`{"kind":"intent","args":{"type":"program.act","args":{"action":"next"}}}`,
		`{"kind":"root","args":{"cmd":"systemctl restart tahtapilotd; ps -ef","timeoutS":300}}`} {
		labCommandID(t, s, board, body)
	}
	if w := labCall(t, s, "POST", "/v1/lab/boards/"+strings.Repeat("0", 64)+"/commands", testLabToken, []byte(`{"kind":"shot","args":{}}`)); w.Code != http.StatusNotFound {
		t.Fatalf("unknown board = %d", w.Code)
	}
}

func TestLabBoardsCountsHeldPolls(t *testing.T) {
	s, id, board, clock := labFixture(t)
	s.cfg.PollHold = 500 * time.Millisecond
	readPolls := func() int {
		t.Helper()
		w := labCall(t, s, "GET", "/v1/lab/boards", testLabToken, nil)
		var items []struct {
			Board string
			Polls *int
		}
		if w.Code != http.StatusOK || json.Unmarshal(w.Body.Bytes(), &items) != nil ||
			len(items) != 1 || items[0].Board != board || items[0].Polls == nil {
			t.Fatalf("boards response missing polls: %d %s", w.Code, w.Body.String())
		}
		return *items[0].Polls
	}
	var wg sync.WaitGroup
	defer wg.Wait()
	for _, uri := range []string{"/v1/board/poll?cursor=0&extra=1&model=2", "/v1/board/poll?cursor=0&extra=2&model=2"} {
		wg.Go(func() {
			w := pollSigned(t, s, id, board, *clock, "GET", uri, nil)
			if w.Code != http.StatusOK {
				t.Errorf("held poll = %d", w.Code)
			}
		})
	}
	got := 0
	for deadline := time.Now().Add(450 * time.Millisecond); time.Now().Before(deadline); {
		got = readPolls()
		if got == 2 {
			break
		}
		time.Sleep(5 * time.Millisecond)
	}
	if got != 2 {
		t.Fatalf("held polls = %d, want 2", got)
	}
	wg.Wait()
	if got := readPolls(); got != 0 {
		t.Fatalf("completed polls = %d, want 0", got)
	}
}

func TestLabIntentEnqueuedLikePhoneIntent(t *testing.T) {
	s, _, board, _ := labFixture(t)
	id := labCommandID(t, s, board, `{"kind":"intent","args":{"type":"desktop.show","args":{}}}`)
	resp, err := s.readQueue(context.Background(), board, 0)
	if err != nil || len(resp.Envelopes) != 1 {
		t.Fatalf("queue = %+v %v", resp, err)
	}
	env, err := protocol.Decode(resp.Envelopes[0])
	if err != nil || env.Kind != protocol.KindIntent || env.ID != id || env.Type != "desktop.show" || env.BaseRev == nil || *env.BaseRev != 0 {
		t.Fatalf("envelope = %+v %v", env, err)
	}
	if strings.Contains(string(resp.Envelopes[0]), "origin") {
		t.Fatal("lab intent must look exactly like a phone intent")
	}
}

// The Rust board speaks model 2: the lab page and the morning check send its
// intents. Shutting the board down, locking its screen or ending a lease stay
// the phone's.
func TestLabSendsModel2Intents(t *testing.T) {
	s, _, board, _ := labFixture(t)
	for _, body := range []string{
		`{"kind":"intent","args":{"type":"screen.view","args":{"live":false}}}`,
		`{"kind":"intent","args":{"type":"file.open","args":{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA"}}}`,
		`{"kind":"intent","args":{"type":"window.focus","args":{"id":"4a0000c"}}}`,
		`{"kind":"intent","args":{"type":"program.act","args":{"action":"next"}}}`,
		`{"kind":"intent","args":{"type":"desktop.show","args":{}}}`,
		`{"kind":"intent","args":{"type":"link.open","args":{"url":"https://example.org"}}}`,
		`{"kind":"intent","args":{"type":"window.minimize","args":{"id":"4a0000c"}}}`,
		`{"kind":"intent","args":{"type":"window.close","args":{"id":"4a0000c"}}}`,
		`{"kind":"intent","args":{"type":"audio.set","args":{"volume":40}}}`,
		`{"kind":"intent","args":{"type":"app.launch","args":{"app":"firefox-esr"}}}`,
	} {
		labCommandID(t, s, board, body)
	}
	for _, typ := range []string{"power.off", "power.reboot", "power.cancel", "screen.lock", "lease.end", "system.controller", "system.incoming", "system.approval", "approval.decide"} {
		body := `{"kind":"intent","args":{"type":"` + typ + `","args":{}}}`
		if w := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/commands", testLabToken, []byte(body)); w.Code != http.StatusBadRequest {
			t.Errorf("%s = %d, want 400", typ, w.Code)
		}
	}
}

func TestLabMaterialUsesSpool(t *testing.T) {
	s, _, board, _ := labFixture(t)
	pdf := []byte("%PDF-1.7\nlab test\n")
	w := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/material?ext=pdf", testLabToken, pdf)
	var out struct{ MaterialID string }
	if w.Code != http.StatusCreated || json.Unmarshal(w.Body.Bytes(), &out) != nil || !validPairingID(out.MaterialID) {
		t.Fatalf("material = %d %s", w.Code, w.Body.String())
	}
	if _, _, ok := s.spool.lookup(board, out.MaterialID); !ok {
		t.Fatal("material not in spool")
	}
	resp, _ := s.readQueue(context.Background(), board, 0)
	if len(resp.Envelopes) != 1 || !strings.Contains(string(resp.Envelopes[0]), `"system.incoming"`) || !strings.Contains(string(resp.Envelopes[0]), out.MaterialID) {
		t.Fatalf("incoming = %s", resp.Envelopes)
	}
	again := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/material?ext=pdf", testLabToken, pdf)
	if again.Code != http.StatusCreated || !strings.Contains(again.Body.String(), out.MaterialID) {
		t.Fatalf("dedup = %d %s", again.Code, again.Body.String())
	}
	if bad := labCall(t, s, "POST", "/v1/lab/boards/"+board+"/material?ext=pdf", testLabToken, []byte("not a pdf")); bad.Code != http.StatusUnsupportedMediaType {
		t.Fatalf("sniff = %d", bad.Code)
	}
}

func TestLabWaitReturnsWhenDone(t *testing.T) {
	s, _, board, _ := labFixture(t)
	id := labCommandID(t, s, board, `{"kind":"info","args":{}}`)
	go func() {
		time.Sleep(50 * time.Millisecond)
		_ = s.labFinish(context.Background(), id, board, true, "", json.RawMessage(`{"version":"0.123"}`))
	}()
	start := time.Now()
	w := labCall(t, s, "GET", "/v1/lab/commands/"+id+"?wait=10", testLabToken, nil)
	var out struct {
		Status string
		OK     bool
		Data   json.RawMessage
	}
	if w.Code != 200 || json.Unmarshal(w.Body.Bytes(), &out) != nil || out.Status != "done" || !out.OK || !strings.Contains(string(out.Data), "0.123") {
		t.Fatalf("wait = %d %s", w.Code, w.Body.String())
	}
	if time.Since(start) > 5*time.Second {
		t.Fatal("wait did not return when the command finished")
	}
}

// D139: parallel failures are all counted, and failure windows of clients
// that went quiet are dropped instead of piling up.
func TestLabFailuresCountedAndPruned(t *testing.T) {
	s, _, _, clock := labFixture(t)
	var wg sync.WaitGroup
	for range 40 {
		wg.Go(func() { labCall(t, s, "GET", "/v1/lab/boards", "wrong-token", nil) })
	}
	wg.Wait()
	s.labAuth.mu.Lock()
	count := s.labAuth.fails["198.51.100.7"].count
	s.labAuth.mu.Unlock()
	if count < labFailLimit {
		t.Fatalf("parallel failures counted = %d, want at least %d", count, labFailLimit)
	}
	if w := labCall(t, s, "GET", "/v1/lab/boards", testLabToken, nil); w.Code != http.StatusTooManyRequests {
		t.Fatalf("after 40 parallel failures = %d", w.Code)
	}
	for i := range 50 {
		r := httptest.NewRequest("GET", "/v1/lab/boards", nil)
		r.Header.Set("CF-Connecting-IP", "203.0.113."+strconv.Itoa(i+1))
		r.Header.Set("Authorization", "Bearer wrong-token")
		s.Handler().ServeHTTP(httptest.NewRecorder(), r)
	}
	*clock = clock.Add(time.Minute)
	if w := labCall(t, s, "GET", "/v1/lab/boards", testLabToken, nil); w.Code != http.StatusOK {
		t.Fatalf("after the window = %d", w.Code)
	}
	s.labAuth.mu.Lock()
	left := len(s.labAuth.fails)
	s.labAuth.mu.Unlock()
	if left != 0 {
		t.Fatalf("expired failure windows kept: %d", left)
	}
}
