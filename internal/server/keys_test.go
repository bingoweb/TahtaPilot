package server

import (
	"os"
	"path/filepath"
	"runtime"
	"sync"
	"testing"
	"time"
)

func TestServerKeyStableAndPrivate(t *testing.T) {
	t.Parallel()
	path := filepath.Join(t.TempDir(), "nested", "server.db")
	const workers = 8
	keys := make(chan string, workers)
	var wg sync.WaitGroup
	for range workers {
		wg.Add(1)
		go func() {
			defer wg.Done()
			key, err := loadServerKey(path, time.Now())
			if err != nil {
				t.Error(err)
				return
			}
			keys <- key.PublicKeyBase64()
		}()
	}
	wg.Wait()
	close(keys)
	first := ""
	for key := range keys {
		if first == "" {
			first = key
		}
		if key != first {
			t.Fatal("concurrent startup changed server identity")
		}
	}
	if first == "" {
		t.Fatal("no persisted key")
	}
	keyPath := filepath.Join(filepath.Dir(path), "server_key.json")
	info, err := os.Stat(keyPath)
	if err != nil {
		t.Fatal(err)
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0600 {
		t.Fatalf("mode=%v", info.Mode().Perm())
	}
	if err := os.WriteFile(keyPath, []byte("corrupt"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := loadServerKey(path, time.Now()); err == nil {
		t.Fatal("corrupt server key was silently replaced")
	}
	data, err := os.ReadFile(keyPath)
	if err != nil || string(data) != "corrupt" {
		t.Fatal("corrupt key file overwritten")
	}
}
