package server

import (
	"context"
	"crypto/sha256"
	"crypto/subtle"
	"database/sql"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/netip"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// Remote board lab, developer API (ADR 0014, card 1.31). Every route needs the
// lab bearer token; without TP_LAB_TOKEN the whole lab answers 404.

const (
	labCommandBodyMax = 8 << 10
	// labRootCmdMax and labRootMaxSeconds match the board's tahtapilot-root.
	labRootCmdMax     = 4096
	labRootMaxSeconds = 300
	labFailLimit      = 10
	labFailClients    = 4096
	labWaitMax        = 30
)

var labTargets = map[string]bool{
	"handle.open": true, "handle.attention": true, "handle.timer": true, "handle.qr": true,
	"handle.forget": true, "handle.close": true, "approval.accept": true, "approval.reject": true,
	"qr.close": true, "content.close": true, "confirm.yes": true, "confirm.no": true,
	"handle.screen-show": true,
}

// labIntentTypes are the controller intents the lab may send; never
// approval.decide, lease.end, system.* or board-only intents. The first group
// is model 1 (the Go board, kept while it can come back); the second is the
// phone's model 2 (docs/PROTOCOL.md §13) without power.*, screen.lock and
// lease.end: shutting the board down or locking a lesson's screen stays a
// step the teacher confirms on the phone.
var labIntentTypes = map[string]bool{
	"scene.idle": true, "attention.show": true, "attention.hide": true,
	"screen.blank": true, "screen.freeze": true, "screen.show": true,
	"timer.start": true, "timer.pause": true, "timer.resume": true, "timer.clear": true, "timer.adjust": true,
	"content.open": true, "content.page": true, "content.zoom": true, "content.play": true,
	"content.pause": true, "content.close": true, "content.link": true,

	"file.open": true, "link.open": true, "program.act": true,
	"window.focus": true, "window.minimize": true, "window.close": true,
	"desktop.show": true, "audio.set": true, "app.launch": true, "screen.view": true,
}

type labFailWindow struct {
	start time.Time
	count int
}

type labAuthState struct {
	mu    sync.Mutex
	fails map[string]labFailWindow
}

func labClient(r *http.Request) string {
	if ip, err := netip.ParseAddr(r.Header.Get("CF-Connecting-IP")); err == nil && len(r.Header.Values("CF-Connecting-IP")) == 1 {
		return ip.Unmap().String()
	}
	return "unknown"
}

// labWindowLocked returns client's current failure window and drops every
// expired one, so the map holds only clients seen in the last minute (D139).
// The caller holds labAuth.mu.
func (s *Server) labWindowLocked(client string, now time.Time) (labFailWindow, bool) {
	if s.labAuth.fails == nil {
		s.labAuth.fails = make(map[string]labFailWindow)
	}
	for key, window := range s.labAuth.fails {
		if !now.Before(window.start.Add(time.Minute)) {
			delete(s.labAuth.fails, key)
		}
	}
	window, exists := s.labAuth.fails[client]
	if !exists {
		window = labFailWindow{start: now}
	}
	return window, exists
}

// labAuthorize checks the bearer token; on failure it has written the response.
func (s *Server) labAuthorize(w http.ResponseWriter, r *http.Request) bool {
	if !s.labEnabled() {
		http.NotFound(w, r)
		return false
	}
	now, client := s.now(), labClient(r)
	s.labAuth.mu.Lock()
	window, exists := s.labWindowLocked(client, now)
	// Fail closed when too many clients failed within the minute.
	limited := window.count >= labFailLimit || (!exists && len(s.labAuth.fails) >= labFailClients)
	s.labAuth.mu.Unlock()
	if limited {
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return false
	}
	given, _ := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	want := sha256.Sum256([]byte(s.cfg.LabToken))
	got := sha256.Sum256([]byte(given))
	if !strings.HasPrefix(r.Header.Get("Authorization"), "Bearer ") || subtle.ConstantTimeCompare(want[:], got[:]) != 1 {
		// Read and count in one critical section: parallel failures must not
		// overwrite each other's count.
		s.labAuth.mu.Lock()
		window, _ := s.labWindowLocked(client, now)
		window.count++
		s.labAuth.fails[client] = window
		s.labAuth.mu.Unlock()
		writeJSON(w, http.StatusUnauthorized, map[string]string{"error": "unauthorized"})
		return false
	}
	return true
}

func (s *Server) labRoute(op string, next func(http.ResponseWriter, *http.Request) (string, string)) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !s.labAuthorize(w, r) {
			return
		}
		board, kind := next(w, r)
		if len(board) > 8 {
			board = board[:8]
		}
		s.log.Info("field lab", "op", op, "board", board, "kind", kind)
	}
}

