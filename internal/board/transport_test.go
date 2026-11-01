package board

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func fakeLongPollServer(t *testing.T, sign *identity.Identity, handler func(*http.Request) (int, []byte, bool)) *httptest.Server {
	t.Helper()
	return httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/healthz" {
			w.Header().Set("Content-Type", "application/json")
			_, _ = io.WriteString(w, "{\"ok\":true,\"product\":\"tahtapilot\"}")
			return
		}
		code, data, valid := handler(r)
		if valid {
			sig := ed25519.Sign(sign.Private, protocol.ResponseCanonical(r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderBoard), r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig), code, data))
			w.Header().Set(protocol.HeaderServerSig, base64.RawURLEncoding.EncodeToString(sig))
		}
		w.WriteHeader(code)
		_, _ = w.Write(data)
	}))
}

func newFakePoll(t *testing.T, key *identity.Identity, servers ...*httptest.Server) *LongPoll {
	t.Helper()
	id, err := identity.Generate(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	urls := make([]*url.URL, len(servers))
	for i, s := range servers {
		urls[i], err = url.Parse(s.URL)
		if err != nil {
			t.Fatal(err)
		}
	}
	return &LongPoll{
		Endpoints: NewEndpointSelector(urls, nil),
		Identity:  id, BoardID: "board-id", ServerKey: key.Public,
		StateDir: t.TempDir(),
	}
}

func testPollIntent() protocol.Envelope {
	rev := int64(0)
	return protocol.Envelope{V: 1, Kind: protocol.KindIntent, ID: "1234567890123456",
		Type: "scene.idle", BaseRev: &rev, Args: json.RawMessage("{}")}
}

func jsonPoll(t *testing.T, cursor int64, envs ...protocol.Envelope) []byte {
	t.Helper()
	raw := make([]json.RawMessage, len(envs))
	for i, env := range envs {
		data, err := json.Marshal(env)
		if err != nil {
			t.Fatal(err)
		}
		raw[i] = data
	}
	data, err := json.Marshal(protocol.PollResponse{Cursor: cursor, Envelopes: raw})
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func TestPollAcceptsUpdateField(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	ts := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		return 200, []byte(`{"cursor":0,"envelopes":[],"update":777}`), true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	path := filepath.Join(t.TempDir(), "update-now")
	l.Signal = newUpdateSignalWriter(path, slog.New(slog.NewTextHandler(io.Discard, nil)))
	if messages, err := l.Receive(context.Background()); err != nil || len(messages) != 0 {
		t.Fatalf("signed update poll failed: %v, messages=%v", err, messages)
	}
	b, err := os.ReadFile(path)
	if err != nil || string(b) != "777" {
		t.Fatalf("update file = %q, err=%v", b, err)
	}
}

func TestLongPollCursorPersistsBeforeNextReceive(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var requests atomic.Int32
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		requests.Add(1)
		if r.Header.Get(reqsign.HeaderBoard) != "board-id" || r.Header.Get(reqsign.HeaderSig) == "" {
			t.Error("request was not signed")
		}
		if requests.Load() == 1 {
			if r.URL.Query().Get("cursor") != "0" || r.URL.Query().Get("clock") != "1" || r.URL.Query().Get("n") == "" {
				t.Errorf("first cursor = %s", r.URL.RawQuery)
			}
			return 200, jsonPoll(t, 1, testPollIntent()), true
		}
		if r.URL.Query().Get("cursor") != "1" || r.URL.Query().Get("clock") != "1" || r.URL.Query().Get("n") == "" {
			t.Errorf("next cursor = %s", r.URL.RawQuery)
		}
		return 200, jsonPoll(t, 1), true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	envs, err := l.Receive(context.Background())
	if err != nil || len(envs) != 1 || envs[0].ID != "1234567890123456" {
		t.Fatalf("first receive %v %v", envs, err)
	}
	if _, err := os.Stat(filepath.Join(l.StateDir, "poll_cursor.json")); !errors.Is(err, os.ErrNotExist) {
		t.Fatal("cursor persisted before delivery")
	}
	if _, err := l.Receive(context.Background()); err != nil {
		t.Fatal(err)
	}
	raw, err := os.ReadFile(filepath.Join(l.StateDir, "poll_cursor.json"))
	if err != nil || string(raw) != "{\"cursor\":1}\n" {
		t.Fatalf("persisted cursor = %q, %v", raw, err)
	}
}

func TestLongPollRejectsUntrustedServerResponses(t *testing.T) {
	for _, mode := range []string{"unsigned", "wrong-key", "modified"} {
		t.Run(mode, func(t *testing.T) {
			key, _ := identity.Generate(time.Now())
			wrong, _ := identity.Generate(time.Now())
			ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
				data := jsonPoll(t, 1, testPollIntent())
				if mode == "unsigned" {
					return 200, data, false
				}
				return 200, data, true
			})
			if mode == "modified" {
				ts.Close()
				ts = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
					if r.URL.Path == "/healthz" {
						_, _ = io.WriteString(w, "{\"ok\":true,\"product\":\"tahtapilot\"}")
						return
					}
					data := jsonPoll(t, 1, testPollIntent())
					sig := ed25519.Sign(key.Private, protocol.ResponseCanonical(r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderBoard), r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig), 200, data))
					w.Header().Set(protocol.HeaderServerSig, base64.RawURLEncoding.EncodeToString(sig))
					data[len(data)-1] ^= 1
					_, _ = w.Write(data)
				}))
			}
			defer ts.Close()
			l := newFakePoll(t, key, ts)
			if mode == "wrong-key" {
				l.ServerKey = wrong.Public
				// A response from the configured signer must be rejected by the wrong anchor.
			}
			_, err := l.Receive(context.Background())
			if !errors.Is(err, ErrServerSignature) {
				t.Fatalf("%s accepted: %v", mode, err)
			}
			if l.cursor != 0 {
				t.Fatalf("cursor advanced: %d", l.cursor)
			}
		})
	}
}

