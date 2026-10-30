package board

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type linkTestShell struct {
	mu        sync.Mutex
	forward   []string
	frames    []Frame
	offline   bool
	marked    int
	forgotten int
}

func (s *linkTestShell) ForwardIntent(origin string, _ json.RawMessage) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.forward = append(s.forward, origin)
	if s.offline {
		return ErrShellOffline
	}
	return nil
}

func (s *linkTestShell) Send(f Frame) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.frames = append(s.frames, f)
	return nil
}

func (s *linkTestShell) MarkPaired() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.marked++
	return nil
}

func (s *linkTestShell) ForgetPaired() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.forgotten++
	return nil
}

type linkTestCarrier struct {
	mu            sync.Mutex
	inviteValue   Invite
	inviteErr     error
	inviteCalls   chan struct{}
	sends         [][]protocol.Envelope
	sendFailures  int
	decideErrors  []error
	decideCalls   chan struct{}
	releaseErrors []error
	releaseCalls  chan struct{}
	forgetErrors  []error
	forgetCalls   chan struct{}
}

func (c *linkTestCarrier) Invite(_ context.Context) (Invite, error) {
	c.mu.Lock()
	value, err, calls := c.inviteValue, c.inviteErr, c.inviteCalls
	c.mu.Unlock()
	if calls != nil {
		calls <- struct{}{}
	}
	return value, err
}

func (c *linkTestCarrier) Receive(ctx context.Context) ([]protocol.Envelope, error) {
	<-ctx.Done()
	return nil, ctx.Err()
}

func (c *linkTestCarrier) Send(_ context.Context, batch []protocol.Envelope) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.sends = append(c.sends, append([]protocol.Envelope(nil), batch...))
	if c.sendFailures > 0 {
		c.sendFailures--
		return errors.New("offline")
	}
	return nil
}

func (c *linkTestCarrier) DecidePairing(_ context.Context, _ string, _ bool) (string, error) {
	c.mu.Lock()
	var err error
	if len(c.decideErrors) > 0 {
		err, c.decideErrors = c.decideErrors[0], c.decideErrors[1:]
	}
	c.mu.Unlock()
	if c.decideCalls != nil {
		c.decideCalls <- struct{}{}
	}
	if err != nil {
		return "", err
	}
	return "approved", nil
}

func (c *linkTestCarrier) EndLease(_ context.Context) error {
	c.mu.Lock()
	var err error
	if len(c.releaseErrors) > 0 {
		err, c.releaseErrors = c.releaseErrors[0], c.releaseErrors[1:]
	}
	c.mu.Unlock()
	if c.releaseCalls != nil {
		c.releaseCalls <- struct{}{}
	}
	return err
}

func (c *linkTestCarrier) ForgetDevices(_ context.Context) error {
	c.mu.Lock()
	var err error
	if len(c.forgetErrors) > 0 {
		err, c.forgetErrors = c.forgetErrors[0], c.forgetErrors[1:]
	}
	c.mu.Unlock()
	if c.forgetCalls != nil {
		c.forgetCalls <- struct{}{}
	}
	return err
}

func newLinkTest(s shell) *link {
	return &link{
		shell: s,
		log:   slog.New(slog.NewTextHandler(io.Discard, nil)),
		wake:  make(chan struct{}, 1),
		sleep: func(ctx context.Context, _ time.Duration) bool { return ctx.Err() == nil },
	}
}

func TestLinkTracksPhoneControl(t *testing.T) {
	s := &linkTestShell{}
	l := newLinkTest(s)
	u := &useTracker{changed: make(chan struct{}, 1)}
	l.use = u
	intent := func(kind string, args json.RawMessage) {
		t.Helper()
		l.deliver(context.Background(), []protocol.Envelope{{V: 1, Kind: protocol.KindIntent, ID: "BoardControl0001", Type: kind, Args: args}})
	}
	intent("system.controller", json.RawMessage(`{"name":"Teacher phone"}`))
	if !u.Get() {
		t.Fatal("controller name must mark board in use")
	}
	intent("system.controller", json.RawMessage(`{"name":null}`))
	if u.Get() {
		t.Fatal("null controller name must mark board available")
	}
	intent("system.controller", json.RawMessage(`{"name":"Teacher phone"}`))
	intent("lease.end", json.RawMessage(`{}`))
	if u.Get() {
		t.Fatal("forwarded lease.end must clear in-use flag")
	}
	intent("system.controller", json.RawMessage(`{"name":"Teacher phone"}`))
	l.OnShellFrame(Frame{T: "release"})
	if u.Get() {
		t.Fatal("shell release must clear in-use flag")
	}
}

