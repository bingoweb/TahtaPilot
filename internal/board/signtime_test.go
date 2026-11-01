package board

import (
	"context"
	"errors"
	"sync/atomic"
	"testing"
	"time"
)

func TestSignTimeSamePathUsesDifferentSeconds(t *testing.T) {
	var second atomic.Int64
	second.Store(time.Now().Add(10 * time.Second).Truncate(time.Second).Unix())
	l := &LongPoll{Now: func() time.Time { return time.Unix(second.Load(), 0) }}
	first, err := l.signTime(context.Background(), "GET", "/v1/board/material/example")
	if err != nil {
		t.Fatal(err)
	}

	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	type result struct {
		at  time.Time
		err error
	}
	done := make(chan result, 1)
	go func() {
		at, err := l.signTime(ctx, "GET", "/v1/board/material/example")
		done <- result{at, err}
	}()
	select {
	case got := <-done:
		t.Fatalf("second signature did not wait: %+v", got)
	case <-time.After(50 * time.Millisecond):
	}
	second.Add(1)
	select {
	case got := <-done:
		if got.err != nil || got.at.Unix() != first.Unix()+1 {
			t.Fatalf("second signature = %v, %v; first = %v", got.at, got.err, first)
		}
	case <-ctx.Done():
		t.Fatalf("same-path signature did not advance: %v", ctx.Err())
	}
}

func TestSignTimeDifferentPathsDoNotWait(t *testing.T) {
	now := time.Now().Truncate(time.Second)
	l := &LongPoll{Now: func() time.Time { return now }}
	ctx, cancel := context.WithTimeout(context.Background(), 250*time.Millisecond)
	defer cancel()
	for _, route := range []struct{ method, path string }{
		{"GET", "/v1/board/material/one"},
		{"GET", "/v1/board/material/two"},
		{"POST", "/v1/board/material/one"},
	} {
		at, err := l.signTime(ctx, route.method, route.path)
		if err != nil || at.Unix() != now.Unix() {
			t.Fatalf("%s %s: time = %v, err = %v", route.method, route.path, at, err)
		}
	}
}

func TestSignTimeCancelledContextReturnsError(t *testing.T) {
	now := time.Now().Truncate(time.Second)
	l := &LongPoll{Now: func() time.Time { return now }}
	if _, err := l.signTime(context.Background(), "GET", "/v1/board/invite"); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	if _, err := l.signTime(ctx, "GET", "/v1/board/invite"); !errors.Is(err, context.Canceled) {
		t.Fatalf("cancelled signature = %v, want context.Canceled", err)
	}
}

func TestSignTimeFastBoardClockDoesNotSpin(t *testing.T) {
	if until := time.Until(time.Now().Truncate(time.Second).Add(time.Second)); until < 500*time.Millisecond {
		time.Sleep(until)
	}
	var calls atomic.Int32
	l := &LongPoll{
		offset: -10 * time.Minute,
		Now: func() time.Time {
			calls.Add(1)
			return time.Now()
		},
	}
	const path = "/v1/board/material/example"
	first, err := l.signTime(context.Background(), "GET", path)
	if err != nil {
		t.Fatal(err)
	}
	before := calls.Load()
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	second, err := l.signTime(ctx, "GET", path)
	if err != nil {
		t.Fatal(err)
	}
	if second.Unix() <= first.Unix() {
		t.Fatalf("second signature did not advance: first=%v second=%v", first, second)
	}
	if got := calls.Load() - before; got > 5 {
		t.Fatalf("fast board clock spun while signing: %d clock reads", got)
	}
}