func (s *Server) labBoardExists(ctx context.Context, board string) bool {
	var one int
	return len(board) == 64 && s.db.QueryRowContext(ctx, "SELECT 1 FROM boards WHERE id = ?", board).Scan(&one) == nil
}

func (s *Server) handleLabBoards(w http.ResponseWriter, r *http.Request) (string, string) {
	type selftest struct {
		Version string   `json:"version"`
		At      int64    `json:"at"`
		Failed  []string `json:"failed"`
	}
	type item struct {
		Board      string    `json:"board"`
		Short      string    `json:"short"`
		Name       string    `json:"name"`
		Version    string    `json:"version"`
		Polls      int       `json:"polls"`
		LastSeenAt int64     `json:"lastSeenAt"`
		Online     bool      `json:"online"`
		Controlled bool      `json:"controlled"`
		Selftest   *selftest `json:"selftest"`
	}
	rows, err := s.db.QueryContext(r.Context(), "SELECT id, name, last_seen_at FROM boards ORDER BY last_seen_at DESC")
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return "", ""
	}
	var items []item
	for rows.Next() {
		var it item
		var last sql.NullInt64
		if err := rows.Scan(&it.Board, &it.Name, &last); err != nil {
			_ = rows.Close()
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return "", ""
		}
		it.Short, it.LastSeenAt = it.Board[:8], last.Int64
		items = append(items, it)
	}
	_ = rows.Close()
	out := make([]item, 0, len(items))
	for _, it := range items {
		it.Online, _ = s.controllerBoardOnline(r.Context(), it.Board)
		s.fieldMu.Lock()
		it.Polls = s.polls[it.Board]
		s.fieldMu.Unlock()
		var open int
		_ = s.db.QueryRowContext(r.Context(), "SELECT COUNT(*) FROM leases WHERE board_id = ? AND ended_at IS NULL", it.Board).Scan(&open)
		it.Controlled = open > 0
		var body string
		var at int64
		if err := s.db.QueryRowContext(r.Context(), "SELECT body, received_at FROM board_reports WHERE board_id = ? ORDER BY id DESC LIMIT 1", it.Board).Scan(&body, &at); err == nil {
			var report boardReport
			if json.Unmarshal([]byte(body), &report) == nil {
				st := &selftest{Version: report.Version, At: at, Failed: []string{}}
				for _, check := range report.Checks {
					if check.State != "passed" {
						st.Failed = append(st.Failed, check.Name)
					}
				}
				it.Version, it.Selftest = report.Version, st
			}
		}
		out = append(out, it)
	}
	writeJSON(w, http.StatusOK, out)
	return "", ""
}

func labBadRequest(w http.ResponseWriter) {
	writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
}

// validLabArgs enforces the shared contract of card 1.31.
func validLabArgs(kind string, args json.RawMessage) bool {
	var obj map[string]json.RawMessage
	if json.Unmarshal(args, &obj) != nil || obj == nil {
		return false
	}
	intArg := func(name string, lo, hi int) bool {
		var n json.Number
		raw, ok := obj[name]
		if !ok || len(obj) != 1 || json.Unmarshal(raw, &n) != nil {
			return false
		}
		v, err := strconv.Atoi(n.String())
		return err == nil && v >= lo && v <= hi
	}
	switch kind {
	case "shot", "info", "selftest", "reload", "probe":
		return len(obj) == 0
	case "live":
		return intArg("seconds", 0, 600)
	case "logs", "journal":
		return intArg("lines", 1, 500)
	case "root":
		// Any command as root on the owner's board (decision 2026-12-17).
		var cmd string
		var seconds json.Number
		if len(obj) != 2 || json.Unmarshal(obj["cmd"], &cmd) != nil || json.Unmarshal(obj["timeoutS"], &seconds) != nil {
			return false
		}
		n, err := strconv.Atoi(seconds.String())
		return strings.TrimSpace(cmd) != "" && len(cmd) <= labRootCmdMax && !strings.ContainsRune(cmd, 0) &&
			err == nil && n >= 1 && n <= labRootMaxSeconds
	case "press":
		var target string
		return len(obj) == 1 && json.Unmarshal(obj["target"], &target) == nil && labTargets[target]
	case "intent":
		var typ string
		var inner map[string]json.RawMessage
		if len(obj) != 2 || json.Unmarshal(obj["type"], &typ) != nil || !labIntentTypes[typ] {
			return false
		}
		return json.Unmarshal(obj["args"], &inner) == nil && inner != nil
	}
	return false
}

