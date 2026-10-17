//go:build !windows

package identity

import "os"

func syncDir(dir string) {
	if d, err := os.Open(dir); err == nil {
		_ = d.Sync()
		_ = d.Close()
	}
}

func isChmodUnsupported(error) bool { return false }
