//go:build windows

package identity

// Windows is a development platform only; directory fsync and POSIX modes
// are not meaningful there.
func syncDir(string) {}

func isChmodUnsupported(error) bool { return true }
