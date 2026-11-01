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
	waiters map[string]chan struct{}
}

func (h *labWaiterHub) wait(id string) <-chan struct{} {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.waiters == nil {
		h.waiters = make(map[string]chan struct{})
	}
	ch, ok := h.waiters[id]
	if !ok {
		ch = make(chan struct{})
		h.waiters[id] = ch
	}
	return ch
}

func (h *labWaiterHub) notify(id string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if ch, ok := h.waiters[id]; ok {
		close(ch)
		delete(h.waiters, id)
	}
}

// labMemory keeps per-board data that is not worth a table: the newest state
// envelope and the time of the newest live frame.
type labMemory struct {
	mu     sync.Mutex
	state  map[string]json.RawMessage
	rev    map[string]int64
	liveAt map[string]time.Time
}

func (m *labMemory) setState(board string, raw json.RawMessage, rev *int64) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.state == nil {
		m.state = make(map[string]json.RawMessage)
		m.rev = make(map[string]int64)
	}
	m.state[board] = append(json.RawMessage(nil), raw...)
	if rev != nil {
		m.rev[board] = *rev
	}
}

func (m *labMemory) lastState(board string) (json.RawMessage, int64, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	raw, ok := m.state[board]
	return raw, m.rev[board], ok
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
		s.labMem.setState(board, raw, env.Rev)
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
