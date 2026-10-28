package board

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os/exec"
	"strconv"
	"strings"
	"time"
)

// LoginctlPath is the systemd CLI the daemon asks for the active seat session.
// systemd marks /run/systemd/seats/* as private ("Do not parse"), so the
// policy uses logind's public interface instead (P-2).
const LoginctlPath = "/usr/bin/loginctl"

// ErrNoActiveSession means seat0 has no active, local X11 user session.
var ErrNoActiveSession = errors.New("no active local graphical session on seat0")

const maxLoginctlOutput = 4096

// ActiveSessionPolicy admits only the uid of the active, local X11 user
// session on seat0 (docs/SECURITY.md §5). Every failure rejects the peer.
type ActiveSessionPolicy struct {
	// Run executes loginctl with args and returns its stdout. nil runs LoginctlPath.
	Run func(ctx context.Context, args ...string) ([]byte, error)
	// Timeout bounds both loginctl calls together. 0 means 2 s.
	Timeout time.Duration
}

// Check is a PeerPolicy.
func (p ActiveSessionPolicy) Check(uid int) error {
	if uid < 0 {
		return fmt.Errorf("peer uid unavailable")
	}
	active, err := p.ActiveUID()
	if err != nil {
		return err
	}
	if uid != active {
		return fmt.Errorf("peer uid %d is not the active session uid %d", uid, active)
	}
	return nil
}

// ActiveUID returns the uid of the active, local X11 user session on seat0.
func (p ActiveSessionPolicy) ActiveUID() (int, error) {
	timeout := p.Timeout
	if timeout <= 0 {
		timeout = 2 * time.Second
	}
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	run := p.Run
	if run == nil {
		run = runLoginctl
	}

	out, err := run(ctx, "show-seat", "seat0", "--property=ActiveSession")
	if err != nil {
		return -1, fmt.Errorf("loginctl show-seat: %w", err)
	}
	if len(bytes.TrimSpace(out)) == 0 { // loginctl may omit an empty property
		return -1, ErrNoActiveSession
	}
	seat, err := parseLoginctlProperties(out, "ActiveSession")
	if err != nil {
		return -1, err
	}
	id := seat["ActiveSession"]
	if id == "" {
		return -1, ErrNoActiveSession
	}
	if !validSessionID(id) {
		return -1, fmt.Errorf("loginctl: invalid session id")
	}

	out, err = run(ctx, "show-session", id,
		"--property=User", "--property=Type", "--property=Class",
		"--property=Active", "--property=Remote", "--property=State")
	if err != nil {
		return -1, fmt.Errorf("loginctl show-session: %w", err)
	}
	s, err := parseLoginctlProperties(out, "User", "Type", "Class", "Active", "Remote", "State")
	if err != nil {
		return -1, err
	}
	if s["Type"] != "x11" || s["Class"] != "user" || s["Active"] != "yes" ||
		s["Remote"] != "no" || s["State"] != "active" {
		return -1, ErrNoActiveSession
	}
	uid, err := strconv.Atoi(s["User"])
	if err != nil || uid < 0 || strconv.Itoa(uid) != s["User"] {
		return -1, fmt.Errorf("loginctl: invalid session user")
	}
	return uid, nil
}

func runLoginctl(ctx context.Context, args ...string) ([]byte, error) {
	cmd := exec.CommandContext(ctx, LoginctlPath, append([]string{"--no-pager"}, args...)...)
	cmd.Env = []string{"LC_ALL=C"}
	var stdout bytes.Buffer
	cmd.Stdout = &stdout
	if err := cmd.Run(); err != nil {
		return nil, err
	}
	return stdout.Bytes(), nil
}

// parseLoginctlProperties accepts exactly the wanted Key=Value lines, each once.
func parseLoginctlProperties(out []byte, keys ...string) (map[string]string, error) {
	if len(out) > maxLoginctlOutput {
		return nil, fmt.Errorf("loginctl: output too large")
	}
	want := make(map[string]bool, len(keys))
	for _, k := range keys {
		want[k] = true
	}
	got := make(map[string]string, len(keys))
	for _, line := range strings.Split(strings.TrimRight(string(out), "\n"), "\n") {
		k, v, ok := strings.Cut(line, "=")
		if !ok || !want[k] {
			return nil, fmt.Errorf("loginctl: unexpected output line")
		}
		if _, dup := got[k]; dup {
			return nil, fmt.Errorf("loginctl: duplicate property %s", k)
		}
		got[k] = v
	}
	for _, k := range keys {
		if _, ok := got[k]; !ok {
			return nil, fmt.Errorf("loginctl: missing property %s", k)
		}
	}
	return got, nil
}

func validSessionID(id string) bool {
	if len(id) > 64 {
		return false
	}
	for _, r := range id {
		if !(r >= 'a' && r <= 'z' || r >= 'A' && r <= 'Z' || r >= '0' && r <= '9') {
			return false
		}
	}
	return true
}
