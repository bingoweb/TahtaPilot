package board

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"os"
	"path/filepath"
	"sync"
)

// IPC framing (docs/PROTOCOL.md §8): newline-delimited JSON over a Unix
// socket, one frame per line, at most MaxFrameBytes per line.
const MaxFrameBytes = 64 * 1024

// Frame is one IPC message. T selects the meaning; other fields depend on T.
type Frame struct {
	T            string          `json:"t"`
	ShellVersion string          `json:"shellVersion,omitempty"` // hello
	BoardName    string          `json:"boardName,omitempty"`    // welcome
	Enrollment   string          `json:"enrollment,omitempty"`   // welcome: unregistered or registered
	Theme        json.RawMessage `json:"theme,omitempty"`        // welcome
	Snapshot     json.RawMessage `json:"snapshot,omitempty"`     // welcome, persist
	Origin       string          `json:"origin,omitempty"`       // intent
	Env          json.RawMessage `json:"env,omitempty"`          // intent, out
}

// PeerPolicy decides whether the process on the other end of the socket may
// act as the Sahne shell. uid is -1 where the platform cannot report it.
//
// Production policy (docs/SECURITY.md §5): uid must equal the uid of the
// active graphical logind session. TODO(faz-1): implement ActiveSessionPolicy.
type PeerPolicy func(uid int) error

// DenyAll is the safe default until the logind policy exists.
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
	Path      string
	Policy    PeerPolicy
	BoardName string
	Handler   ShellHandler
	Log       *slog.Logger

	mu         sync.Mutex
	conn       net.Conn
	registered bool
	ready      chan struct{} // optional startup notification for the daemon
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
	if s.conn == nil {
		return ErrShellOffline
	}
	return writeFrame(s.conn, f)
}

// Connected reports whether a shell is attached.
func (s *IPCServer) Connected() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.conn != nil
}

// ErrShellOffline maps to protocol.CodeShellOffline.
var ErrShellOffline = errors.New("sahne shell not connected")

func (s *IPCServer) welcomeLocked() Frame {
	state := "unregistered"
	if s.registered {
		state = "registered"
	}
	return Frame{T: "welcome", BoardName: s.BoardName, Enrollment: state}
}

func (s *IPCServer) sendWelcome() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.conn == nil {
		return ErrShellOffline
	}
	return writeFrame(s.conn, s.welcomeLocked())
}

func (s *IPCServer) markEnrolled() {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.registered = true
	if s.conn != nil {
		if err := writeFrame(s.conn, s.welcomeLocked()); err != nil {
			s.Log.Warn("ipc enrollment notification failed", "err", err)
		}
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
	s.mu.Unlock()
	defer func() {
		s.mu.Lock()
		if s.conn == c {
			s.conn = nil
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
		if f.T == "hello" {
			// TODO(faz-1): include theme and last persisted snapshot.
			if err := s.sendWelcome(); err != nil {
				return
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
	_, err = c.Write(append(data, '\n'))
	return err
}
