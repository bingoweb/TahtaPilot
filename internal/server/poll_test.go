package server

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func intentForPoll(t *testing.T, i int) []byte {
	t.Helper()
	rev := int64(0)
	data, err := json.Marshal(protocol.Envelope{
		V: 1, Kind: protocol.KindIntent, ID: fmt.Sprintf("%016d", i),
		BaseRev: &rev, Type: "scene.idle", Args: json.RawMessage("{}"),
	})
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func pollSigned(t *testing.T, s *Server, id *identity.Identity, board string, when time.Time, method, uri string, body []byte) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(method, uri, bytes.NewReader(body))
	ts, sig := reqsign.Sign(id.Private, method, req.URL.RequestURI(), when, body)
	req.Header.Set(reqsign.HeaderBoard, board)
	req.Header.Set(reqsign.HeaderTime, ts)
	req.Header.Set(reqsign.HeaderSig, sig)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, req)
	return w
}

func verifyPollSigned(t *testing.T, s *Server, id *identity.Identity, board string, method, uri string, when time.Time, body []byte, w *httptest.ResponseRecorder) {
	t.Helper()
	headers := w.Header().Values(protocol.HeaderServerSig)
	if len(headers) != 1 {
		t.Fatalf("server signature count = %d", len(headers))
	}
	sig, err := base64.RawURLEncoding.DecodeString(headers[0])
	ts, reqSig := reqsign.Sign(id.Private, method, uri, when, body)
	if err != nil || !ed25519.Verify(s.key.Public, protocol.ResponseCanonical(method, uri, board, ts, reqSig, w.Code, w.Body.Bytes()), sig) {
		t.Fatal("server response signature invalid")
	}
	if w.Header().Get("Cache-Control") != "no-store" {
		t.Fatal("cache control must be no-store")
	}
}