func (s *Server) handleLabCommand(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	var req struct {
		Kind string          `json:"kind"`
		Args json.RawMessage `json:"args"`
	}
	dec := json.NewDecoder(http.MaxBytesReader(w, r.Body, labCommandBodyMax))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&req); err != nil || dec.More() || !validLabArgs(req.Kind, req.Args) {
		labBadRequest(w)
		return board, req.Kind
	}
	if !s.labBoardExists(r.Context(), board) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, req.Kind
	}
	id, err := newPairToken()
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, req.Kind
	}
	now := s.now().Unix()
	cmd := labCommand{ID: id, Board: board, Kind: req.Kind, Args: req.Args, CreatedAt: now}
	if req.Kind == "intent" {
		var intent struct {
			Type string          `json:"type"`
			Args json.RawMessage `json:"args"`
		}
		_ = json.Unmarshal(req.Args, &intent)
		_, rev, ok := s.labMem.lastState(board)
		if !ok {
			rev = 0
		}
		env, err := json.Marshal(map[string]any{
			"v": 1, "kind": "intent", "id": id, "baseRev": rev, "type": intent.Type, "args": intent.Args,
		})
		if err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return board, req.Kind
		}
		cmd.DeliveredAt, cmd.Attempts = sql.NullInt64{Int64: now, Valid: true}, 1
		if err := s.labInsert(r.Context(), cmd); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return board, req.Kind
		}
		if _, err := s.Enqueue(r.Context(), board, env); err != nil {
			_, _ = s.db.ExecContext(r.Context(), "DELETE FROM lab_commands WHERE id = ?", id)
			if errors.Is(err, ErrQueueFull) {
				writeJSON(w, http.StatusServiceUnavailable, map[string]string{"error": "queue_full"})
			} else {
				writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			}
			return board, req.Kind
		}
	} else {
		if err := s.labInsert(r.Context(), cmd); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return board, req.Kind
		}
		s.hub.notify(board)
	}
	writeJSON(w, http.StatusAccepted, map[string]string{"id": id})
	return board, req.Kind
}

func (s *Server) handleLabCommandGet(w http.ResponseWriter, r *http.Request) (string, string) {
	id := r.PathValue("id")
	wait := 0
	if raw := r.URL.Query().Get("wait"); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 0 || n > labWaitMax {
			labBadRequest(w)
			return "", ""
		}
		wait = n
	}
	if !validPairingID(id) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return "", ""
	}
	waiter, release := s.labWaiters.wait(id)
	defer release()
	cmd, err := s.labGet(r.Context(), id)
	if errors.Is(err, errLabNotFound) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return "", ""
	}
	if err == nil && !cmd.DoneAt.Valid && wait > 0 {
		timer := time.NewTimer(time.Duration(wait) * time.Second)
		select {
		case <-r.Context().Done():
			timer.Stop()
			return cmd.Board, cmd.Kind
		case <-timer.C:
		case <-waiter:
			timer.Stop()
		}
		cmd, err = s.labGet(r.Context(), id)
	}
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return "", ""
	}
	out := map[string]any{"id": cmd.ID, "board": cmd.Board, "kind": cmd.Kind, "status": cmd.status(),
		"ok": nil, "error": nil, "data": nil, "shot": nil}
	if cmd.OK.Valid {
		out["ok"] = cmd.OK.Bool
	}
	if cmd.Error.Valid {
		out["error"] = cmd.Error.String
	}
	if cmd.Data.Valid {
		out["data"] = json.RawMessage(cmd.Data.String)
	}
	if _, err := os.Stat(filepath.Join(s.labDir(cmd.Board), cmd.ID+".jpg")); err == nil {
		out["shot"] = "/v1/lab/shots/" + cmd.ID
	}
	writeJSON(w, http.StatusOK, out)
	return cmd.Board, cmd.Kind
}

