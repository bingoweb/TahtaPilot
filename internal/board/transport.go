package board

import (
	"context"
	"errors"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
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

// LongPoll is the baseline transport: GET /v1/board/poll + POST /v1/board/events,
// every request signed with internal/reqsign.
//
// TODO(faz-1): implement. Requirements:
//   - sign every request (docs/SECURITY.md §3), verify server response signature (ADR 0006 §3)
//   - keep a cursor; never drop an envelope on reconnect
//   - on error, ask EndpointSelector for a new endpoint with backoff (1s..30s, jitter)
type LongPoll struct {
	Endpoints *EndpointSelector
}

func (l *LongPoll) Name() string { return "long-poll" }

func (l *LongPoll) Receive(context.Context) ([]protocol.Envelope, error) {
	return nil, ErrNotImplemented
}

func (l *LongPoll) Send(context.Context, []protocol.Envelope) error {
	return ErrNotImplemented
}
