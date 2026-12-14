//go:build !linux

package board

import "context"

var runJournal func(context.Context, int) ([]byte, error)

func diskFreeMB(string) (int64, bool) { return 0, false }

func (s *labService) health() map[string]int64 { return nil }