func TestLinkForgetFrames(t *testing.T) {
	t.Run("before enrollment", func(t *testing.T) {
		s := &linkTestShell{}
		l := newLinkTest(s)
		l.OnShellFrame(Frame{T: "forget-devices"})
		if len(s.frames) != 1 || s.frames[0].T != "forget-error" {
			t.Fatalf("before enrollment frames = %+v", s.frames)
		}
	})
	for _, tc := range []struct {
		name string
		err  error
	}{
		{"success", nil},
		{"error", errors.New("network error")},
	} {
		t.Run(tc.name, func(t *testing.T) {
			s := &linkTestShell{}
			c := &linkTestCarrier{forgetErrors: []error{tc.err}, forgetCalls: make(chan struct{}, 2)}
			l := newLinkTest(s)
			l.carrier, l.ctx = c, context.Background()
			l.OnShellFrame(Frame{T: "forget-devices"})
			select {
			case <-c.forgetCalls:
			case <-time.After(2 * time.Second):
				t.Fatal("forget request missing")
			}
			deadline := time.Now().Add(2 * time.Second)
			for {
				s.mu.Lock()
				forgotten, frames := s.forgotten, append([]Frame(nil), s.frames...)
				s.mu.Unlock()
				if (tc.err == nil && forgotten == 1) || (tc.err != nil && len(frames) == 1) {
					if tc.err == nil && len(frames) != 0 || tc.err != nil && (forgotten != 0 || frames[0].T != "forget-error") {
						t.Fatalf("forget outcome: forgotten=%d frames=%+v", forgotten, frames)
					}
					break
				}
				if time.Now().After(deadline) {
					t.Fatalf("forget incomplete: count=%d frames=%+v", forgotten, frames)
				}
				time.Sleep(time.Millisecond)
			}
		})
	}
}

func TestLinkInviteFrames(t *testing.T) {
	t.Run("before enrollment", func(t *testing.T) {
		s := &linkTestShell{}
		l := newLinkTest(s)
		l.OnShellFrame(Frame{T: "invite-request"})
		s.mu.Lock()
		defer s.mu.Unlock()
		if len(s.frames) != 1 || s.frames[0].T != "invite-error" {
			t.Fatalf("before enrollment frames = %+v", s.frames)
		}
	})

	for _, tc := range []struct {
		name string
		err  error
		want string
	}{
		{"success", nil, "invite"},
		{"error", errors.New("offline"), "invite-error"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			s := &linkTestShell{}
			c := &linkTestCarrier{
				inviteValue: Invite{URL: "https://tahtapilot.example/e/Qm9hcmRQYWlyaW5nMDAwMQ", ExpiresAt: 1761900000},
				inviteErr:   tc.err, inviteCalls: make(chan struct{}, 2),
			}
			l := newLinkTest(s)
			l.carrier, l.ctx = c, context.Background()
			l.OnShellFrame(Frame{T: "invite-request"})
			select {
			case <-c.inviteCalls:
			case <-time.After(2 * time.Second):
				t.Fatal("invite request missing")
			}
			deadline := time.Now().Add(2 * time.Second)
			for {
				s.mu.Lock()
				frames := append([]Frame(nil), s.frames...)
				s.mu.Unlock()
				if len(frames) > 0 {
					if len(frames) != 1 || frames[0].T != tc.want ||
						(tc.err == nil && (frames[0].URL != c.inviteValue.URL ||
							frames[0].ExpiresAt != c.inviteValue.ExpiresAt)) {
						t.Fatalf("invite response = %+v", frames)
					}
					break
				}
				if time.Now().After(deadline) {
					t.Fatal("no invite response")
				}
				time.Sleep(time.Millisecond)
			}
			select {
			case <-c.inviteCalls:
				t.Fatal("invite unexpectedly retried")
			case <-time.After(20 * time.Millisecond):
			}
		})
	}

	t.Run("approved decision marks paired once", func(t *testing.T) {
		s := &linkTestShell{}
		c := &linkTestCarrier{decideCalls: make(chan struct{}, 2)}
		l := newLinkTest(s)
		l.carrier, l.ctx = c, context.Background()
		yes := true
		l.OnShellFrame(Frame{T: "decision", PairingID: "Qm9hcmRQYWlyaW5nMDAwMQ", Accept: &yes})
		select {
		case <-c.decideCalls:
		case <-time.After(2 * time.Second):
			t.Fatal("approval not delivered")
		}
		deadline := time.Now().Add(2 * time.Second)
		for {
			s.mu.Lock()
			count := s.marked
			s.mu.Unlock()
			if count == 1 {
				break
			}
			if time.Now().After(deadline) {
				t.Fatalf("mark count = %d", count)
			}
			time.Sleep(time.Millisecond)
		}
		s.mu.Lock()
		if s.marked != 1 {
			t.Fatalf("marked %d times", s.marked)
		}
		s.mu.Unlock()
	})
}

