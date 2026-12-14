package server

import (
	"context"
	"crypto/ecdh"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"database/sql"
	"encoding/base64"
	"encoding/json"
	"errors"
	"math/big"
	"net/http"
	"strings"
	"time"

	"github.com/coder/websocket"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type controllerAuthFrame struct {
	T               string `json:"t"`
	DevicePublicKey string `json:"devicePublicKey"`
	Signature       string `json:"signature"`
}

type controllerMessage struct {
	T      string          `json:"t"`
	Env    json.RawMessage `json:"env"`
	Ext    string          `json:"ext"`
	Size   int64           `json:"size"`
	SHA256 string          `json:"sha256"`
}

// controllerVerify proves possession of a paired P-256 key over one fresh nonce.
func controllerVerify(nonce string, frame controllerAuthFrame) ([]byte, bool) {
	if frame.T != "auth" {
		return nil, false
	}
	raw, err := base64.RawURLEncoding.Strict().DecodeString(frame.DevicePublicKey)
	if err != nil || len(raw) != 65 {
		return nil, false
	}
	if _, err := ecdh.P256().NewPublicKey(raw); err != nil {
		return nil, false
	}
	x, y := elliptic.Unmarshal(elliptic.P256(), raw)
	if x == nil || y == nil {
		return nil, false
	}
	sig, err := base64.RawURLEncoding.Strict().DecodeString(frame.Signature)
	if err != nil {
		return nil, false
	}
	pub := &ecdsa.PublicKey{Curve: elliptic.P256(), X: x, Y: y}
	sum := sha256.Sum256([]byte("tahtapilot-controller-v1\n" + nonce))
	if len(sig) != 64 {
		return nil, false
	}
	r, s := new(big.Int).SetBytes(sig[:32]), new(big.Int).SetBytes(sig[32:])
	if !ecdsa.Verify(pub, sum[:], r, s) {
		return nil, false
	}
	return raw, true
}

func (s *Server) controllerLeaseActive(ctx context.Context, board, lease string) bool {
	var active int
	err := s.db.QueryRowContext(ctx,
		"SELECT COUNT(*) FROM leases WHERE board_id = ? AND id = ? AND ended_at IS NULL",
		board, lease).Scan(&active)
	return err == nil && active == 1
}

func (s *Server) controllerBoardOnline(ctx context.Context, board string) (bool, error) {
	var last sql.NullInt64
	if err := s.db.QueryRowContext(ctx, "SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&last); err != nil {
		return false, err
	}
	return last.Valid && s.now().Unix()-last.Int64 <= int64(max(60*time.Second, s.cfg.PollHold+40*time.Second)/time.Second), nil
}

func (s *Server) controllerBoardStatus(ctx context.Context, c *controllerConn) (bool, error) {
	online, err := s.controllerBoardOnline(ctx, c.board)
	if err != nil {
		return false, err
	}
	if err := c.send(ctx, map[string]any{"t": "board", "online": online}); err != nil {
		return false, err
	}
	return online, nil
}

func (s *Server) controllerWatchOnline(ctx context.Context, c *controllerConn, initial bool) {
	ticker := time.NewTicker(10 * time.Second)
	defer ticker.Stop()
	previous := initial
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			online, err := s.controllerBoardOnline(ctx, c.board)
			if err != nil {
				return
			}
			if online != previous {
				if err := c.send(ctx, map[string]any{"t": "board", "online": online}); err != nil {
					return
				}
				previous = online
			}
		}
	}
}

func (s *Server) controllerAck(ctx context.Context, c *controllerConn, id string, code protocol.ErrorCode) {
	_ = c.send(ctx, map[string]any{"t": "out", "env": protocol.NewAckError(id, code, "")})
}

func (s *Server) controllerRestoreLease(ctx context.Context, c *controllerConn) bool {
	reason, open := s.leaseEndReason(ctx, c.currentLease())
	if open {
		_ = c.socket.Close(websocket.StatusCode(4409), "replaced")
		return false
	}
	switch reason {
	case "timeout":
		var active int
		err := s.db.QueryRowContext(ctx,
			"SELECT COUNT(*) FROM leases WHERE board_id = ? AND ended_at IS NULL", c.board).Scan(&active)
		if err == nil && active == 0 {
			lease, err := s.AcquireLease(ctx, c.board, c.deviceID)
			if err == nil {
				c.setLease(lease)
				s.controllers.attach(c)
				return true
			}
		}
		_ = c.send(ctx, map[string]string{"t": "replaced"})
		_ = c.socket.Close(websocket.StatusCode(4409), "replaced")
	case "replaced":
		_ = c.send(ctx, map[string]string{"t": "replaced"})
		_ = c.socket.Close(websocket.StatusCode(4409), "replaced")
	case "board":
		_ = c.send(ctx, map[string]string{"t": "ended"})
		_ = c.socket.Close(websocket.StatusCode(4410), "ended by board")
	case "phone":
		_ = c.socket.Close(websocket.StatusNormalClosure, "")
	default:
		_ = c.socket.Close(websocket.StatusCode(4409), "replaced")
	}
	return false
}

