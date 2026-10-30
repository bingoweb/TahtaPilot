package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"sync"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// MaxQueuedPerBoard bounds undelivered envelopes per board.
const MaxQueuedPerBoard = 1024

var (
	ErrUnknownBoard = errors.New("unknown board")
	ErrQueueFull    = errors.New("board queue full")
	ErrBadEnvelope  = errors.New("envelope not allowed in board queue")
)

// pollHub wakes long-polls when a board's queue grows. Waiting never holds a
// database connection (SetMaxOpenConns(1), audit B-4).
type pollHub struct {
	mu      sync.Mutex
	waiters map[string]chan struct{}
}

func (h *pollHub) wait(board string) <-chan struct{} {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.waiters == nil {
		h.waiters = make(map[string]chan struct{})
	}
	ch, ok := h.waiters[board]
	if !ok {
		ch = make(chan struct{})
		h.waiters[board] = ch
	}
	return ch

}

func (h *pollHub) notify(board string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if ch, ok := h.waiters[board]; ok {
		close(ch)
		delete(h.waiters, board)
	}
}

// notifyAll wakes every pending board poll after a signed release arrives.
func (h *pollHub) notifyAll() {
	h.mu.Lock()
	defer h.mu.Unlock()
	for board, ch := range h.waiters {
		close(ch)
		delete(h.waiters, board)
	}
}

// eventSink receives ack/state envelopes from boards. Adım 1.10 replaces the
// discard sink with the controller fan-out.
type eventSink interface {
	Publish(boardID string, envs []json.RawMessage)
}

type discardEvents struct{}

func (discardEvents) Publish(string, []json.RawMessage) {}

// Enqueue appends an intent or sync envelope to a board's queue and wakes its long-poll.
func (s *Server) Enqueue(ctx context.Context, boardID string, env []byte) (int64, error) {
	decoded, err := protocol.Decode(env)
	if err != nil || (decoded.Kind != protocol.KindIntent && decoded.Kind != protocol.KindSync) {
		return 0, ErrBadEnvelope
	}
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback() }()
	var pending int
	if err := tx.QueryRowContext(ctx, "SELECT COUNT(*) FROM queue WHERE board_id = ?", boardID).Scan(&pending); err != nil {
		return 0, err
	}
	if pending >= MaxQueuedPerBoard {
		return 0, ErrQueueFull
	}
	var seq int64
	err = tx.QueryRowContext(ctx, "UPDATE boards SET queue_seq = queue_seq + 1 WHERE id = ? RETURNING queue_seq", boardID).Scan(&seq)
	if errors.Is(err, sql.ErrNoRows) {
		return 0, ErrUnknownBoard
	}
	if err != nil {
		return 0, err
	}
	if _, err := tx.ExecContext(ctx, "INSERT INTO queue (board_id, seq, envelope, created_at) VALUES (?, ?, ?, ?)",
		boardID, seq, env, s.now().Unix()); err != nil {
		return 0, err
	}
	if err := tx.Commit(); err != nil {
		return 0, err
	}
	s.hub.notify(boardID)
	return seq, nil
}
