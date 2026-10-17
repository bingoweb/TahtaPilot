package server

import (
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestServerKeyRejectsUnsafeFileOnLinux(t *testing.T) {
	t.Parallel()
	for _, symlink := range []bool{false, true} {
		t.Run(map[bool]string{false: "permissions", true: "symlink"}[symlink], func(t *testing.T) {
			dir := t.TempDir()
			db := filepath.Join(dir, "server.db")
			key := filepath.Join(dir, "server_key.json")
			if _, err := loadServerKey(db, time.Now()); err != nil {
				t.Fatal(err)
			}
			if symlink {
				target := filepath.Join(dir, "moved-key.json")
				if err := os.Rename(key, target); err != nil {
					t.Fatal(err)
				}
				if err := os.Symlink(target, key); err != nil {
					t.Fatal(err)
				}
			} else {
				if err := os.Chmod(key, 0644); err != nil {
					t.Fatal(err)
				}
			}
			if _, err := loadServerKey(db, time.Now()); err == nil {
				t.Fatal("unsafe server key accepted")
			}
		})
	}
}