func TestLongPollQueueSignatureAndCursor(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = 10 * time.Millisecond
	for i := 1; i <= 3; i++ {
		seq, err := s.Enqueue(context.Background(), board, intentForPoll(t, i))
		if err != nil || seq != int64(i) {
			t.Fatalf("enqueue %d = %d, %v", i, seq, err)
		}
	}
	w := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&model=2", nil)
	if w.Code != 200 {
		t.Fatalf("poll = %d: %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "GET", "/v1/board/poll?cursor=0&model=2", *clock, nil, w)
	var got protocol.PollResponse
	if err := json.Unmarshal(w.Body.Bytes(), &got); err != nil || got.Cursor != 3 || len(got.Envelopes) != 3 {
		t.Fatalf("poll response = %+v, %v", got, err)
	}
	for i, raw := range got.Envelopes {
		env, err := protocol.Decode(raw)
		if err != nil || env.ID != fmt.Sprintf("%016d", i+1) {
			t.Fatalf("order %d: %+v, %v", i, env, err)
		}
	}
	sig, _ := base64.RawURLEncoding.DecodeString(w.Header().Get(protocol.HeaderServerSig))
	tampered := append([]byte(nil), w.Body.Bytes()...)
	tampered[len(tampered)-1] ^= 1
	ts0, reqSig0 := reqsign.Sign(id.Private, "GET", "/v1/board/poll?cursor=0&model=2", *clock, nil)
	if ed25519.Verify(s.key.Public, protocol.ResponseCanonical("GET", "/v1/board/poll?cursor=0&model=2", board, ts0, reqSig0, 200, tampered), sig) {
		t.Fatal("changed body verified")
	}
	*clock = clock.Add(time.Second)
	empty := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=3&model=2", nil)
	if empty.Code != 200 || !strings.Contains(empty.Body.String(), "\"envelopes\":[]") {
		t.Fatalf("empty poll = %d %s", empty.Code, empty.Body.String())
	}
	var pending int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", board).Scan(&pending); err != nil || pending != 0 {
		t.Fatalf("ack did not delete queue: %d %v", pending, err)
	}
	*clock = clock.Add(time.Second)
	ahead := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=4&model=2", nil)
	if ahead.Code != 409 || !strings.Contains(ahead.Body.String(), "\"cursor\":3") {
		t.Fatalf("ahead = %d %s", ahead.Code, ahead.Body.String())
	}
	verifyPollSigned(t, s, id, board, "GET", "/v1/board/poll?cursor=4&model=2", *clock, nil, ahead)
	for _, bad := range []string{"", "?cursor=-1", "?cursor=01", "?cursor=abc", "?cursor=9007199254740992", "?cursor=0&cursor=1"} {
		*clock = clock.Add(time.Second)
		uri := "/v1/board/poll" + bad
		reply := pollSigned(t, s, id, board, *clock, "GET", uri, nil)
		if reply.Code != 400 || !strings.Contains(reply.Body.String(), "bad_cursor") {
			t.Fatalf("%s = %d %s", uri, reply.Code, reply.Body.String())
		}
	}
	for i := 4; i <= 73; i++ {
		if _, err := s.Enqueue(context.Background(), board, intentForPoll(t, i)); err != nil {
			t.Fatal(err)
		}
	}
	*clock = clock.Add(time.Second)
	first := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=3&model=2", nil)
	if err := json.Unmarshal(first.Body.Bytes(), &got); err != nil || got.Cursor != 67 || len(got.Envelopes) != 64 {
		t.Fatalf("batch 64: %+v, %v", got, err)
	}
	*clock = clock.Add(time.Second)
	second := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=67&model=2", nil)
	if err := json.Unmarshal(second.Body.Bytes(), &got); err != nil || got.Cursor != 73 || len(got.Envelopes) != 6 {
		t.Fatalf("batch 6: %+v, %v", got, err)
	}
}

func TestPollSkipsUndecodableRow(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = 5 * time.Millisecond
	if seq, err := s.Enqueue(context.Background(), board, intentForPoll(t, 1)); err != nil || seq != 1 {
		t.Fatalf("first enqueue = %d, %v", seq, err)
	}
	if _, err := s.db.Exec("UPDATE boards SET queue_seq = 2 WHERE id = ?", board); err != nil {
		t.Fatal(err)
	}
	if _, err := s.db.Exec("INSERT INTO queue (board_id, seq, envelope, created_at) VALUES (?, ?, ?, ?)",
		board, 2, []byte("{invalid json"), clock.Unix()); err != nil {
		t.Fatal(err)
	}
	if seq, err := s.Enqueue(context.Background(), board, intentForPoll(t, 3)); err != nil || seq != 3 {
		t.Fatalf("third enqueue = %d, %v", seq, err)
	}
	const uri = "/v1/board/poll?cursor=0&model=2"
	w := pollSigned(t, s, id, board, *clock, "GET", uri, nil)
	if w.Code != 200 {
		t.Fatalf("poll status = %d: %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "GET", uri, *clock, nil, w)
	var response protocol.PollResponse
	if err := json.Unmarshal(w.Body.Bytes(), &response); err != nil || response.Cursor != 3 || len(response.Envelopes) != 2 {
		t.Fatalf("poll skipped row incorrectly: %+v, err=%v", response, err)
	}
	for i, wantID := range []string{"0000000000000001", "0000000000000003"} {
		env, err := protocol.Decode(response.Envelopes[i])
		if err != nil || env.ID != wantID {
			t.Fatalf("envelope %d = %+v, want id %s, err %v", i, env, wantID, err)
		}
	}
	*clock = clock.Add(time.Second)
	ack := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=3&model=2", nil)
	if ack.Code != 200 {
		t.Fatalf("ack poll = %d: %s", ack.Code, ack.Body.String())
	}
	var remaining int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", board).Scan(&remaining); err != nil || remaining != 0 {
		t.Fatalf("ack did not remove all three rows: remaining=%d, err=%v", remaining, err)
	}
}

func TestPollSkipsStaleControllerIntents(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = 5 * time.Millisecond
	now := *clock
	for _, item := range []struct {
		age time.Duration
		env protocol.Envelope
	}{
		{61 * time.Second, controllerTestIntent("StaleTimerStart01", "desktop.show")},
		{59 * time.Second, controllerTestIntent("FreshTimerStart01", "desktop.show")},
		{2 * time.Hour, controllerTestIntent("SystemApproval01", "system.approval")},
		{61 * time.Second, protocol.Envelope{V: 1, Kind: protocol.KindSync}},
	} {
		*clock = now.Add(-item.age)
		data, err := json.Marshal(item.env)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := s.Enqueue(context.Background(), board, data); err != nil {
			t.Fatalf("enqueue %s at age %s: %v", item.env.Type, item.age, err)
		}
	}
	*clock = now
	w := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=0&model=2", nil)
	if w.Code != 200 {
		t.Fatalf("poll status = %d: %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "GET", "/v1/board/poll?cursor=0&model=2", *clock, nil, w)
	var got protocol.PollResponse
	if err := json.Unmarshal(w.Body.Bytes(), &got); err != nil || got.Cursor != 4 || len(got.Envelopes) != 2 {
		t.Fatalf("stale filter = %+v, %v", got, err)
	}
	for i, want := range []string{"desktop.show", "system.approval"} {
		env, err := protocol.Decode(got.Envelopes[i])
		if err != nil || env.Kind != protocol.KindIntent || env.Type != want {
			t.Fatalf("retained envelope %d = %+v, %v", i, env, err)
		}
	}
	*clock = now.Add(time.Second)
	ack := pollSigned(t, s, id, board, *clock, "GET", "/v1/board/poll?cursor=4&model=2", nil)
	if ack.Code != 200 {
		t.Fatalf("ack poll = %d: %s", ack.Code, ack.Body.String())
	}
	var remaining int
	if err := s.db.QueryRow("SELECT COUNT(*) FROM queue WHERE board_id = ?", board).Scan(&remaining); err != nil || remaining != 0 {
		t.Fatalf("skipped and delivered rows not acknowledged: %d, %v", remaining, err)
	}
}

func TestLongPollWakeWithoutHoldingDBConnection(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = 5 * time.Second
	req := httptest.NewRequest("GET", "/v1/board/poll?cursor=0&model=2", nil)
	ts, sig := reqsign.Sign(id.Private, req.Method, req.URL.RequestURI(), *clock, nil)
	req.Header.Set(reqsign.HeaderBoard, board)
	req.Header.Set(reqsign.HeaderTime, ts)
	req.Header.Set(reqsign.HeaderSig, sig)
	done := make(chan *httptest.ResponseRecorder, 1)
	go func() {
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, req)
		done <- w
	}()
	time.Sleep(40 * time.Millisecond)
	other, err := identity.Generate(*clock)
	if err != nil {
		t.Fatal(err)
	}
	start := time.Now()
	r := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: other.PublicKeyBase64(), Name: "Second"}, "203.0.113.9")
	if r.Code != 200 {
		t.Fatalf("second enrollment %d", r.Code)
	}
	reply, err := protocol.DecodeEnrollmentResponse(r.Body.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	if _, err := s.Enqueue(context.Background(), reply.BoardID, intentForPoll(t, 10)); err != nil || time.Since(start) >= 500*time.Millisecond {
		t.Fatalf("other board queued late: %v", err)
	}
	start = time.Now()
	if _, err := s.Enqueue(context.Background(), board, intentForPoll(t, 11)); err != nil {
		t.Fatal(err)
	}
	select {
	case w := <-done:
		if w.Code != 200 || time.Since(start) >= 150*time.Millisecond {
			t.Fatalf("wake slow: status=%d duration=%s", w.Code, time.Since(start))
		}
	case <-time.After(1 * time.Second):
		t.Fatal("poll did not wake")
	}
}

func TestLongPollSequencePersistsAcrossRestart(t *testing.T) {
	dir := t.TempDir()
	cfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	cfg.DBPath = filepath.Join(dir, "db.sqlite")
	cfg.ActivationCode = "test-only"
	now := time.Now()
	s, err := New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), func() time.Time { return now })
	if err != nil {
		t.Fatal(err)
	}
	id, _ := identity.Generate(now)
	enrolled := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.1")
	reply, err := protocol.DecodeEnrollmentResponse(enrolled.Body.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	seq, err := s.Enqueue(context.Background(), reply.BoardID, intentForPoll(t, 1))
	if err != nil || seq != 1 {
		t.Fatalf("enqueue %d %v", seq, err)
	}
	if _, err := s.db.Exec("DELETE FROM queue WHERE board_id = ?", reply.BoardID); err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	s, err = New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), func() time.Time { return now.Add(time.Second) })
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	seq, err = s.Enqueue(context.Background(), reply.BoardID, intentForPoll(t, 2))
	if err != nil || seq != 2 {
		t.Fatalf("sequence reused: %d %v", seq, err)
	}
}

