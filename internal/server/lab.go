package server

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// Remote board lab, board side and shared state (ADR 0014, card 1.31).

const (
	labShotMaxBytes   = 4 << 20
	labLiveMaxBytes   = 200 << 10
	labResultMaxBytes = 64 << 10
	labLiveFresh      = 30 * time.Second
)

var labErrorPattern = regexp.MustCompile(`^[a-z_]{1,32}$`)

// labWaiterHub wakes GET /v1/lab/commands/{id}?wait callers when a command finishes.
type labWaiterHub struct {
	mu      sync.Mutex
	waiters map[string]*labWaiter
}

type labWaiter struct {
	ch chan struct{}
	n  int
}

func (h *labWaiterHub) wait(id string) (<-chan struct{}, func()) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.waiters == nil {
		h.waiters = make(map[string]*labWaiter)
	}
	w, ok := h.waiters[id]
	if !ok {
		w = &labWaiter{ch: make(chan struct{})}
		h.waiters[id] = w
	}
	w.n++
	release := func() {
		h.mu.Lock()
		defer h.mu.Unlock()
		if h.waiters[id] != w {
			return
		}
		w.n--
		if w.n == 0 {
			delete(h.waiters, id)
		}
	}
	return w.ch, release
}

func (h *labWaiterHub) notify(id string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if w, ok := h.waiters[id]; ok {
		close(w.ch)
		delete(h.waiters, id)
	}
}

// labMemory keeps reconstructed state and the newest live frame per board.
type labMemory struct {
	mu     sync.Mutex
	state  map[string]*labBoardState
	liveAt map[string]time.Time
}

type labBoardState struct {
	doc      any
	rev      int64
	ok       bool
	lastSync time.Time
}

func (m *labMemory) setState(board string, env protocol.Envelope) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.state == nil {
		m.state = make(map[string]*labBoardState)
	}
	state := m.state[board]
	if state == nil {
		state = &labBoardState{}
		m.state[board] = state
	}
	if env.Snapshot != nil {
		var doc any
		if err := json.Unmarshal(env.Snapshot, &doc); err != nil {
			state.ok = false
			return
		}
		state.doc = doc
		state.rev = 0
		if env.Rev != nil {
			state.rev = *env.Rev
		}
		state.ok = true
		return
	}
	if !state.ok || env.Rev == nil || *env.Rev != state.rev+1 {
		state.ok = false
		return
	}
	next, err := applyStatePatch(state.doc, env.Patch)
	if err != nil {
		state.ok = false
		return
	}
	// The engine raises rev after diffing, so patches never carry /rev.
	if obj, ok := next.(map[string]any); ok {
		obj["rev"] = *env.Rev
	}
	state.doc = next
	state.rev = *env.Rev
}

func (m *labMemory) lastState(board string) (any, int64, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if state := m.state[board]; state != nil {
		return state.doc, state.rev, state.ok
	}
	return nil, 0, false
}

func (m *labMemory) syncDue(board string, now time.Time) bool {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.state == nil {
		m.state = make(map[string]*labBoardState)
	}
	state := m.state[board]
	if state == nil {
		state = &labBoardState{}
		m.state[board] = state
	}
	if now.Sub(state.lastSync) < 10*time.Second {
		return false
	}
	state.lastSync = now
	return true
}

func (m *labMemory) setLive(board string, at time.Time) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.liveAt == nil {
		m.liveAt = make(map[string]time.Time)
	}
	m.liveAt[board] = at
}

func (m *labMemory) live(board string) (time.Time, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	at, ok := m.liveAt[board]
	return at, ok
}

func (s *Server) labEnabled() bool { return s.cfg.LabToken != "" }

func (s *Server) labDir(board string) string {
	return filepath.Join(filepath.Dir(s.cfg.DBPath), "lab", board)
}

// labObserve sees every board envelope before phone routing. It keeps the
// newest state and reports whether an ack belongs to a lab intent (then it is
// not routed to a phone).
func (s *Server) labObserve(board string, env protocol.Envelope, raw json.RawMessage) bool {
	if !s.labEnabled() {
		return false
	}
	switch env.Kind {
	case protocol.KindState:
		s.labMem.setState(board, env)
		return false
	case protocol.KindAck:
		if !validPairingID(env.ID) {
			return false
		}
		ok := env.OK != nil && *env.OK
		code := ""
		if !ok {
			code = string(env.Code)
		}
		data, _ := json.Marshal(map[string]any{"ok": ok, "code": env.Code})
		err := s.labFinish(context.Background(), env.ID, board, ok, code, data)
		return err == nil
	}
	return false
}

func (s *Server) handleLabResult(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	var req struct {
		ID    string          `json:"id"`
		OK    *bool           `json:"ok"`
		Error string          `json:"error"`
		Data  json.RawMessage `json:"data"`
	}
	dec := json.NewDecoder(io.LimitReader(r.Body, labResultMaxBytes+1))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&req); err != nil || dec.More() || !validPairingID(req.ID) || req.OK == nil ||
		(req.Error != "" && !labErrorPattern.MatchString(req.Error)) {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	if err := s.labFinish(r.Context(), req.ID, board, *req.OK, req.Error, req.Data); err != nil {
		if errors.Is(err, errLabNotFound) {
			writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		} else {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		}
		return
	}
	s.writeSigned(w, r, http.StatusNoContent, nil)
}

func (s *Server) handleLabShot(w http.ResponseWriter, r *http.Request) {
	board := authenticatedBoard(r)
	id, part := r.URL.Query().Get("id"), r.URL.Query().Get("part")
	if !validPairingID(id) || (part != "full" && part != "live") {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	cmd, err := s.labGet(r.Context(), id)
	if err != nil || cmd.Board != board {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	body, err := io.ReadAll(r.Body)
	if err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	if part == "live" && len(body) > labLiveMaxBytes {
		writeJSON(w, http.StatusRequestEntityTooLarge, map[string]string{"error": "bad_request"})
		return
	}
	if !bytes.HasPrefix(body, []byte{0xFF, 0xD8, 0xFF}) {
		writeJSON(w, http.StatusUnsupportedMediaType, map[string]string{"error": "unsupported_type"})
		return
	}
	dir := s.labDir(board)
	if err := os.MkdirAll(dir, 0700); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	name := id + ".jpg"
	if part == "live" {
		name = "live.jpg"
	}
	if err := identity.WriteFileAtomic(filepath.Join(dir, name), body, 0600); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if part == "live" {
		s.labMem.setLive(board, s.now())
	}
	s.writeSigned(w, r, http.StatusNoContent, nil)
}

// RunLabRetention deletes shots older than 24 h and command rows older than
// 30 days, once at start and then hourly.
func (s *Server) RunLabRetention(ctx context.Context) {
	s.labSweep(ctx)
	ticker := time.NewTicker(time.Hour)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			s.labSweep(ctx)
		}
	}
}

func (s *Server) labSweep(ctx context.Context) {
	now := s.now()
	root := filepath.Join(filepath.Dir(s.cfg.DBPath), "lab")
	_ = filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil || d.IsDir() || !strings.HasSuffix(path, ".jpg") {
			return nil
		}
		if info, err := d.Info(); err == nil && now.Sub(info.ModTime()) > labShotRetention {
			_ = os.Remove(path)
		}
		return nil
	})
	if _, err := s.db.ExecContext(ctx, "DELETE FROM lab_commands WHERE created_at < ?", now.Add(-labRowRetention).Unix()); err != nil {
		s.log.Warn("lab retention failed", "err", err)
	}
}
