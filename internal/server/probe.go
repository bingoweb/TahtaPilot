package server

import (
	"crypto/sha1" // #nosec G505 -- RFC 6455 handshake mandates SHA-1; not used for security.
	"crypto/sha256"
	"encoding/base64"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"io"
	"net/http"
	"net/netip"
	"strconv"
	"strings"
	"sync"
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

type probeBlobSpec struct {
	size        int64
	contentType string
	signature   []byte
	once        sync.Once
	digest      string
}

var probeBlobs = map[string]*probeBlobSpec{
	"1m.pdf":  {size: 1 << 20, contentType: "application/pdf", signature: []byte("%PDF-1.7\n")},
	"10m.pdf": {size: 10 << 20, contentType: "application/pdf", signature: []byte("%PDF-1.7\n")},
	"50m.pdf": {size: 50 << 20, contentType: "application/pdf", signature: []byte("%PDF-1.7\n")},
	"3m.jpg":  {size: 3 << 20, contentType: "image/jpeg", signature: []byte{0xff, 0xd8, 0xff, 0xe0}},
}

// A seekable, streaming source so Range requests never buffer a whole file.
type probeBlobReader struct {
	name string
	spec *probeBlobSpec
	pos  int64
}

func (b *probeBlobReader) Read(dst []byte) (int, error) {
	if b.pos >= b.spec.size {
		return 0, io.EOF
	}
	count := len(dst)
	if int64(count) > b.spec.size-b.pos {
		count = int(b.spec.size - b.pos)
	}
	prefix := []byte(b.name + "\n")
	var input [64]byte
	copy(input[:], prefix)
	copied := 0
	for copied < count {
		binary.BigEndian.PutUint64(input[len(prefix):], uint64(b.pos/32))
		hash := sha256.Sum256(input[:len(prefix)+8])
		n := copy(dst[copied:count], hash[int(b.pos%32):])
		copied += n
		b.pos += int64(n)
	}
	start := b.pos - int64(copied)
	if start < int64(len(b.spec.signature)) {
		end := min(int64(len(b.spec.signature)), b.pos)
		copy(dst[:end-start], b.spec.signature[start:end])
	}
	return copied, nil
}

func (b *probeBlobReader) Seek(offset int64, whence int) (int64, error) {
	var base int64
	switch whence {
	case io.SeekStart:
	case io.SeekCurrent:
		base = b.pos
	case io.SeekEnd:
		base = b.spec.size
	default:
		return b.pos, errors.New("invalid seek origin")
	}
	if offset < -base {
		return b.pos, errors.New("negative seek")
	}
	b.pos = base + offset
	return b.pos, nil
}

type probeBlobLimiter struct {
	mu       sync.Mutex
	attempts map[string]enrollWindow
	limit    int
}

func (l *probeBlobLimiter) allow(r *http.Request, now time.Time) bool {
	client := "unknown"
	if ip, err := netip.ParseAddr(r.Header.Get("CF-Connecting-IP")); err == nil && len(r.Header.Values("CF-Connecting-IP")) == 1 {
		client = ip.Unmap().String()
	}
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.attempts == nil {
		l.attempts = make(map[string]enrollWindow)
	}
	for key, window := range l.attempts {
		if !now.Before(window.start.Add(time.Minute)) {
			delete(l.attempts, key)
		}
	}
	window, exists := l.attempts[client]
	if !exists {
		if len(l.attempts) >= 4096 {
			return false
		}
		window.start = now
	}
	// Two endpoints x five checks x up to three attempts on MEB 503s = 30 (audit 2026-10-29-10, D12).
	limit := l.limit
	if limit <= 0 {
		limit = 30
	}
	if window.count >= limit {
		return false
	}
	window.count++
	l.attempts[client] = window
	return true
}

func (s *Server) handleProbeBlob(w http.ResponseWriter, r *http.Request) {
	name := r.PathValue("name")
	spec, ok := probeBlobs[name]
	if !ok {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	if !s.blob.allow(r, s.now()) {
		w.Header().Set("Retry-After", "60")
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	spec.once.Do(func() {
		body := &probeBlobReader{name: name, spec: spec}
		hash := sha256.New()
		_, _ = io.Copy(hash, body)
		spec.digest = hex.EncodeToString(hash.Sum(nil))
	})
	w.Header().Set("Content-Type", spec.contentType)
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("X-TP-SHA256", spec.digest)
	http.ServeContent(w, r, name, time.Time{}, &probeBlobReader{name: name, spec: spec})
}
