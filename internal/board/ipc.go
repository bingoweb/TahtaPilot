package board

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

// IPC framing (docs/PROTOCOL.md §8): newline-delimited JSON over a Unix
// socket, one frame per line, at most MaxFrameBytes per line.
const MaxFrameBytes = 64 * 1024

const (
	// MaxSnapshotBytes leaves room for the other welcome fields in one frame.
	MaxSnapshotBytes = 60 * 1024
	// SnapshotFile is the last persisted BoardState inside StateDir.
	SnapshotFile = "state.json"
	// IPCWriteTimeout bounds one frame write; a shell that stops reading is dropped.
	IPCWriteTimeout = 2 * time.Second
)

// Frame is one IPC message. T selects the meaning; other fields depend on T.
type Frame struct {
	T            string          `json:"t"`
	Version      string          `json:"version,omitempty"`      // welcome: daemon build version
	ShellVersion string          `json:"shellVersion,omitempty"` // hello
	BoardName    string          `json:"boardName,omitempty"`    // welcome
	Enrollment   string          `json:"enrollment,omitempty"`   // welcome: unregistered or registered
	Theme        json.RawMessage `json:"theme,omitempty"`        // welcome
	Snapshot     json.RawMessage `json:"snapshot,omitempty"`     // welcome, persist
	Origin       string          `json:"origin,omitempty"`       // intent
	Env          json.RawMessage `json:"env,omitempty"`          // intent, out
	PairingID    string          `json:"pairingId,omitempty"`    // decision
	Accept       *bool           `json:"accept,omitempty"`       // decision
	URL          string          `json:"url,omitempty"`          // invite
	ExpiresAt    int64           `json:"expiresAt,omitempty"`    // invite
	Paired       *bool           `json:"paired,omitempty"`       // welcome
	ClockOffset  *int64          `json:"clockOffsetMs,omitempty"`
	PdfPages     *int            `json:"pdfPages,omitempty"`
	Video        *bool           `json:"video,omitempty"`
	Audio        *bool           `json:"audio,omitempty"`
	ID           string          `json:"id,omitempty"`
	Kind         string          `json:"kind,omitempty"`
	Args         json.RawMessage `json:"args,omitempty"`
	Seq          int             `json:"seq,omitempty"`
	Last         bool            `json:"last,omitempty"`
	B64          string          `json:"b64,omitempty"`
	OK           bool            `json:"ok,omitempty"`
	Error        string          `json:"error,omitempty"`
	Data         json.RawMessage `json:"data,omitempty"`
	Level        string          `json:"level,omitempty"`
	Msg          string          `json:"msg,omitempty"`
	Screen       string          `json:"screen,omitempty"`
}

// PeerPolicy decides whether the process on the other end of the socket may
// act as the Sahne shell. uid is -1 where the platform cannot report it.
//
// Production policy (docs/SECURITY.md §5): ActiveSessionPolicy.Check — uid
// must equal the uid of the active, local X11 logind session on seat0.
type PeerPolicy func(uid int) error

// DenyAll rejects every peer (tests).
func DenyAll(uid int) error {
	return fmt.Errorf("peer uid %d rejected: active-session policy not implemented (faz-1)", uid)
}

// AllowAnyForDev is only for TP_DEV=1 local development.
func AllowAnyForDev(int) error { return nil }

// ShellHandler receives frames from a connected shell.
type ShellHandler interface {
	OnShellFrame(f Frame)
}

// IPCServer accepts a single Sahne shell connection at a time.
type IPCServer struct {
	Path             string
	Policy           PeerPolicy
	BoardName        string
	StateDir         string // holds SnapshotFile; "" disables snapshots
	Handler          ShellHandler
	Log              *slog.Logger
	OnHello          func(string) // records a validated local shell's version for selftest
	OnSelftestResult func(Frame)
	OnLabHello       func(Frame)
	OnLabFrame       func(Frame)

	mu            sync.Mutex
	conn          net.Conn
	registered    bool
	greeted       bool // the current shell sent hello, so its stage listens
	clockOffsetMs int64
	clockKnown    bool
	ready         chan struct{} // optional startup notification for the daemon
}

