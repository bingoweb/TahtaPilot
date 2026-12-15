package server

import (
	"context"
	"encoding/json"
	"sync"
	"time"

	"github.com/coder/websocket"
	"github.com/coder/websocket/wsjson"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type controllerConn struct {
	socket   *websocket.Conn
	frames   *frameSlot // nil only in tests that build a conn by hand
	board    string
	deviceID string
	leaseMu  sync.RWMutex
	lease    string
}

func (c *controllerConn) currentLease() string {
	c.leaseMu.RLock()
	defer c.leaseMu.RUnlock()
	return c.lease
}

func (c *controllerConn) setLease(lease string) {
	c.leaseMu.Lock()
	c.lease = lease
	c.leaseMu.Unlock()
}

func (c *controllerConn) send(ctx context.Context, value any) error {
	return wsjson.Write(ctx, c.socket, value)
}

type controllerPending struct {
	conn    *controllerConn
	expires time.Time
	sentAt  time.Time
	kind    string
}

// controllerHub routes board replies to the originating phone and board state
// only to the current lease holder. It holds no SQL transaction while sending.
type controllerHub struct {
	mu      sync.Mutex
	server  *Server
	active  map[string]*controllerConn
	pending map[string]map[string]controllerPending
	gone    map[string]time.Time
}

func newControllerHub(s *Server) *controllerHub {
	return &controllerHub{
		server:  s,
		active:  make(map[string]*controllerConn),
		pending: make(map[string]map[string]controllerPending),
		gone:    make(map[string]time.Time),
	}
}

func (h *controllerHub) attach(c *controllerConn) {
	h.mu.Lock()
	old := h.active[c.board]
	h.active[c.board] = c
	h.mu.Unlock()
	if old != nil && old != c {
		go func() {
			ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
			defer cancel()
			_ = old.send(ctx, map[string]any{"t": "replaced"})
			_ = old.socket.Close(websocket.StatusCode(4409), "replaced")
		}()
	}
}

func (h *controllerHub) forget(board string) {
	h.mu.Lock()
	old := h.active[board]
	delete(h.active, board)
	delete(h.pending, board)
	h.mu.Unlock()
	if old != nil {
		go func() {
			_ = old.socket.Close(websocket.StatusCode(4401), "unauthorized")
		}()
	}
}

func (h *controllerHub) forgetDevice(board, device string) {
	h.mu.Lock()
	old := h.active[board]
	if old != nil && old.deviceID == device {
		delete(h.active, board)
	} else {
		old = nil
	}
	for id, pending := range h.pending[board] {
		if pending.conn.deviceID == device {
			delete(h.pending[board], id)
		}
	}
	h.mu.Unlock()
	if old != nil {
		go func() {
			_ = old.socket.Close(websocket.StatusCode(4401), "unauthorized")
		}()
	}
}

func (h *controllerHub) detach(c *controllerConn) {
	h.mu.Lock()
	if h.active[c.board] == c {
		delete(h.active, c.board)
	}
	h.gone[c.deviceID] = h.server.now()
	h.mu.Unlock()
}

func (h *controllerHub) track(c *controllerConn, id, kind string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.pending[c.board] == nil {
		h.pending[c.board] = make(map[string]controllerPending)
	}
	now := h.server.now()
	for key, entry := range h.pending[c.board] {
		if !entry.expires.After(now) {
			delete(h.pending[c.board], key)
		}
	}
	h.pending[c.board][id] = controllerPending{conn: c, expires: now.Add(2 * time.Minute), sentAt: now, kind: kind}
}

func (h *controllerHub) untrack(c *controllerConn, id string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if entry, ok := h.pending[c.board][id]; ok && entry.conn == c {
		delete(h.pending[c.board], id)
	}
}

func (h *controllerHub) Publish(board string, envs []json.RawMessage) {
	for _, raw := range envs {
		env, err := protocol.Decode(raw)
		if err != nil {
			continue
		}
		if h.server.labObserve(board, *env, raw) {
			continue
		}
		var target *controllerConn
		h.mu.Lock()
		switch env.Kind {
		case protocol.KindAck:
			if item, ok := h.pending[board][env.ID]; ok && item.expires.After(h.server.now()) {
				target = item.conn
				h.server.log.Info("field ack", "board", board[:8], "type", item.kind,
					"ms", h.server.now().Sub(item.sentAt).Milliseconds(), "ok", *env.OK)
				h.server.recordField(board, "ack", h.server.now().Sub(item.sentAt).Milliseconds(), item.kind)
				delete(h.pending[board], env.ID)
			}
		case protocol.KindState:
			target = h.active[board]
		}
		h.mu.Unlock()
		if target == nil {
			continue
		}
		if env.Kind == protocol.KindState && !h.server.controllerLeaseActive(context.Background(), target.board, target.currentLease()) {
			continue
		}
		// Twice frameWriteTimeout: a frame write holds the socket's writer, so a
		// state message may wait for it; a write that times out closes the socket.
		ctx, cancel := context.WithTimeout(context.Background(), 2*frameWriteTimeout)
		_ = target.send(ctx, map[string]any{"t": "out", "env": raw})
		cancel()
	}
}