type collectPollEvents struct{ values []json.RawMessage }

func (c *collectPollEvents) Publish(_ string, envs []json.RawMessage) {
	c.values = append(c.values, envs...)
}

func TestLongPollQueueGuardsAndEvents(t *testing.T) {
	s, id, board, clock := authFixture(t)
	if _, err := s.Enqueue(context.Background(), board, []byte("{\"v\":1,\"kind\":\"ack\",\"id\":\"1234567890123456\",\"ok\":true,\"rev\":1}")); !errors.Is(err, ErrBadEnvelope) {
		t.Fatalf("ack queued: %v", err)
	}
	if _, err := s.Enqueue(context.Background(), "missing", intentForPoll(t, 1)); !errors.Is(err, ErrUnknownBoard) {
		t.Fatalf("unknown board: %v", err)
	}
	for i := 1; i <= MaxQueuedPerBoard; i++ {
		if _, err := s.Enqueue(context.Background(), board, intentForPoll(t, i)); err != nil {
			t.Fatalf("at %d: %v", i, err)
		}
	}
	if _, err := s.Enqueue(context.Background(), board, intentForPoll(t, 1025)); !errors.Is(err, ErrQueueFull) {
		t.Fatalf("queue not bounded: %v", err)
	}
	recorder := &collectPollEvents{}
	s.events = recorder
	ack := json.RawMessage("{\"v\":1,\"kind\":\"ack\",\"id\":\"1234567890123456\",\"ok\":true,\"rev\":1}")
	state := json.RawMessage("{\"v\":1,\"kind\":\"state\",\"rev\":1,\"snapshot\":{}}")
	data, _ := json.Marshal(protocol.EventsRequest{Envelopes: []json.RawMessage{ack, state}})
	w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/events", data)
	if w.Code != 204 || len(w.Body.Bytes()) != 0 || len(recorder.values) != 2 {
		t.Fatalf("events = %d %s count=%d", w.Code, w.Body.String(), len(recorder.values))
	}
	verifyPollSigned(t, s, id, board, "POST", "/v1/board/events", *clock, data, w)
	for _, value := range []string{
		"{\"envelopes\":[{\"v\":1,\"kind\":\"sync\"}]}",
		"{\"envelopes\":[]}",
		"{\"envelopes\":[{\"v\":1,\"kind\":\"ack\",\"id\":\"1234567890123456\",\"ok\":true,\"rev\":1}],\"extra\":1}",
	} {
		*clock = clock.Add(time.Second)
		w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/events", []byte(value))
		if w.Code != 400 || len(recorder.values) != 2 {
			t.Fatalf("invalid events accepted: %d %s", w.Code, w.Body.String())
		}
	}
	events := make([]json.RawMessage, 33)
	for i := range events {
		events[i] = ack
	}
	large, _ := json.Marshal(protocol.EventsRequest{Envelopes: events})
	*clock = clock.Add(time.Second)
	w = pollSigned(t, s, id, board, *clock, "POST", "/v1/board/events", large)
	if w.Code != 400 || len(recorder.values) != 2 {
		t.Fatalf("33 events accepted: %d", w.Code)
	}
}