// Serve listens until ctx is cancelled.
func (s *IPCServer) Serve(ctx context.Context) error {
	if err := os.MkdirAll(filepath.Dir(s.Path), 0o755); err != nil {
		return fmt.Errorf("ipc dir: %w", err)
	}
	_ = os.Remove(s.Path) // stale socket from a previous run
	ln, err := net.Listen("unix", s.Path)
	if err != nil {
		return fmt.Errorf("ipc listen: %w", err)
	}
	// 0666 on purpose: the shell runs as the (unknown) desktop user. File
	// permissions are NOT the gate; Policy (SO_PEERCRED + active logind
	// session) is, and it runs on every accepted connection (docs/SECURITY.md §5).
	_ = os.Chmod(s.Path, 0o666)
	if s.ready != nil {
		close(s.ready)
	}

	go func() {
		<-ctx.Done()
		_ = ln.Close()
	}()

	for {
		c, err := ln.Accept()
		if err != nil {
			if ctx.Err() != nil {
				return nil
			}
			return fmt.Errorf("ipc accept: %w", err)
		}
		go s.handle(ctx, c)
	}
}

// Send writes a frame to the connected shell.
func (s *IPCServer) Send(f Frame) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.writeLocked(f)
}

// ForwardIntent hands an intent envelope from the server to the shell.
// ErrShellOffline tells the caller to answer with a shell_offline ack.
func (s *IPCServer) ForwardIntent(origin string, env json.RawMessage) error {
	if origin != "controller" && origin != "system" {
		return fmt.Errorf("ipc: invalid intent origin %q", origin)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if !s.greeted {
		return ErrShellOffline // connected but the stage is not listening yet
	}
	return s.writeLocked(Frame{T: "intent", Origin: origin, Env: env})
}

// writeLocked writes one frame; a failed write closes the connection because
// a partial line would corrupt the stream. Caller holds s.mu.
func (s *IPCServer) writeLocked(f Frame) error {
	if s.conn == nil {
		return ErrShellOffline
	}
	if err := writeFrame(s.conn, f); err != nil {
		_ = s.conn.Close()
		s.conn = nil
		s.greeted = false
		return err
	}
	return nil
}

// Connected reports whether a shell is attached.
func (s *IPCServer) Connected() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.conn != nil
}

// ReadyForLab requires a validated shell that has already sent hello.
func (s *IPCServer) ReadyForLab() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.conn != nil && s.greeted
}

func (s *IPCServer) SetClockOffset(ms int64) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.clockOffsetMs, s.clockKnown = ms, true
	if s.conn != nil && s.greeted {
		_ = s.writeLocked(Frame{T: "clock", ClockOffset: &ms})
	}
}

// ErrShellOffline maps to protocol.CodeShellOffline.
var ErrShellOffline = errors.New("sahne shell not connected")

func (s *IPCServer) welcomeLocked() Frame {
	state := "unregistered"
	if s.registered {
		state = "registered"
	}
	f := Frame{T: "welcome", Version: version.Version, BoardName: s.BoardName, Enrollment: state, Snapshot: s.loadSnapshot()}
	if s.clockKnown {
		ms := s.clockOffsetMs
		f.ClockOffset = &ms
	}
	if s.StateDir != "" {
		_, err := os.Stat(filepath.Join(s.StateDir, "owner.json"))
		paired := err == nil
		f.Paired = &paired
	}
	return f
}

// MarkPaired persists the successful board approval and notifies the attached shell.
func (s *IPCServer) MarkPaired() error {
	if s.StateDir == "" {
		return fmt.Errorf("ipc state directory missing")
	}
	if err := identity.WriteFileAtomic(filepath.Join(s.StateDir, "owner.json"), []byte("{\"paired\":true}\n"), 0o600); err != nil {
		return err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.conn != nil {
		return s.writeLocked(s.welcomeLocked())
	}
	return nil
}

// ForgetPaired removes the local owner flag and refreshes the connected shell.
func (s *IPCServer) ForgetPaired() error {
	if s.StateDir == "" {
		return fmt.Errorf("ipc state directory missing")
	}
	if err := os.Remove(filepath.Join(s.StateDir, "owner.json")); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.conn != nil {
		return s.writeLocked(s.welcomeLocked())
	}
	return nil
}

func (s *IPCServer) sendWelcome() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if err := s.writeLocked(s.welcomeLocked()); err != nil {
		return err
	}
	s.greeted = true
	return nil
}