func linkTestAck(n int) protocol.Envelope {
	ok := true
	rev := int64(n)
	return protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: "abcdefghijklmnop", OK: &ok, Rev: &rev}
}

func TestLinkMaterialAckStaysLocal(t *testing.T) {
	s := &materialTestShell{}
	l := newLinkTest(s)
	m := &materialQueue{shell: s, onLocalIntent: l.trackLocalIntent}
	if err := m.notify(context.Background(), materialTestID, "ready", "", "pdf"); err != nil {
		t.Fatal(err)
	}
	s.muGot.Lock()
	if len(s.got) != 1 {
		s.muGot.Unlock()
		t.Fatalf("notifications = %d", len(s.got))
	}
	id := s.got[0].ID
	s.muGot.Unlock()
	ack := linkTestAck(1)
	ack.ID = id
	raw, _ := json.Marshal(ack)
	l.OnShellFrame(Frame{T: "out", Env: raw})
	l.mu.Lock()
	defer l.mu.Unlock()
	if len(l.out) != 0 || len(l.localIntents) != 0 {
		t.Fatalf("system.material ack leaked: pending=%d tracking=%d", len(l.out), len(l.localIntents))
	}
}

func TestLinkOriginAndShellOffline(t *testing.T) {
	if originFor(protocol.Envelope{Type: "system.approval"}) != "system" ||
		originFor(protocol.Envelope{Type: "timer.start"}) != "controller" {
		t.Fatal("intent origin rule changed")
	}
	s := &linkTestShell{offline: true}
	l := newLinkTest(s)
	rev := int64(0)
	env := protocol.Envelope{V: 1, Kind: protocol.KindIntent, ID: "abcdefghijklmnop",
		BaseRev: &rev, Type: "timer.start", Args: json.RawMessage(`{"durationMs":60000}`)}
	l.deliver(context.Background(), []protocol.Envelope{env})
	l.mu.Lock()
	defer l.mu.Unlock()
	if len(l.out) != 1 {
		t.Fatalf("offline ack count = %d, want 1", len(l.out))
	}
	ack := l.out[0].env
	if ack.Kind != protocol.KindAck || ack.ID != env.ID || ack.OK == nil || *ack.OK ||
		ack.Code != protocol.CodeShellOffline {
		t.Fatalf("offline ack = %+v", ack)
	}
}

