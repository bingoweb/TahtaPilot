package board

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
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

// Transport moves envelopes between the board daemon and the server.
// ADR 0004: long-poll is the baseline; WSS is an optional accelerator added
// only after field measurement. Every transport implements this interface and
// nothing outside internal/board knows which one is active.
type Transport interface {
	// Name is a short label for logs and the phone's connection indicator.
	Name() string
	// Receive blocks until the server has envelopes for this board, the hold
	// period ends (returns nil, nil) or ctx is cancelled.
	Receive(ctx context.Context) ([]protocol.Envelope, error)
	// Send delivers acks and state envelopes produced by the Sahne shell.
	Send(ctx context.Context, envs []protocol.Envelope) error
}

// ErrNotImplemented marks skeleton code that belongs to a later phase.
var ErrNotImplemented = errors.New("not implemented in this phase")

// PollRequestTimeout covers the longest server hold (TP_POLL_HOLD ≤ 110 s) plus transfer.
const PollRequestTimeout = 130 * time.Second

var (
	ErrServerSignature = errors.New("server response signature invalid")
	ErrPollStatus      = errors.New("unexpected server status")
	ErrTooManyEvents   = errors.New("too many events in one request")
	ErrClockAdjusted   = errors.New("board clock adjusted from server")
)

type LongPoll struct {
	Endpoints     *EndpointSelector
	Identity      *identity.Identity
	BoardID       string
	ServerKey     ed25519.PublicKey
	StateDir      string
	Client        *http.Client
	Now           func() time.Time
	Log           *slog.Logger
	Signal        *updateSignalWriter
	OnPollSuccess func()
	OnClock       func(offset time.Duration)
	OnSelftest    func(int64)

	recv       sync.Mutex // serialises Receive; Send never takes it
	mu         sync.Mutex // guards the fields below; never held during a network request
	signMu     sync.Mutex
	lastSigned map[string]int64
	loaded     bool
	cursor     int64
	persisted  int64
	failures   int
	offset     time.Duration
	clockKnown bool
}

func (l *LongPoll) Name() string { return "long-poll" }

func (l *LongPoll) baseNow() time.Time {
	if l.Now != nil {
		return l.Now()
	}
	return time.Now()
}

func (l *LongPoll) now() time.Time {
	local := l.baseNow()
	l.mu.Lock()
	offset := l.offset
	l.mu.Unlock()
	return local.Add(offset)
}

func (l *LongPoll) signTime(ctx context.Context, method, path string) (time.Time, error) {
	if err := ctx.Err(); err != nil {
		return time.Time{}, err
	}
	key := method + " " + path
	l.signMu.Lock()
	if l.lastSigned == nil {
		l.lastSigned = make(map[string]int64)
	}
	t := l.now()
	for t.Unix() <= l.lastSigned[key] {
		last := l.lastSigned[key]
		l.signMu.Unlock()
		wait := min(max(time.Unix(last+1, 0).Sub(t), time.Millisecond), time.Second)
		timer := time.NewTimer(wait)
		select {
		case <-ctx.Done():
			timer.Stop()
			return time.Time{}, ctx.Err()
		case <-timer.C:
		}
		l.signMu.Lock()
		t = l.now()
	}
	l.lastSigned[key] = t.Unix()
	l.signMu.Unlock()
	return t, nil
}

func (l *LongPoll) ClockOffset() (time.Duration, bool) {
	l.mu.Lock()
	defer l.mu.Unlock()
	return l.offset, l.clockKnown
}

func (l *LongPoll) adjustClock(serverMs int64, local time.Time) {
	if serverMs <= 0 {
		return
	}
	next := time.UnixMilli(serverMs).Sub(local)
	l.mu.Lock()
	old, known := l.offset, l.clockKnown
	l.offset, l.clockKnown = next, true
	l.mu.Unlock()
	if l.OnClock != nil && (!known || next-old >= time.Second || old-next >= time.Second) {
		l.OnClock(next)
	}
}

func (l *LongPoll) logger() *slog.Logger {
	if l.Log != nil {
		return l.Log
	}
	return slog.Default()
}

func (l *LongPoll) httpClient() *http.Client {
	c := http.Client{Timeout: PollRequestTimeout}
	if l.Client != nil {
		c = *l.Client
	}
	c.CheckRedirect = func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }
	return &c
}

func (l *LongPoll) cursorFile() string {
	return filepath.Join(l.StateDir, "poll_cursor.json")
}

