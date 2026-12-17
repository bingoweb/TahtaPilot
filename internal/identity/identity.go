// Package identity creates, persists and loads Ed25519 identity files: the
// server's key, in the same format as the board's identity.json (tp-signing).
package identity

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"time"
)

const fileVersion = 1

// Identity is a long-lived signing key.
type Identity struct {
	Private   ed25519.PrivateKey
	Public    ed25519.PublicKey
	CreatedAt time.Time
}

type fileFormat struct {
	Version   int       `json:"version"`
	Seed      string    `json:"seed"` // base64 std, 32 bytes
	CreatedAt time.Time `json:"createdAt"`
}

// PublicKeyBase64 returns the raw public key, base64url without padding.
func (id *Identity) PublicKeyBase64() string {
	return base64.RawURLEncoding.EncodeToString(id.Public)
}

// Generate creates a fresh identity in memory.
func Generate(now time.Time) (*Identity, error) {
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return nil, fmt.Errorf("generate ed25519 key: %w", err)
	}
	return &Identity{Private: priv, Public: pub, CreatedAt: now.UTC()}, nil
}

// Load reads an identity file. Returns os.ErrNotExist (wrapped) when absent.
func Load(path string) (*Identity, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("read identity: %w", err)
	}
	var f fileFormat
	if err := json.Unmarshal(data, &f); err != nil {
		return nil, fmt.Errorf("parse identity: %w", err)
	}
	if f.Version != fileVersion {
		return nil, fmt.Errorf("unsupported identity version %d", f.Version)
	}
	seed, err := base64.StdEncoding.DecodeString(f.Seed)
	if err != nil || len(seed) != ed25519.SeedSize {
		return nil, errors.New("identity seed is corrupt")
	}
	priv := ed25519.NewKeyFromSeed(seed)
	return &Identity{Private: priv, Public: priv.Public().(ed25519.PublicKey), CreatedAt: f.CreatedAt}, nil
}

// Save writes the identity atomically with mode 0600.
func Save(path string, id *Identity) error {
	data, err := json.MarshalIndent(fileFormat{
		Version:   fileVersion,
		Seed:      base64.StdEncoding.EncodeToString(id.Private.Seed()),
		CreatedAt: id.CreatedAt,
	}, "", "  ")
	if err != nil {
		return err
	}
	return WriteFileAtomic(path, data, 0o600)
}

// WriteFileAtomic writes data to a temp file in the same directory, fsyncs it,
// renames it over path and fsyncs the directory (best effort on non-Linux).
func WriteFileAtomic(path string, data []byte, perm os.FileMode) error {
	dir := filepath.Dir(path)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return fmt.Errorf("create dir: %w", err)
	}
	tmp, err := os.CreateTemp(dir, ".tmp-"+filepath.Base(path)+"-*")
	if err != nil {
		return fmt.Errorf("create temp: %w", err)
	}
	tmpName := tmp.Name()
	cleanup := func() { _ = os.Remove(tmpName) }

	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		cleanup()
		return fmt.Errorf("write temp: %w", err)
	}
	if err := tmp.Chmod(perm); err != nil && !isChmodUnsupported(err) {
		tmp.Close()
		cleanup()
		return fmt.Errorf("chmod temp: %w", err)
	}
	if err := tmp.Sync(); err != nil {
		tmp.Close()
		cleanup()
		return fmt.Errorf("sync temp: %w", err)
	}
	if err := tmp.Close(); err != nil {
		cleanup()
		return fmt.Errorf("close temp: %w", err)
	}
	if err := os.Rename(tmpName, path); err != nil {
		cleanup()
		return fmt.Errorf("rename: %w", err)
	}
	syncDir(dir)
	return nil
}
