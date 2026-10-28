package board

import (
	"context"
	"errors"
	"reflect"
	"strings"
	"testing"
	"time"
)

func fakeLoginctl(seat, session string, calls *[][]string) func(context.Context, ...string) ([]byte, error) {
	return func(_ context.Context, args ...string) ([]byte, error) {
		*calls = append(*calls, args)
		if args[0] == "show-seat" {
			return []byte(seat), nil
		}
		return []byte(session), nil
	}
}

const goodSession = "User=1000\nType=x11\nClass=user\nActive=yes\nRemote=no\nState=active\n"

func TestActiveSessionPolicy(t *testing.T) {
	var calls [][]string
	p := ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", goodSession, &calls)}
	if err := p.Check(1000); err != nil {
		t.Fatal(err)
	}
	want := [][]string{{"show-seat", "seat0", "--property=ActiveSession"},
		{"show-session", "3", "--property=User", "--property=Type", "--property=Class", "--property=Active", "--property=Remote", "--property=State"}}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("calls %v", calls)
	}
	if p.Check(1001) == nil || p.Check(-1) == nil {
		t.Fatal("other uid accepted")
	}
	for _, seat := range []string{"", "ActiveSession=\n"} {
		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl(seat, goodSession, new([][]string))}).ActiveUID(); !errors.Is(err, ErrNoActiveSession) {
			t.Fatalf("seat %q: %v", seat, err)
		}
	}
	for _, bad := range []string{"Type=wayland", "Class=greeter", "Active=no", "Remote=yes", "State=online"} {
		k := strings.SplitN(bad, "=", 2)[0]
		s := strings.Replace(goodSession, k+"="+map[string]string{"Type": "x11", "Class": "user", "Active": "yes", "Remote": "no", "State": "active"}[k], bad, 1)
		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", s, new([][]string))}).ActiveUID(); !errors.Is(err, ErrNoActiveSession) {
			t.Fatalf("%s: %v", bad, err)
		}
	}
	for _, s := range []string{"User=abc\nType=x11\nClass=user\nActive=yes\nRemote=no\nState=active", goodSession + "User=0\n", "garbage", "User=1000\n"} {
		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", s, new([][]string))}).ActiveUID(); err == nil {
			t.Fatalf("%q accepted", s)
		}
	}
	var c2 [][]string
	if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=-x\n", goodSession, &c2)}).ActiveUID(); err == nil || len(c2) != 1 {
		t.Fatalf("bad id: %v %v", err, c2)
	}
	block := func(ctx context.Context, _ ...string) ([]byte, error) { <-ctx.Done(); return nil, ctx.Err() }
	start := time.Now()
	if _, err := (ActiveSessionPolicy{Run: block, Timeout: 50 * time.Millisecond}).ActiveUID(); err == nil || time.Since(start) > time.Second {
		t.Fatalf("timeout: %v", err)
	}
}
