package server

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

func loadServerKey(dbPath string, now time.Time) (*identity.Identity, error) {
	path := filepath.Join(filepath.Dir(dbPath), "server_key.json")
	key, err := readServerKey(path)
	if err == nil {
		return key, nil
	}
	if !errors.Is(err, os.ErrNotExist) {
		return nil, err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return nil, fmt.Errorf("create key directory: %w", err)
	}
	key, err = identity.Generate(now)
	if err != nil {
		return nil, err
	}
	tmp, err := os.CreateTemp(filepath.Dir(path), ".server-key-*")
	if err != nil {
		return nil, fmt.Errorf("create key temporary file: %w", err)
	}
	defer func() { _ = os.Remove(tmp.Name()) }()
	if err := tmp.Close(); err != nil {
		return nil, fmt.Errorf("close key temporary file: %w", err)
	}
	if err := identity.Save(tmp.Name(), key); err != nil {
		return nil, fmt.Errorf("save server key: %w", err)
	}
	// Publishing a hard link is atomic and cannot overwrite another startup's key.
	if err := os.Link(tmp.Name(), path); err != nil {
		if errors.Is(err, os.ErrExist) {
			return readServerKey(path)
		}
		return nil, fmt.Errorf("publish server key: %w", err)
	}
	if dir, err := os.Open(filepath.Dir(path)); err == nil {
		_ = dir.Sync()
		_ = dir.Close()
	}
	return key, nil
}

func readServerKey(path string) (*identity.Identity, error) {
	info, err := os.Lstat(path)
	if err != nil {
		return nil, fmt.Errorf("stat server key: %w", err)
	}
	if !info.Mode().IsRegular() {
		return nil, fmt.Errorf("server key must be a regular file")
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0600 {
		return nil, fmt.Errorf("server key permissions must be 0600")
	}
	key, err := identity.Load(path)
	if err != nil {
		return nil, fmt.Errorf("load server key: %w", err)
	}
	return key, nil
}