func TestLinkSendBatchesInOrderAndRetries(t *testing.T) {
	l := newLinkTest(&linkTestShell{})
	c := &linkTestCarrier{sendFailures: 1}
	l.carrier = c
	for n := 0; n < 40; n++ {
		l.push(linkTestAck(n))
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := make(chan struct{})
	go func() { l.send(ctx); close(done) }()
	deadline := time.After(3 * time.Second)
	for {
		c.mu.Lock()
		count := len(c.sends)
		c.mu.Unlock()
		l.mu.Lock()
		left := len(l.out)
		l.mu.Unlock()
		if count >= 3 && left == 0 {
			break
		}
		select {
		case <-deadline:
			t.Fatalf("send attempts = %d, pending = %d", count, left)
		case <-time.After(2 * time.Millisecond):
		}
	}
	cancel()
	<-done
	c.mu.Lock()
	defer c.mu.Unlock()
	if len(c.sends) != 3 || len(c.sends[0]) != 32 || len(c.sends[1]) != 32 ||
		len(c.sends[2]) != 8 || c.sends[2][7].Rev == nil || *c.sends[2][7].Rev != 39 {
		t.Fatalf("send batches not retried in order: %d", len(c.sends))
	}
}

func TestLinkBatchFitsEventsBody(t *testing.T) {
	l := newLinkTest(&linkTestShell{})
	for n := 0; n < 20; n++ {
		snapshot, err := json.Marshal(map[string]string{"data": strings.Repeat("x", 7000)})
		if err != nil {
			t.Fatal(err)
		}
		rev := int64(n)
		l.push(protocol.Envelope{V: 1, Kind: protocol.KindState, Rev: &rev, Snapshot: snapshot})
	}
	l.mu.Lock()
	batch, last := nextBatch(l.out)
	l.mu.Unlock()
	body, err := json.Marshal(protocol.EventsRequest{Envelopes: func() []json.RawMessage {
		raw := make([]json.RawMessage, len(batch))
		for i, env := range batch {
			data, e := json.Marshal(env)
			if e != nil {
				t.Fatal(e)
			}
			raw[i] = data
		}
		return raw
	}()})
	if err != nil || len(batch) == 0 || len(batch) >= 20 ||
		len(body) > protocol.MaxEventsBody || last != uint64(len(batch)) {
		t.Fatalf("bad batch size = %d, last = %d, body = %d, err %v", len(batch), last, len(body), err)
	}
}

func TestLinkDropsOutputLargerThanEventsBody(t *testing.T) {
	l := newLinkTest(&linkTestShell{})
	snapshot, err := json.Marshal(map[string]string{"data": strings.Repeat("x", protocol.MaxEventsBody)})
	if err != nil {
		t.Fatal(err)
	}
	rev := int64(1)
	l.push(protocol.Envelope{V: 1, Kind: protocol.KindState, Rev: &rev, Snapshot: snapshot})
	l.push(linkTestAck(2))
	l.mu.Lock()
	batch, last := nextBatch(l.out)
	l.mu.Unlock()
	if len(batch) != 1 || batch[0].Kind != protocol.KindAck || last != 1 {
		t.Fatalf("oversized frame must not block the queue: batch = %d, last = %d", len(batch), last)
	}
}

func TestLinkOverflowDropsOldest(t *testing.T) {
	l := newLinkTest(&linkTestShell{})
	for n := 0; n < 266; n++ {
		l.push(linkTestAck(n))
	}
	l.mu.Lock()
	defer l.mu.Unlock()
	if len(l.out) != MaxPendingOut || l.out[0].seq != 11 {
		t.Fatalf("overflow = %d, oldest seq = %d", len(l.out), l.out[0].seq)
	}
}

func TestLinkDecisionRetries(t *testing.T) {
	id := "Qm9hcmRQYWlyaW5nMDAwMQ"
	accept := true
	t.Run("before enrollment", func(t *testing.T) {
		l := newLinkTest(&linkTestShell{})
		l.OnShellFrame(Frame{T: "decision", PairingID: id, Accept: &accept})
	})
	for _, tc := range []struct {
		name  string
		errs  []error
		calls int
	}{
		{"success", nil, 1},
		{"closed", []error{ErrPairingClosed}, 1},
		{"retry exhausted", []error{errors.New("temporary"), errors.New("temporary"), errors.New("temporary")}, 3},
	} {
		t.Run(tc.name, func(t *testing.T) {
			c := &linkTestCarrier{decideErrors: append([]error(nil), tc.errs...),
				decideCalls: make(chan struct{}, 4)}
			l := newLinkTest(&linkTestShell{})
			l.mu.Lock()
			l.carrier = c
			l.ctx = context.Background()
			l.mu.Unlock()
			l.OnShellFrame(Frame{T: "decision", PairingID: id, Accept: &accept})
			for i := 0; i < tc.calls; i++ {
				select {
				case <-c.decideCalls:
				case <-time.After(2 * time.Second):
					t.Fatalf("decision calls = %d, want %d", i, tc.calls)
				}
			}
			select {
			case <-c.decideCalls:
				t.Fatal("unexpected decision retry")
			case <-time.After(20 * time.Millisecond):
			}
		})
	}
	l := newLinkTest(&linkTestShell{})
	raw, _ := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindIntent, ID: "abcdefghijklmnop"})
	l.OnShellFrame(Frame{T: "out", Env: raw})
	l.mu.Lock()
	defer l.mu.Unlock()
	if len(l.out) != 0 {
		t.Fatal("intent from shell entered outbound queue")
	}
}

func TestLinkReleaseRetries(t *testing.T) {
	t.Run("before enrollment", func(t *testing.T) {
		l := newLinkTest(&linkTestShell{})
		l.OnShellFrame(Frame{T: "release"})
	})
	for _, tc := range []struct {
		name  string
		errs  []error
		calls int
	}{
		{"success", nil, 1},
		{"retry exhausted", []error{errors.New("temporary"), errors.New("temporary"), errors.New("temporary")}, 3},
	} {
		t.Run(tc.name, func(t *testing.T) {
			c := &linkTestCarrier{
				releaseErrors: append([]error(nil), tc.errs...),
				releaseCalls:  make(chan struct{}, 4),
			}
			l := newLinkTest(&linkTestShell{})
			l.mu.Lock()
			l.carrier = c
			l.ctx = context.Background()
			l.mu.Unlock()
			l.OnShellFrame(Frame{T: "release"})
			for i := 0; i < tc.calls; i++ {
				select {
				case <-c.releaseCalls:
				case <-time.After(2 * time.Second):
					t.Fatalf("release calls = %d, want %d", i, tc.calls)
				}
			}
			select {
			case <-c.releaseCalls:
				t.Fatal("unexpected extra release retry")
			case <-time.After(20 * time.Millisecond):
			}
		})
	}
}
