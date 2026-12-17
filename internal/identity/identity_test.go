package identity

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"
)

func TestSavedIdentityLoadsBack(t *testing.T) {
	path := filepath.Join(t.TempDir(), "state", "identity.json")
	first, err := Generate(time.Date(2026, 10, 17, 9, 0, 0, 0, time.UTC))
	if err != nil {
		t.Fatal(err)
	}
	if err := Save(path, first); err != nil {
		t.Fatal(err)
	}
	second, err := Load(path)
	if err != nil {
		t.Fatal(err)
	}
	if !first.Public.Equal(second.Public) || !first.CreatedAt.Equal(second.CreatedAt) {
		t.Fatal("identity changed across a save")
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	// POSIX modes are not meaningful on the Windows dev platform.
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0o600 {
		t.Fatalf("identity mode = %v, want 0600", info.Mode().Perm())
	}
}

func TestCorruptIdentityIsAnError(t *testing.T) {
	path := filepath.Join(t.TempDir(), "identity.json")
	if err := os.WriteFile(path, []byte(`{"version":1,"seed":"bm9wZQ=="}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := Load(path); err == nil {
		t.Fatal("corrupt identity must be an error")
	}
}

// contracts/fixtures/signing/identity.json is read by the Rust board crates
// too: both must derive the same key as signing/vectors.json's board key.
func TestIdentityFixture(t *testing.T) {
	id, err := Load(filepath.Join("..", "..", "contracts", "fixtures", "signing", "identity.json"))
	if err != nil {
		t.Fatal(err)
	}
	if got := id.PublicKeyBase64(); got != "A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg" {
		t.Fatalf("public key %s", got)
	}
}
