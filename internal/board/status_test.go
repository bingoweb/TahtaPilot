package board

import (
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/version"
)

func TestStatusWritesVersion(t *testing.T) {
	path := filepath.Join(t.TempDir(), "run", "status.json")
	now := time.Unix(1793333333, 0)
	if err := WriteStatus(path, now); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var got struct {
		Version string `json:"version"`
		At      int64  `json:"at"`
	}
	if err := json.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	if got.Version != version.Version || got.At != now.Unix() {
		t.Fatalf("status = %+v", got)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0644 {
		t.Fatalf("status permissions = %o", info.Mode().Perm())
	}
}