func (l *LongPoll) loadCursor() error {
	if l.loaded {
		return nil
	}
	data, err := os.ReadFile(l.cursorFile())
	if errors.Is(err, os.ErrNotExist) {
		l.loaded = true
		return nil
	}
	if err != nil {
		return err
	}
	var value struct{ Cursor int64 }
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&value); err != nil || dec.Decode(new(any)) != io.EOF ||
		value.Cursor < 0 || value.Cursor > protocol.MaxCursor {
		l.logger().Warn("poll cursor reset")
		value.Cursor = 0
	}
	l.cursor, l.persisted, l.loaded = value.Cursor, value.Cursor, true
	return nil
}

func (l *LongPoll) saveCursor() error {
	data := []byte(fmt.Sprintf("{\"cursor\":%d}\n", l.cursor))
	if err := identity.WriteFileAtomic(l.cursorFile(), data, 0o600); err != nil {
		return err
	}
	l.persisted = l.cursor
	return nil
}

func (l *LongPoll) endpoint(ctx context.Context) (*url.URL, error) {
	if u := l.Endpoints.Current(); u != nil {
		return u, nil
	}
	return l.Endpoints.Select(ctx)
}

func (l *LongPoll) failed(ctx context.Context, u *url.URL, err error) error {
	l.mu.Lock()
	l.failures++
	skip := l.failures >= 3
	if skip {
		l.failures = 0
	}
	l.mu.Unlock()
	if skip {
		if _, skipErr := l.Endpoints.Skip(ctx, u); skipErr != nil {
			return errors.Join(err, skipErr)
		}
	}
	return err
}

func (l *LongPoll) succeeded() {
	l.mu.Lock()
	l.failures = 0
	l.mu.Unlock()
}

func (l *LongPoll) verifySignature(res *http.Response, method, path, requestTime, requestSig string, data []byte) error {
	headers := res.Header.Values(protocol.HeaderServerSig)
	if len(headers) != 1 {
		return ErrServerSignature
	}
	sig, err := base64.RawURLEncoding.DecodeString(headers[0])
	canon := protocol.ResponseCanonical(method, path, l.BoardID, requestTime, requestSig, res.StatusCode, data)
	if err != nil || len(sig) != ed25519.SignatureSize || !ed25519.Verify(l.ServerKey, canon, sig) {
		return ErrServerSignature
	}
	return nil
}

