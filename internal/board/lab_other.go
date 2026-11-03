//go:build !linux

package board

func diskFreeMB(string) (int64, bool) { return 0, false }
