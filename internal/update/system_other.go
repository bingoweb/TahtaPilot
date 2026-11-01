//go:build !linux

package update

import "errors"

func systemFreeBytes(string) (uint64, error) {
	return 0, errors.New("system free space requires Linux")
}