func (s *Server) controllerIntent(ctx context.Context, c *controllerConn, raw json.RawMessage) {
	env, err := protocol.Decode(raw)
	if err != nil || env.Kind != protocol.KindIntent {
		return
	}
	if strings.HasPrefix(env.Type, "system.") || env.Type == "approval.decide" {
		s.controllerAck(ctx, c, env.ID, protocol.CodeForbidden)
		return
	}
	if !s.controllerLeaseActive(ctx, c.board, c.currentLease()) {
		if !s.controllerRestoreLease(ctx, c) {
			return
		}
	}
	lease := c.currentLease()
	online, err := s.controllerBoardOnline(ctx, c.board)
	if err != nil || !online {
		// The phone's envelope is not queued, so the board would keep the old
		// badge and a dark or frozen screen: queue the system notice instead.
		if env.Type == "lease.end" && s.EndLease(ctx, lease, "phone") {
			if err := s.enqueueController(ctx, c.board, map[string]any{"name": nil}); err != nil {
				s.log.Warn("controller notice enqueue failed")
			}
		}
		s.controllerAck(ctx, c, env.ID, protocol.CodeShellOffline)
		return
	}
	env.Lease = lease
	payload, err := json.Marshal(env)
	if err != nil {
		return
	}
	if env.Type == "lease.end" {
		s.EndLease(ctx, lease, "phone")
	}
	s.controllers.track(c, env.ID, env.Type)
	if _, err := s.Enqueue(ctx, c.board, payload); err != nil {
		s.controllers.untrack(c, env.ID)
		code := protocol.CodeInternal
		if errors.Is(err, ErrQueueFull) {
			code = protocol.CodeShellOffline
		}
		s.controllerAck(ctx, c, env.ID, code)
	}
}

func (s *Server) controllerUpload(ctx context.Context, c *controllerConn, msg controllerMessage) {
	respond := func(code string) {
		_ = c.send(ctx, map[string]string{"t": "upload-error", "code": code})
	}
	if !s.controllerLeaseActive(ctx, c.board, c.currentLease()) {
		respond("lease_invalid")
		return
	}
	if !validUploadMeta(msg.Ext, msg.Size, msg.SHA256) {
		respond("bad_request")
		return
	}
	offer, err := s.spool.offer(c.board, c.deviceID, msg.Ext, msg.Size, msg.SHA256)
	if err != nil {
		if errors.Is(err, errSpoolFull) {
			respond("spool_full")
		} else {
			respond("internal")
		}
		return
	}
	if offer.kind == "dedup" {
		if err := s.enqueueIncoming(ctx, c.board, uploadTicket{
			board: c.board, materialID: offer.materialID, ext: msg.Ext,
			size: msg.Size, sha256: msg.SHA256,
		}); err != nil {
			respond("internal")
			return
		}
		_ = c.send(ctx, map[string]string{"t": "upload-dedup", "materialId": offer.materialID})
		return
	}
	_ = c.send(ctx, map[string]string{
		"t": "upload-ticket", "url": "/v1/transfer/" + offer.token, "materialId": offer.materialID,
	})
}

func (s *Server) controllerRead(ctx context.Context, c *controllerConn) {
	for {
		readCtx, cancel := context.WithTimeout(ctx, 70*time.Second)
		typ, raw, err := c.socket.Read(readCtx)
		cancel()
		if err != nil {
			return
		}
		if typ != websocket.MessageText {
			return
		}
		var msg controllerMessage
		if err := json.Unmarshal(raw, &msg); err != nil {
			continue
		}
		switch msg.T {
		case "upload":
			s.controllerUpload(ctx, c, msg)
		case "intent":
			s.controllerIntent(ctx, c, msg.Env)
		case "sync":
			env, err := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindSync})
			if err == nil {
				_, _ = s.Enqueue(ctx, c.board, env)
			}
		case "ping":
			if !s.Heartbeat(ctx, c.currentLease()) {
				if !s.controllerRestoreLease(ctx, c) {
					return
				}
			}
			if err := c.send(ctx, map[string]string{"t": "pong"}); err != nil {
				return
			}
		}
	}
}

