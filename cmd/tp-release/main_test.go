package main

import (
	"bytes"
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/update"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

func TestKeygenWritesPrivateOnlyToFile(t *testing.T) {
	path := filepath.Join(t.TempDir(), "signing.seed")
	var stdout bytes.Buffer
	if err := runCommand([]string{"keygen", "-out", path}, func(string) string { return "" }, &stdout, time.Now); err != nil {
		t.Fatal(err)
	}
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	seedText := string(raw)
	seed, err := base64.RawURLEncoding.Strict().DecodeString(seedText)
	if err != nil || len(seed) != ed25519.SeedSize ||
		base64.RawURLEncoding.EncodeToString(seed) != seedText {
		t.Fatalf("private key seed invalid: %v", err)
	}
	pub := ed25519.NewKeyFromSeed(seed).Public().(ed25519.PublicKey)
	want := base64.RawURLEncoding.EncodeToString(pub) + "\n"
	if stdout.String() != want || strings.Contains(stdout.String(), seedText) {
		t.Fatal("stdout must contain exactly the public key")
	}
	if runtime.GOOS == "linux" {
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		if info.Mode().Perm() != 0600 {
			t.Fatalf("seed permissions = %04o, want 0600", info.Mode().Perm())
		}
	}
}

func TestNextVersion(t *testing.T) {
	for _, tc := range []struct {
		last, message, want string
		wantErr             bool
	}{
		{"none", "First code release\n\nCard: 1.1\n", "0.001", false},
		{"0.014", "Bug fix\n\nCard: D3\n", "0.015", false},
		{"0.014", "Feature\n\nCard: 2.3\n", "0.020", false},
		{"0.020", "Next feature\n\nCard: 2.4\n", "0.030", false},
		{"0.999", "Fix\n\nCard: D1\n", "1.000", false},
		{"0.014", "School release\n\nSürüm: 1.000\nCard: D3\n", "1.000", false},
		{"0.014", "Sürüm: 0.010\nCard: D3\n", "", true},
	} {
		got, err := nextVersion(tc.last, tc.message)
		if (err != nil) != tc.wantErr || (!tc.wantErr && got != tc.want) {
			t.Errorf("last %q, message %q: got %q, err %v, want %q err=%v", tc.last, tc.message, got, err, tc.want, tc.wantErr)
		}
	}
}

func TestSignProducesVerifiableManifest(t *testing.T) {
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	seed := base64.RawURLEncoding.EncodeToString(priv.Seed())
	dir := t.TempDir()
	deb := filepath.Join(dir, "tahtapilot_0.023_amd64.deb")
	if err := os.WriteFile(deb, []byte("fixed deb bytes"), 0600); err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(dir, "out")
	commit := strings.Repeat("a", 40)
	now := time.Date(2026, 10, 30, 11, 0, 0, 0, time.UTC)
	var stdout bytes.Buffer
	if err := runCommand([]string{"sign", "-key-env", "TP_RELEASE_SIGNING_KEY", "-deb", deb,
		"-version", "0.023", "-commit", commit, "-rollout", "100", "-out", out},
		func(name string) string {
			if name == "TP_RELEASE_SIGNING_KEY" {
				return seed
			}
			return ""
		}, &stdout, func() time.Time { return now }); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(stdout.String(), seed) {
		t.Fatal("private key printed")
	}
	raw, err := os.ReadFile(filepath.Join(out, "manifest.json"))
	if err != nil {
		t.Fatal(err)
	}
	sig, err := os.ReadFile(filepath.Join(out, "manifest.json.sig"))
	if err != nil {
		t.Fatal(err)
	}
	manifest, err := update.VerifyManifest(raw, sig, pub)
	if err != nil {
		t.Fatal(err)
	}
	if manifest.Version != "0.023" || manifest.Codename != version.Codename("0.023") ||
		manifest.Tag != "v0.023" || manifest.Commit != commit || manifest.Deb != filepath.Base(deb) ||
		manifest.Size != int64(len("fixed deb bytes")) || manifest.Rollout != 100 ||
		manifest.PublishedAt != now.Format(time.RFC3339) {
		t.Fatalf("wrong signed manifest: %+v", manifest)
	}
}