func serveLabJPEG(w http.ResponseWriter, path string) bool {
	data, err := os.ReadFile(path)
	if err != nil {
		return false
	}
	w.Header().Set("Content-Type", "image/jpeg")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(data)
	return true
}

func (s *Server) handleLabShotGet(w http.ResponseWriter, r *http.Request) (string, string) {
	id := r.PathValue("id")
	if !validPairingID(id) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return "", ""
	}
	cmd, err := s.labGet(r.Context(), id)
	if err != nil || !serveLabJPEG(w, filepath.Join(s.labDir(cmd.Board), id+".jpg")) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return "", ""
	}
	return cmd.Board, cmd.Kind
}

func (s *Server) handleLabLive(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	at, ok := s.labMem.live(board)
	if !ok || len(board) != 64 || s.now().Sub(at) > labLiveFresh {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, "live"
	}
	w.Header().Set("X-TP-Shot-At", strconv.FormatInt(at.UnixMilli(), 10))
	if !serveLabJPEG(w, filepath.Join(s.labDir(board), "live.jpg")) {
		w.Header().Del("X-TP-Shot-At")
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
	}
	return board, "live"
}

func (s *Server) handleLabState(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	doc, rev, ok := s.labMem.lastState(board)
	if !ok {
		if s.labMem.syncDue(board, s.now()) {
			syncEnvelope, _ := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindSync})
			_, _ = s.Enqueue(r.Context(), board, syncEnvelope)
		}
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "no_state"})
		return board, "state"
	}
	body, _ := json.Marshal(doc)
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("X-TP-Rev", strconv.FormatInt(rev, 10))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(body)
	return board, "state"
}

// handleLabMaterial runs exactly the phone upload path after the upload:
// sniff, de-duplication, spool and system.incoming.
func (s *Server) handleLabMaterial(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	ext := r.URL.Query().Get("ext")
	if !spoolExtensions[ext] {
		labBadRequest(w)
		return board, "material"
	}
	if !s.labBoardExists(r.Context(), board) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, "material"
	}
	if err := os.MkdirAll(s.spool.dir, 0700); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, "material"
	}
	file, err := os.CreateTemp(s.spool.dir, "lab-*.part")
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, "material"
	}
	temp := file.Name()
	defer os.Remove(temp)
	hash := sha256.New()
	reader := http.MaxBytesReader(w, r.Body, spoolFileMaxBytes)
	head := make([]byte, 512)
	n, _ := io.ReadFull(reader, head)
	size := int64(n)
	if _, err := file.Write(head[:n]); err == nil {
		hash.Write(head[:n])
		var copied int64
		copied, err = io.Copy(io.MultiWriter(file, hash), reader)
		size += copied
		if err != nil {
			_ = file.Close()
			if _, ok := errors.AsType[*http.MaxBytesError](err); ok {
				writeJSON(w, http.StatusRequestEntityTooLarge, map[string]string{"error": "bad_request"})
			} else {
				labBadRequest(w)
			}
			return board, "material"
		}
	}
	if err := file.Close(); err != nil || size < 1 {
		labBadRequest(w)
		return board, "material"
	}
	if !sniffOK(ext, head[:n]) {
		writeJSON(w, http.StatusUnsupportedMediaType, map[string]string{"error": "unsupported_type"})
		return board, "material"
	}
	sum := hex.EncodeToString(hash.Sum(nil))
	offer, err := s.spool.offer(board, "lab", ext, size, sum)
	if err != nil {
		if errors.Is(err, errSpoolFull) {
			writeJSON(w, http.StatusInsufficientStorage, map[string]string{"error": "spool_full"})
		} else {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		}
		return board, "material"
	}
	ticket := uploadTicket{board: board, materialID: offer.materialID, ext: ext, size: size, sha256: sum}
	if offer.kind != "dedup" {
		ticket, err = s.spool.consumeTicket(offer.token)
		if err != nil {
			writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "busy"})
			return board, "material"
		}
		defer s.spool.release(ticket)
		if err := s.spool.complete(ticket, temp); err != nil {
			if errors.Is(err, errSpoolFull) {
				writeJSON(w, http.StatusInsufficientStorage, map[string]string{"error": "spool_full"})
			} else {
				writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			}
			return board, "material"
		}
	}
	if err := s.enqueueIncoming(r.Context(), board, ticket); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, "material"
	}
	writeJSON(w, http.StatusCreated, map[string]string{"materialId": ticket.materialID})
	return board, "material"
}