func (s *IPCServer) markEnrolled() {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.registered = true
	if s.conn != nil {
		if err := s.writeLocked(s.welcomeLocked()); err != nil {
			s.Log.Warn("ipc enrollment notification failed", "err", err)
		}
	}
}

// validSnapshot accepts one JSON object of at most MaxSnapshotBytes, compacted.
func validSnapshot(raw []byte) ([]byte, bool) {
	if len(raw) > MaxSnapshotBytes {
		return nil, false
	}
	var buf bytes.Buffer
	if err := json.Compact(&buf, raw); err != nil || buf.Len() == 0 || buf.Bytes()[0] != '{' {
		return nil, false
	}
	return buf.Bytes(), true
}

// loadSnapshot returns the last persisted snapshot or nil. Caller holds s.mu.
func (s *IPCServer) loadSnapshot() json.RawMessage {
	if s.StateDir == "" {
		return nil
	}
	data, err := os.ReadFile(filepath.Join(s.StateDir, SnapshotFile))
	if errors.Is(err, os.ErrNotExist) {
		return nil
	}
	snap, ok := validSnapshot(bytes.TrimSpace(data))
	if err != nil || !ok {
		s.Log.Warn("state snapshot ignored")
		return nil
	}
	return snap
}

func (s *IPCServer) persist(raw json.RawMessage) {
	snap, ok := validSnapshot(raw)
	if !ok {
		s.Log.Warn("ipc persist rejected", "bytes", len(raw))
		return
	}
	if s.StateDir == "" {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if err := identity.WriteFileAtomic(filepath.Join(s.StateDir, SnapshotFile), append(snap, '\n'), 0o600); err != nil {
		s.Log.Warn("state snapshot write failed", "err", err)
	}
}

func (s *IPCServer) handle(ctx context.Context, c net.Conn) {
	defer c.Close()
	stopClose := context.AfterFunc(ctx, func() { _ = c.Close() })
	defer stopClose()

	uid := peerUID(c)
	if err := s.Policy(uid); err != nil {
		s.Log.Warn("ipc peer rejected", "uid", uid, "err", err)
		return
	}

	s.mu.Lock()
	if s.conn != nil {
		s.mu.Unlock()
		s.Log.Warn("ipc second shell rejected", "uid", uid)
		return
	}
	s.conn = c
	s.greeted = false
	s.mu.Unlock()
	defer func() {
		s.mu.Lock()
		if s.conn == c {
			s.conn = nil
			s.greeted = false
		}
		s.mu.Unlock()
	}()

	sc := bufio.NewScanner(c)
	sc.Buffer(make([]byte, 4096), MaxFrameBytes)
	for sc.Scan() {
		if ctx.Err() != nil {
			return
		}
		var f Frame
		if err := json.Unmarshal(sc.Bytes(), &f); err != nil {
			s.Log.Warn("ipc bad frame", "err", err)
			return
		}
		switch f.T {
		case "hello":
			if err := s.sendWelcome(); err != nil {
				return
			}
			if s.OnLabHello != nil {
				s.OnLabHello(f)
			}
			if s.OnHello != nil {
				s.OnHello(f.ShellVersion)
			}
			continue
		case "persist":
			s.persist(f.Snapshot)
			continue
		case "selftest-stage-result":
			if s.OnSelftestResult != nil {
				s.OnSelftestResult(f)
			}
			continue
		case "lab-shot", "lab-result", "lab-console":
			if s.OnLabFrame != nil {
				s.OnLabFrame(f)
			}
			continue
		}
		if s.Handler != nil {
			s.Handler.OnShellFrame(f)
		}
	}
}

func writeFrame(c net.Conn, f Frame) error {
	data, err := json.Marshal(f)
	if err != nil {
		return err
	}
	if len(data) >= MaxFrameBytes {
		return fmt.Errorf("ipc frame too large: %d bytes", len(data))
	}
	if err := c.SetWriteDeadline(time.Now().Add(IPCWriteTimeout)); err != nil {
		return err
	}
	_, err = c.Write(append(data, '\n'))
	return err
}
