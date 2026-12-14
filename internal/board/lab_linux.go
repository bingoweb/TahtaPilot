//go:build linux

package board

import (
	"context"
	"errors"
	"os/exec"
	"strconv"
	"syscall"
	"time"
)

func runJournal(ctx context.Context, lines int) ([]byte, error) {
	tctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	out, err := exec.CommandContext(tctx, "journalctl",
		"--unit=tahtapilotd.service", "--unit=tahtapilot-update.service", "--unit=tahtapilot-system-update.service",
		"--boot", "--no-pager", "--output=short-iso", "--lines="+strconv.Itoa(lines)).Output()
	if errors.Is(tctx.Err(), context.DeadlineExceeded) {
		return nil, context.DeadlineExceeded
	}
	return out, err
}

// diskFreeMB reports the space an unprivileged user can still write under path, in MiB.
func diskFreeMB(path string) (int64, bool) {
	var st syscall.Statfs_t
	if err := syscall.Statfs(path, &st); err != nil {
		return 0, false
	}
	return int64(st.Bavail) * int64(st.Bsize) / (1 << 20), true
}
