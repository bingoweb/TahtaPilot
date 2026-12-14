//go:build linux

package board

import (
	"encoding/binary"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

func writeHealthFixture(t *testing.T, root, name, content string) {
	t.Helper()
	path := filepath.Join(root, name)
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0600); err != nil {
		t.Fatal(err)
	}
}

func TestBoardHealth(t *testing.T) {
	proc := t.TempDir()
	vault := t.TempDir()
	writeHealthFixture(t, proc, "self/status", "Uid:\t999\t999\t999\t999\nVmRSS:\t32768 kB\n")
	// Clock ticks are the native unsigned-long pairs from /proc/self/auxv.
	auxv := make([]byte, 4*(strconv.IntSize/8))
	if strconv.IntSize == 64 {
		binary.NativeEndian.PutUint64(auxv, 17)
		binary.NativeEndian.PutUint64(auxv[8:], 100)
	} else {
		binary.NativeEndian.PutUint32(auxv, 17)
		binary.NativeEndian.PutUint32(auxv[4:], 100)
	}
	writeHealthFixture(t, proc, "self/auxv", string(auxv))
	writeHealthFixture(t, proc, "uptime", "1000.50 1200.00\n")
	for _, fd := range []string{"0", "1", "2", "7"} {
		writeHealthFixture(t, proc, "self/fd/"+fd, "")
	}
	for _, p := range []struct {
		pid, comm       string
		uid, rss, ticks int
	}{
		{"11", "tahtapilot-sahn", 1000, 65536, 20000},
		{"12", "tahtapilot-sahn", 1000, 32768, 50000},
		{"13", "WebKitWebProces", 1000, 131072, 70000},
		{"14", "WebKitNetworkP", 1000, 16384, 70000},
		{"15", "tahtapilot-sahn", 1001, 524288, 100},
		{"16", "unrelated", 1000, 524288, 100},
	} {
		writeHealthFixture(t, proc, p.pid+"/comm", p.comm+"\n")
		writeHealthFixture(t, proc, p.pid+"/status", fmt.Sprintf("Uid:\t%d\t%d\t%d\t%d\nVmRSS:\t%d kB\n", p.uid, p.uid, p.uid, p.uid, p.rss))
		writeHealthFixture(t, proc, p.pid+"/stat", fmt.Sprintf("%s (%s) S%s %d 0\n", p.pid, p.comm, strings.Repeat(" 0", 18), p.ticks))
	}
	writeHealthFixture(t, vault, "one.pdf", strings.Repeat("x", 1<<20))
	writeHealthFixture(t, vault, "two.jpg", strings.Repeat("y", 2<<20))
	writeHealthFixture(t, vault, "pending.part", strings.Repeat("z", 1<<20))
	writeHealthFixture(t, vault, "nested/ignored.pdf", strings.Repeat("z", 1<<20))
	if err := os.Symlink(filepath.Join(vault, "one.pdf"), filepath.Join(vault, "link.pdf")); err != nil {
		t.Fatal(err)
	}
	want := map[string]int64{
		"daemonRssMB": 32, "shellRssMB": 240, "shellUptimeS": 800,
		"vaultMB": 3, "vaultFiles": 2, "openFds": 4,
	}
	if got := boardHealth(proc, vault, 1000); !maps.Equal(got, want) {
		t.Fatalf("health = %v, want %v", got, want)
	}

	writeHealthFixture(t, proc, "self/status", "Uid:\t999\t999\t999\t999\n")
	delete(want, "daemonRssMB")
	if got := boardHealth(proc, vault, 1000); !maps.Equal(got, want) {
		t.Fatalf("missing daemon VmRSS: health = %v, want %v", got, want)
	}
	writeHealthFixture(t, proc, "13/status", "Uid:\t1000\t1000\t1000\t1000\n")
	delete(want, "shellRssMB")
	if got := boardHealth(proc, vault, 1000); !maps.Equal(got, want) {
		t.Fatalf("missing shell VmRSS: health = %v, want %v", got, want)
	}
}