func (l *LongPoll) receiveClockSkew(res *http.Response, method, path, when, sig string) bool {
	data, err := io.ReadAll(io.LimitReader(res.Body, 1024))
	if err != nil || len(data) >= 1024 ||
		l.verifySignature(res, method, path, when, sig, data) != nil {
		return false
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	var answer protocol.ClockSkew
	if err := dec.Decode(&answer); err != nil || dec.Decode(new(any)) != io.EOF ||
		answer.Error != "clock_skew" || answer.ServerTime <= 0 {
		return false
	}
	l.adjustClock(answer.ServerTime, l.baseNow())
	l.succeeded()
	return true
}

func (l *LongPoll) Receive(ctx context.Context) ([]protocol.Envelope, error) {
	l.recv.Lock()
	defer l.recv.Unlock()

	l.mu.Lock()
	err := l.loadCursor()
	if err == nil && l.cursor != l.persisted {
		err = l.saveCursor()
	}
	cursor := l.cursor
	l.mu.Unlock()
	if err != nil {
		return nil, err
	}
	u, err := l.endpoint(ctx)
	if err != nil {
		return nil, err
	}
	path := "/v1/board/poll?cursor=" + strconv.FormatInt(cursor, 10) + "&clock=1"
	target, err := endpointRequestURL(u, "/v1/board/poll")
	if err != nil {
		return nil, l.failed(ctx, u, err)
	}
	req, err := http.NewRequestWithContext(ctx, "GET", target+"?cursor="+strconv.FormatInt(cursor, 10)+"&clock=1", nil)
	if err != nil {
		return nil, l.failed(ctx, u, err)
	}
	t, err := l.signTime(ctx, "GET", path)
	if err != nil {
		return nil, err
	}
	when, sig := reqsign.Sign(l.Identity.Private, "GET", path, t, nil)
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return nil, l.failed(ctx, u, err)
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusUnauthorized && l.receiveClockSkew(res, "GET", path, when, sig) {
		return nil, ErrClockAdjusted
	}
	if res.StatusCode != http.StatusOK && res.StatusCode != http.StatusConflict {
		return nil, l.failed(ctx, u, fmt.Errorf("%w (HTTP %d)", ErrPollStatus, res.StatusCode))
	}
	data, err := io.ReadAll(io.LimitReader(res.Body, protocol.MaxPollBody+1))
	if err != nil || len(data) > protocol.MaxPollBody {
		return nil, l.failed(ctx, u, fmt.Errorf("%w: response body", ErrPollStatus))
	}
	if err := l.verifySignature(res, "GET", path, when, sig, data); err != nil {
		return nil, l.failed(ctx, u, err)
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if res.StatusCode == http.StatusConflict {
		var ahead protocol.CursorAhead
		if err := dec.Decode(&ahead); err != nil || dec.Decode(new(any)) != io.EOF ||
			ahead.Error != "cursor_ahead" || ahead.Cursor < 0 || ahead.Cursor > protocol.MaxCursor {
			return nil, l.failed(ctx, u, ErrPollStatus)
		}
		l.mu.Lock()
		l.cursor = 0
		err := l.saveCursor()
		l.mu.Unlock()
		if err != nil {
			return nil, err
		}
		l.logger().Warn("poll cursor reset")
		l.succeeded()
		return nil, nil
	}
	var response protocol.PollResponse
	if err := dec.Decode(&response); err != nil || dec.Decode(new(any)) != io.EOF ||
		len(response.Envelopes) > protocol.MaxPollEnvelopes || response.Cursor < cursor || response.Update < 0 ||
		response.Cursor > protocol.MaxCursor ||
		(len(response.Envelopes) > 0 && response.Cursor == cursor) {
		return nil, l.failed(ctx, u, ErrPollStatus)
	}
	if response.ServerTime > 0 {
		l.adjustClock(response.ServerTime, l.baseNow())
	}
	if response.Update != 0 {
		l.Signal.Notify(response.Update)
	}
	if response.Selftest > 0 && l.OnSelftest != nil {
		l.OnSelftest(response.Selftest)
	}
	if l.OnPollSuccess != nil {
		l.OnPollSuccess()
	}
	envs := make([]protocol.Envelope, 0, len(response.Envelopes))
	for i, raw := range response.Envelopes {
		env, err := protocol.Decode(raw)
		if err != nil {
			l.logger().Warn("invalid poll envelope", "index", i+1)
			continue
		}
		envs = append(envs, *env)
	}
	l.mu.Lock()
	l.cursor = response.Cursor
	l.failures = 0
	l.mu.Unlock()
	if len(envs) == 0 {
		return nil, nil
	}
	return envs, nil
}

func (l *LongPoll) Send(ctx context.Context, envs []protocol.Envelope) error {
	if len(envs) < 1 || len(envs) > protocol.MaxEventEnvelopes {
		return ErrTooManyEvents
	}
	raw := make([]json.RawMessage, len(envs))
	for i, env := range envs {
		data, err := json.Marshal(env)
		if err != nil {
			return err
		}
		raw[i] = data
	}
	body, err := json.Marshal(protocol.EventsRequest{Envelopes: raw})
	if err != nil {
		return err
	}
	if len(body) > protocol.MaxEventsBody {
		return ErrTooManyEvents
	}
	u, err := l.endpoint(ctx)
	if err != nil {
		return err
	}
	const path = "/v1/board/events"
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	req, err := http.NewRequestWithContext(ctx, "POST", target, bytes.NewReader(body))
	if err != nil {
		return l.failed(ctx, u, err)
	}
	t, err := l.signTime(ctx, "POST", path)
	if err != nil {
		return err
	}
	when, sig := reqsign.Sign(l.Identity.Private, "POST", path, t, body)
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusUnauthorized && l.receiveClockSkew(res, "POST", path, when, sig) {
		return ErrClockAdjusted
	}
	if res.StatusCode != http.StatusNoContent {
		return l.failed(ctx, u, fmt.Errorf("%w (HTTP %d)", ErrPollStatus, res.StatusCode))
	}
	data, err := io.ReadAll(io.LimitReader(res.Body, protocol.MaxEventsBody+1))
	if err != nil || len(data) != 0 {
		return l.failed(ctx, u, ErrPollStatus)
	}
	if err := l.verifySignature(res, "POST", path, when, sig, nil); err != nil {
		return l.failed(ctx, u, err)
	}
	l.succeeded()
	return nil
}

func PollRetryDelay(attempt int, sample float64) time.Duration {
	base := time.Second
	for i := 0; i < attempt && base < 30*time.Second; i++ {
		base = min(2*base, 30*time.Second)
	}
	return time.Duration(float64(base) * (0.8 + 0.4*sample))
}