func TestLongPollCursorAheadResetsImmediately(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var count atomic.Int32
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		if count.Add(1) == 1 {
			return 200, jsonPoll(t, 1, testPollIntent()), true
		}
		return 409, []byte("{\"error\":\"cursor_ahead\",\"cursor\":0}"), true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	if _, err := l.Receive(context.Background()); err != nil {
		t.Fatal(err)
	}
	if _, err := l.Receive(context.Background()); err != nil {
		t.Fatal(err)
	}
	raw, err := os.ReadFile(filepath.Join(l.StateDir, "poll_cursor.json"))
	if err != nil || string(raw) != "{\"cursor\":0}\n" || l.cursor != 0 {
		t.Fatalf("ahead not reset: %q %v %d", raw, err, l.cursor)
	}
}

func TestLongPollSwitchesAfterThree503s(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	bad := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		return 503, []byte("<html>Blocked</html>"), false
	})
	defer bad.Close()
	good := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		return 200, jsonPoll(t, 1, testPollIntent()), true
	})
	defer good.Close()
	l := newFakePoll(t, key, bad, good)
	for i := 0; i < 3; i++ {
		if _, err := l.Receive(context.Background()); !errors.Is(err, ErrPollStatus) {
			t.Fatalf("attempt %d: %v", i, err)
		}
	}
	if l.Endpoints.Current() == nil || l.Endpoints.Current().String() != good.URL {
		t.Fatal("fallback was not selected")
	}
	envs, err := l.Receive(context.Background())
	if err != nil || len(envs) != 1 {
		t.Fatalf("fallback = %v %v", envs, err)
	}
}

func TestLongPollBadCursorWarningOnce(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	ts := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		return 200, jsonPoll(t, 0), true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	if err := os.WriteFile(filepath.Join(l.StateDir, "poll_cursor.json"), []byte("not-json"), 0o600); err != nil {
		t.Fatal(err)
	}
	var logs bytes.Buffer
	l.Log = slog.New(slog.NewTextHandler(&logs, nil))
	for range 2 {
		if _, err := l.Receive(context.Background()); err != nil {
			t.Fatal(err)
		}
	}
	if strings.Count(logs.String(), "poll cursor reset") != 1 {
		t.Fatalf("warnings: %q", logs.String())
	}
}

func TestLongPollRetryDelay(t *testing.T) {
	for i, secs := range []float64{1, 2, 4, 8, 16, 30, 30} {
		for _, sample := range []float64{0, 0.5, 1} {
			want := time.Duration(secs * (0.8 + 0.4*sample) * float64(time.Second))
			got := PollRetryDelay(i, sample)
			if got != want {
				t.Fatalf("attempt %d jitter %v: got %s want %s", i, sample, got, want)
			}
		}
	}
}

func TestLongPollSendSigns204AndBoundsCount(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var calls atomic.Int32
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		calls.Add(1)
		if r.Method != "POST" || r.URL.Path != "/v1/board/events" {
			t.Errorf("unexpected send route: %s %s", r.Method, r.URL.Path)
		}
		return 204, nil, true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	rev := int64(1)
	ok := true
	ack := protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: "1234567890123456", OK: &ok, Rev: &rev}
	if err := l.Send(context.Background(), []protocol.Envelope{ack}); err != nil {
		t.Fatal(err)
	}
	before := calls.Load()
	oversize := make([]protocol.Envelope, 33)
	for i := range oversize {
		oversize[i] = ack
	}
	if err := l.Send(context.Background(), oversize); !errors.Is(err, ErrTooManyEvents) {
		t.Fatalf("oversized batch: %v", err)
	}
	if calls.Load() != before {
		t.Fatal("oversized batch sent to server")
	}
}

// Audit 2026-10-28 D5: a held long-poll must not delay acks/state.
func TestLongPollSendDoesNotWaitForHeldPoll(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	release := make(chan struct{})
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		if r.URL.Path == "/v1/board/poll" {
			<-release
			return 200, []byte("{\"cursor\":0,\"envelopes\":[]}"), true
		}
		return 204, nil, true
	})
	defer ts.Close()
	defer close(release)
	l := newFakePoll(t, key, ts)
	if _, err := l.Endpoints.Select(context.Background()); err != nil {
		t.Fatal(err)
	}
	go func() { _, _ = l.Receive(context.Background()) }()
	time.Sleep(100 * time.Millisecond)
	start := time.Now()
	if err := l.Send(context.Background(), []protocol.Envelope{testPollIntent()}); err != nil {
		t.Fatal(err)
	}
	if took := time.Since(start); took > time.Second {
		t.Fatalf("Send waited for the held poll: %s", took)
	}
}