func (s *Server) handleControllerWS(w http.ResponseWriter, r *http.Request) {
	if !strings.EqualFold(r.Header.Get("Upgrade"), "websocket") {
		writeJSON(w, http.StatusUpgradeRequired, map[string]string{"error": "websocket upgrade required"})
		return
	}
	socket, err := websocket.Accept(w, r, &websocket.AcceptOptions{})
	if err != nil {
		return
	}
	acceptedAt := s.now()
	defer socket.CloseNow()
	socket.SetReadLimit(16 * 1024)
	rawNonce := make([]byte, 32)
	if _, err := rand.Read(rawNonce); err != nil {
		return
	}
	nonce := base64.RawURLEncoding.EncodeToString(rawNonce)
	if err := wsjsonWriteController(r.Context(), socket, map[string]any{
		"t": "challenge", "nonce": nonce, "serverTime": s.now().UnixMilli(),
	}); err != nil {
		return
	}
	authTimer := time.AfterFunc(10*time.Second, func() {
		_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
	})
	typ, data, err := socket.Read(r.Context())
	authTimer.Stop()
	if err != nil || typ != websocket.MessageText {
		_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
		return
	}
	var frame controllerAuthFrame
	if err := json.Unmarshal(data, &frame); err != nil {
		_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
		return
	}
	pub, ok := controllerVerify(nonce, frame)
	if !ok {
		_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
		return
	}
	var deviceID, board, deviceName, boardName string
	err = s.db.QueryRowContext(r.Context(),
		"SELECT devices.id, devices.board_id, devices.name, boards.name FROM devices JOIN boards ON boards.id = devices.board_id WHERE devices.public_key = ? AND devices.revoked_at IS NULL ORDER BY devices.approved_at DESC, devices.rowid DESC LIMIT 1",
		pub).Scan(&deviceID, &board, &deviceName, &boardName)
	if err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
		} else {
			_ = socket.Close(websocket.StatusInternalError, "internal")
		}
		return
	}
	lease, err := s.AcquireLease(r.Context(), board, deviceID)
	if err != nil {
		if errors.Is(err, ErrDeviceUnknown) {
			_ = socket.Close(websocket.StatusCode(4401), "unauthorized")
		} else {
			_ = socket.Close(websocket.StatusInternalError, "internal")
		}
		return
	}
	c := &controllerConn{socket: socket, board: board, deviceID: deviceID, lease: lease}
	if !s.controllerLeaseActive(r.Context(), board, lease) {
		_ = socket.Close(websocket.StatusCode(4409), "replaced")
		return
	}
	s.controllers.attach(c)
	defer s.controllers.detach(c)
	if err := c.send(r.Context(), map[string]any{"t": "ready", "boardName": boardName, "deviceName": deviceName}); err != nil {
		return
	}
	s.log.Info("field phone ready", "board", board[:8], "ms", s.now().Sub(acceptedAt).Milliseconds())
	s.recordField(board, "phone_ready", s.now().Sub(acceptedAt).Milliseconds(), "")
	s.controllers.mu.Lock()
	if previous, ok := s.controllers.gone[deviceID]; ok && s.now().Sub(previous) < time.Hour {
		s.log.Info("field phone gap", "board", board[:8], "ms", s.now().Sub(previous).Milliseconds())
		s.recordField(board, "phone_gap", s.now().Sub(previous).Milliseconds(), "")
		delete(s.controllers.gone, deviceID)
	}
	s.controllers.mu.Unlock()
	syncEnvelope, _ := json.Marshal(protocol.Envelope{V: 1, Kind: protocol.KindSync})
	_, _ = s.Enqueue(r.Context(), board, syncEnvelope)
	online, err := s.controllerBoardStatus(r.Context(), c)
	if err != nil {
		return
	}
	watchCtx, cancelWatch := context.WithCancel(r.Context())
	defer cancelWatch()
	go s.controllerWatchOnline(watchCtx, c, online)
	s.controllerRead(watchCtx, c)
}

// A tiny wrapper keeps server frames as JSON text without a parallel writer goroutine.
func wsjsonWriteController(ctx context.Context, c *websocket.Conn, value any) error {
	body, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return c.Write(ctx, websocket.MessageText, body)
}
