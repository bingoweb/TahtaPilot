//go:build linux

package board

import "syscall"

// diskFreeMB reports the space an unprivileged user can still write under path, in MiB.
func diskFreeMB(path string) (int64, bool) {
	var st syscall.Statfs_t
	if err := syscall.Statfs(path, &st); err != nil {
		return 0, false
	}
	return int64(st.Bavail) * int64(st.Bsize) / (1 << 20), true
}
