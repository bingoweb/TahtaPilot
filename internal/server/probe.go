package server

import (
	"crypto/sha1" // #nosec G505 -- RFC 6455 handshake mandates SHA-1; not used for security.
	"encoding/base64"
	"net/http"
	"strconv"
	"strings"
	"time"
)

// MaxProbeHold caps /v1/probe/hold so the endpoint cannot pin connections.
const MaxProbeHold = 120 * time.Second

// handleProbeHold keeps the request open for ?s=N seconds, then answers.
// cmd/tp-netprobe uses it to find where the MEB proxy cuts long requests.
func (s *Server) handleProbeHold(w http.ResponseWriter, r *http.Request) {
	n, err := strconv.Atoi(r.URL.Query().Get("s"))
	if err != nil || n < 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "s must be a non-negative integer"})
		return
	}
	hold := time.Duration(n) * time.Second
	if hold > MaxProbeHold {
		hold = MaxProbeHold
	}
	start := s.now()
	select {
	case <-time.After(hold):
	case <-r.Context().Done():
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"heldMs": s.now().Sub(start).Milliseconds()})
}

const wsGUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"

// handleProbeWS performs a minimal RFC 6455 handshake, sends one text frame
// "ok" and closes. It only answers "can a WebSocket upgrade pass this network?".
// Real WebSocket traffic (Faz 1, /v1/controller/ws) uses github.com/coder/websocket.
func (s *Server) handleProbeWS(w http.ResponseWriter, r *http.Request) {
	if !headerContainsToken(r.Header, "Connection", "upgrade") ||
		!strings.EqualFold(r.Header.Get("Upgrade"), "websocket") {
		writeJSON(w, http.StatusUpgradeRequired, map[string]string{"error": "websocket upgrade required"})
		return
	}
	key := r.Header.Get("Sec-WebSocket-Key")
	if key == "" {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "missing Sec-WebSocket-Key"})
		return
	}
	hj, ok := w.(http.Hijacker)
	if !ok {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "hijack unsupported"})
		return
	}
	conn, buf, err := hj.Hijack()
	if err != nil {
		return
	}
	defer conn.Close()

	sum := sha1.Sum([]byte(key + wsGUID)) // #nosec G401
	accept := base64.StdEncoding.EncodeToString(sum[:])
	_, _ = buf.WriteString("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + accept + "\r\n\r\n")
	_, _ = buf.Write([]byte{0x81, 0x02, 'o', 'k'}) // FIN + text, len 2
	_, _ = buf.Write([]byte{0x88, 0x00})           // FIN + close, empty
	_ = buf.Flush()
	_ = conn.SetDeadline(s.now().Add(2 * time.Second))
}

func headerContainsToken(h http.Header, name, token string) bool {
	for _, v := range h.Values(name) {
		for _, part := range strings.Split(v, ",") {
			if strings.EqualFold(strings.TrimSpace(part), token) {
				return true
			}
		}
	}
	return false
}