// Audit 2026-10-28 D6: a response signed for another board or request is rejected.
func TestLongPollRejectsResponseForAnotherRequest(t *testing.T) {
	for _, mode := range []string{"other-board", "other-request-sig"} {
		t.Run(mode, func(t *testing.T) {
			key, _ := identity.Generate(time.Now())
			ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Path == "/healthz" {
					_, _ = io.WriteString(w, "{\"ok\":true,\"product\":\"tahtapilot\"}")
					return
				}
				board, reqSig := r.Header.Get(reqsign.HeaderBoard), r.Header.Get(reqsign.HeaderSig)
				if mode == "other-board" {
					board = "other-board-id"
				} else {
					reqSig = "AAAA" + reqSig[4:]
				}
				data := jsonPoll(t, 1, testPollIntent())
				canon := protocol.ResponseCanonical(r.Method, r.URL.RequestURI(), board, r.Header.Get(reqsign.HeaderTime), reqSig, 200, data)
				w.Header().Set(protocol.HeaderServerSig, base64.RawURLEncoding.EncodeToString(ed25519.Sign(key.Private, canon)))
				_, _ = w.Write(data)
			}))
			defer ts.Close()
			l := newFakePoll(t, key, ts)
			if _, err := l.Receive(context.Background()); !errors.Is(err, ErrServerSignature) {
				t.Fatalf("%s accepted: %v", mode, err)
			}
			if l.cursor != 0 {
				t.Fatalf("cursor advanced: %d", l.cursor)
			}
		})
	}
}

func TestSameSecondRequestsDoNotWait(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var signatures []string
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		signatures = append(signatures, r.Header.Get(reqsign.HeaderSig))
		if r.Method == "GET" {
			return 200, jsonPoll(t, 0), true
		}
		return 204, nil, true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	l.Now = func() time.Time { return time.Unix(1700000000, 0) }
	ctx, cancel := context.WithTimeout(context.Background(), 500*time.Millisecond)
	defer cancel()
	for i := 0; i < 2; i++ {
		if _, err := l.Receive(ctx); err != nil {
			t.Fatal(err)
		}
	}
	for i := 0; i < 2; i++ {
		if err := l.Send(ctx, []protocol.Envelope{testPollIntent()}); err != nil {
			t.Fatal(err)
		}
	}
	if len(signatures) != 4 || signatures[0] == signatures[1] || signatures[2] == signatures[3] {
		t.Fatalf("signatures: %v", signatures)
	}
}

func TestClockRollbackNoDuplicateSignature(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var signatures []string
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		signatures = append(signatures, r.Header.Get(reqsign.HeaderSig))
		return 204, nil, true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	second := int64(100)
	l.Now = func() time.Time { return time.Unix(second, 0) }
	for _, second = range []int64{100, 103, 100} {
		if err := l.Send(context.Background(), []protocol.Envelope{testPollIntent()}); err != nil {
			t.Fatal(err)
		}
	}
	if len(signatures) != 3 || signatures[0] == signatures[2] {
		t.Fatalf("signatures: %v", signatures)
	}
}

func TestSignedURIEqualsRequestURI(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	var l *LongPoll
	seen := map[string]bool{}
	ts := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Error(err)
		}
		if err := reqsign.Verify(l.Identity.Public, r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig), body, time.Now()); err != nil {
			t.Errorf("%s: %v", r.URL.RequestURI(), err)
		}
		if r.URL.Query().Get("n") == "" {
			t.Errorf("nonce missing: %s", r.URL.RequestURI())
		}
		seen[r.URL.Path] = true
		switch r.URL.Path {
		case "/v1/board/poll":
			return 200, jsonPoll(t, 0), true
		case "/v1/board/material/abcdefghijklmnopqrstuv":
			return 200, []byte("x"), false
		default:
			return 204, nil, true
		}
	})
	defer ts.Close()
	l = newFakePoll(t, key, ts)
	ctx := context.Background()
	if _, err := l.Receive(ctx); err != nil {
		t.Fatal(err)
	}
	if err := l.Send(ctx, []protocol.Envelope{testPollIntent()}); err != nil {
		t.Fatal(err)
	}
	m := materialQueue{transport: l}
	if err := m.receiveMaterial(ctx, materialNotice{MaterialID: "abcdefghijklmnopqrstuv", Size: 1}, filepath.Join(t.TempDir(), "part"), 0); err != nil {
		t.Fatal(err)
	}
	if err := l.Report(ctx, selftestReport{}); err != nil {
		t.Fatal(err)
	}
	if len(seen) != 4 {
		t.Fatalf("paths: %v", seen)
	}
}
