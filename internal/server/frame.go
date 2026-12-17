package server

import (
	"bytes"
	"context"
	"encoding/binary"
	"encoding/json"
	"io"
	"net/http"
	"strconv"
	"sync"
	"time"

	"github.com/coder/websocket"
)

const (
	// FrameMaxBytes caps one screen frame from a model-2 board (ADR 0020 §7).
	FrameMaxBytes = 200 << 10
	// FrameBurst and FrameRefill: a token bucket per board. Every signed frame
	// stays in the replay cache for six minutes, so one board's live view must
	// not crowd out the other boards' polls (replayCapacity counts the bucket).
	FrameBurst  = 60
	FrameRefill = 2 * time.Second
	// frameWriteTimeout bounds one frame write and stays well below the state
	// send's wait in the hub: coder/websocket closes the connection when a
	// write's context ends, and a frame holds the writer while it is written.
	frameWriteTimeout = 4 * time.Second
	// maxFrameSeq keeps the sequence number exact in JavaScript.
	maxFrameSeq = 1<<53 - 1
)

// frameSlot holds only the newest frame for one phone; a slow phone skips
// frames instead of queuing them.
type frameSlot struct {
	mu     sync.Mutex
	latest []byte
	wake   chan struct{}
}

func newFrameSlot() *frameSlot {
	return &frameSlot{wake: make(chan struct{}, 1)}
}

func (f *frameSlot) put(message []byte) {
	f.mu.Lock()
	f.latest = message
	f.mu.Unlock()
	select {
	case f.wake <- struct{}{}:
	default:
	}
}

func (f *frameSlot) take() []byte {
	f.mu.Lock()
	defer f.mu.Unlock()
	message := f.latest
	f.latest = nil
	return message
}

// writeFrames is the connection's only frame writer; it runs for the life of
// the phone's socket.
func (c *controllerConn) writeFrames(ctx context.Context) {
	// A closed socket keeps no frame in memory.
	defer c.frames.take()
	for {
		select {
		case <-ctx.Done():
			return
		case <-c.frames.wake:
		}
		message := c.frames.take()
		if message == nil {
			continue
		}
		writeCtx, cancel := context.WithTimeout(ctx, frameWriteTimeout)
		err := c.socket.Write(writeCtx, websocket.MessageBinary, message)
		cancel()
		if err != nil {
			return
		}
	}
}

type frameWindow struct {
	tokens float64
	at     time.Time
}

// allowFrame takes one token from the board's bucket; when it is empty it
// says how long until the next token.
func (s *Server) allowFrame(board string, now time.Time) (bool, time.Duration) {
	s.frameMu.Lock()
	defer s.frameMu.Unlock()
	if s.frameWindows == nil {
		s.frameWindows = make(map[string]frameWindow)
	}
	for key, bucket := range s.frameWindows {
		if now.Sub(bucket.at) >= FrameBurst*FrameRefill {
			delete(s.frameWindows, key) // full again
		}
	}
	bucket, ok := s.frameWindows[board]
	if !ok {
		bucket = frameWindow{tokens: FrameBurst, at: now}
	}
	bucket.tokens = min(float64(FrameBurst), bucket.tokens+float64(now.Sub(bucket.at))/float64(FrameRefill))
	bucket.at = now
	if bucket.tokens < 1 {
		s.frameWindows[board] = bucket
		return false, time.Duration((1 - bucket.tokens) * float64(FrameRefill))
	}
	bucket.tokens--
	s.frameWindows[board] = bucket
	return true, 0
}

// handleBoardFrame relays one JPEG screen frame to the board's lease holder
// as a binary WebSocket message: 8 bytes big-endian seq, then the JPEG.
// The server keeps no copy; with no phone in control it answers 409
// no_viewer and the board stops live frames; over the bucket it answers 429
// rate_limited with Retry-After.
func (s *Server) handleBoardFrame(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	if ok, wait := s.allowFrame(board, s.now()); !ok {
		reply, _ := json.Marshal(map[string]string{"error": "rate_limited"})
		w.Header().Set("Retry-After", strconv.FormatInt(int64((wait+time.Second-1)/time.Second), 10))
		s.writeSigned(w, r, http.StatusTooManyRequests, reply)
		return
	}
	// seq, and the signing nonce n= every Rust board request carries (P-26).
	query := r.URL.Query()
	raw := query["seq"]
	nonces := len(query["n"])
	if len(raw) != 1 || nonces > 1 || len(query) != 1+nonces {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	seq, err := strconv.ParseUint(raw[0], 10, 64)
	if err != nil || seq < 1 || seq > maxFrameSeq || strconv.FormatUint(seq, 10) != raw[0] {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	body, err := io.ReadAll(r.Body)
	if err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	if !bytes.HasPrefix(body, []byte{0xFF, 0xD8, 0xFF}) {
		writeJSON(w, http.StatusUnsupportedMediaType, map[string]string{"error": "unsupported_type"})
		return
	}
	message := make([]byte, 8, 8+len(body))
	binary.BigEndian.PutUint64(message, seq)
	message = append(message, body...)
	if !s.controllers.queueFrame(r.Context(), board, message) {
		reply, _ := json.Marshal(map[string]string{"error": "no_viewer"})
		s.writeSigned(w, r, http.StatusConflict, reply)
		return
	}
	s.writeSigned(w, r, http.StatusNoContent, nil)
}

// queueFrame hands a frame to the lease holder's writer only.
func (h *controllerHub) queueFrame(ctx context.Context, board string, message []byte) bool {
	h.mu.Lock()
	target := h.active[board]
	h.mu.Unlock()
	if target == nil || target.frames == nil || !h.server.controllerLeaseActive(ctx, board, target.currentLease()) {
		return false
	}
	target.frames.put(message)
	return true
}
