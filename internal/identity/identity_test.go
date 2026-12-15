package identity

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"
)

func TestLoadOrCreateIsStable(t *testing.T) {
	path := filepath.Join(t.TempDir(), "state", "identity.json")
	now := time.Date(2026, 10, 17, 9, 0, 0, 0, time.UTC)

	first, created, err := LoadOrCreate(path, now)
	if err != nil {
		t.Fatal(err)
	}
	if !created {
		t.Fatal("expected a new identity")
	}

	second, created, err := LoadOrCreate(path, now.Add(time.Hour))
	if err != nil {
		t.Fatal(err)
	}
	if created {
		t.Fatal("expected the persisted identity to be reused")
	}
	if !first.Public.Equal(second.Public) {
		t.Fatal("public key changed across loads")
	}
	if first.Fingerprint() != second.Fingerprint() || len(first.Fingerprint()) != 8 {
		t.Fatalf("unexpected fingerprint %q", first.Fingerprint())
	}
}

func TestCorruptIdentityIsNotReplaced(t *testing.T) {
	path := filepath.Join(t.TempDir(), "identity.json")
	if err := os.WriteFile(path, []byte(`{"version":1,"seed":"bm9wZQ=="}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, _, err := LoadOrCreate(path, time.Now()); err == nil {
		t.Fatal("corrupt identity must be an error, not silently regenerated")
	}
}

func TestIdentityFileMode(t *testing.T) {
	if runtime.GOOS == "windows" {
		return // POSIX modes are not meaningful on the Windows dev platform.
	}
	path := filepath.Join(t.TempDir(), "identity.json")
	if _, _, err := LoadOrCreate(path, time.Now()); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if info.Mode().Perm() != 0o600 {
		t.Fatalf("identity mode = %v, want 0600", info.Mode().Perm())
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
	if got := id.Fingerprint(); got != "56475aa7" {
		t.Fatalf("fingerprint %q", got)
	}
}
