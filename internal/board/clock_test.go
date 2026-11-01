package board

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strconv"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestClockSkewRetriesWithoutSkippingEndpoint(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	local := time.Date(2026, 10, 31, 10, 0, 0, 0, time.UTC)
	serverTime := local.Add(300 * time.Second)
	initialLocal, initialServer := local, serverTime
	var clockMu sync.Mutex
	var count atomic.Int32
	timestamps := make(chan int64, 4)
	primary := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
		value, err := strconv.ParseInt(r.Header.Get(reqsign.HeaderTime), 10, 64)
		if err != nil {
			t.Errorf("bad request time: %v", err)
		}
		timestamps <- value
		if r.URL.Query().Get("cursor") != "0" || r.URL.Query().Get("clock") != "1" || r.URL.Query().Get("n") == "" {
			t.Errorf("clock opt-in missing: %s", r.URL.RawQuery)
		}
		if count.Add(1) <= 3 {
			clockMu.Lock()
			serverMs := serverTime.UnixMilli()
			clockMu.Unlock()
			body, _ := json.Marshal(protocol.ClockSkew{Error: "clock_skew", ServerTime: serverMs})
			return http.StatusUnauthorized, body, true
		}
		return http.StatusOK, jsonPoll(t, 0), true
	})
	defer primary.Close()
	var fallbackCalls atomic.Int32
	fallback := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		fallbackCalls.Add(1)
		return 503, nil, false
	})
	defer fallback.Close()
	l := newFakePoll(t, key, primary, fallback)
	l.Now = func() time.Time {
		clockMu.Lock()
		defer clockMu.Unlock()
		return local
	}
	advance := func() {
		clockMu.Lock()
		local = local.Add(time.Second)
		serverTime = serverTime.Add(time.Second)
		clockMu.Unlock()
	}
	var offsets []time.Duration
	l.OnClock = func(d time.Duration) { offsets = append(offsets, d) }
	for i := 0; i < 3; i++ {
		if i > 0 {
			advance()
		}
		if _, err := l.Receive(context.Background()); !errors.Is(err, ErrClockAdjusted) {
			t.Fatalf("clock skew %d: %v", i, err)
		}
	}
	advance()
	if _, err := l.Receive(context.Background()); err != nil {
		t.Fatalf("clock-corrected request: %v", err)
	}
	if count.Load() != 4 || fallbackCalls.Load() != 0 {
		t.Fatalf("endpoint switched: primary=%d fallback=%d", count.Load(), fallbackCalls.Load())
	}
	if first := <-timestamps; first != initialLocal.Unix() {
		t.Fatalf("uncorrected time = %d", first)
	}
	for i := 1; i < 4; i++ {
		serverSecond := initialServer.Add(time.Duration(i) * time.Second).Unix()
		if got := <-timestamps; got < serverSecond-1 || got > serverSecond+1 {
			t.Fatalf("corrected time %d = %d; server=%d", i, got, serverSecond)
		}
	}
	if len(offsets) != 1 || offsets[0] != 300*time.Second {
		t.Fatalf("clock callback = %v", offsets)
	}
}

func TestSignedPollServerTimeAdjustsClockWithThreshold(t *testing.T) {
	key, _ := identity.Generate(time.Now())
	local := time.Date(2026, 10, 31, 10, 0, 0, 0, time.UTC)
	values := []int64{local.Add(2 * time.Second).UnixMilli(), local.Add(2400 * time.Millisecond).UnixMilli(), local.Add(4400 * time.Millisecond).UnixMilli()}
	var clockMu sync.Mutex
	var count atomic.Int32
	ts := fakeLongPollServer(t, key, func(*http.Request) (int, []byte, bool) {
		i := int(count.Add(1)) - 1
		clockMu.Lock()
		serverMs := values[i]
		clockMu.Unlock()
		return 200, []byte(fmt.Sprintf("{\"cursor\":0,\"envelopes\":[],\"serverTime\":%d}", serverMs)), true
	})
	defer ts.Close()
	l := newFakePoll(t, key, ts)
	l.Now = func() time.Time {
		clockMu.Lock()
		defer clockMu.Unlock()
		return local
	}
	var changes []time.Duration
	l.OnClock = func(d time.Duration) { changes = append(changes, d) }
	for i := range values {
		if i > 0 {
			clockMu.Lock()
			local = local.Add(time.Second)
			for j := range values {
				values[j] += time.Second.Milliseconds()
			}
			clockMu.Unlock()
		}
		if _, err := l.Receive(context.Background()); err != nil {
			t.Fatal(err)
		}
	}
	if len(changes) != 2 || changes[0] != 2*time.Second || changes[1] != 4400*time.Millisecond {
		t.Fatalf("offset changes = %v", changes)
	}
}
