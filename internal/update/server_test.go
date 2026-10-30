package update

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

type serverUpdateRunner struct {
	calls int
}

func (r *serverUpdateRunner) Run(_ context.Context, name string, args ...string) (string, error) {
	if name != "systemctl" || len(args) != 2 || args[0] != "restart" || args[1] != "tahtapilot-server" {
		return "", fmt.Errorf("unexpected server update command %s %v", name, args)
	}
	r.calls++
	return "", nil
}

type serverUpdateFixture struct {
	t         *testing.T
	dir       string
	active    atomic.Value
	healthy   func(string) bool
	binary    []byte
	archive   []byte
	manifest  []byte
	signature []byte
	runner    *serverUpdateRunner
	updater   *ServerUpdater
}

func testWebArchive(t *testing.T, filename string) []byte {
	t.Helper()
	var buf bytes.Buffer
	gz := gzip.NewWriter(&buf)
	tarWriter := tar.NewWriter(gz)
	if err := tarWriter.WriteHeader(&tar.Header{Name: "./", Mode: 0755, Typeflag: tar.TypeDir}); err != nil {
		t.Fatal(err)
	}
	payload := []byte("<html>TahtaPilot</html>")
	if err := tarWriter.WriteHeader(&tar.Header{Name: filename, Mode: 0644, Size: int64(len(payload)), Typeflag: tar.TypeReg}); err != nil {
		t.Fatal(err)
	}
	if _, err := tarWriter.Write(payload); err != nil {
		t.Fatal(err)
	}
	if err := tarWriter.Close(); err != nil {
		t.Fatal(err)
	}
	if err := gz.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func newServerUpdateFixture(t *testing.T) *serverUpdateFixture {
	t.Helper()
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	f := &serverUpdateFixture{
		t: t, dir: t.TempDir(), binary: []byte("new server binary"),
		archive: testWebArchive(t, "index.html"), runner: &serverUpdateRunner{},
	}
	f.active.Store("0.022")
	f.healthy = func(string) bool { return true }
	key := filepath.Join(f.dir, "release-key.pub")
	if err := os.WriteFile(key, []byte(base64.RawURLEncoding.EncodeToString(pub)+"\n"), 0600); err != nil {
		t.Fatal(err)
	}
	m := testManifest("0.023")
	m.Server = mustTestAsset(t, ReleaseAsset{File: "tahtapilot-server_0.023_linux_amd64",
		SHA256: testDigest(f.binary), Size: int64(len(f.binary))})
	m.Web = mustTestAsset(t, ReleaseAsset{File: "tahtapilot-web_0.023.tar.gz",
		SHA256: testDigest(f.archive), Size: int64(len(f.archive))})
	f.manifest, err = json.Marshal(m)
	if err != nil {
		t.Fatal(err)
	}
	f.signature = []byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(priv, f.manifest)) + "\n")
	httpServer := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/manifest.json":
			_, _ = w.Write(f.manifest)
		case "/manifest.json.sig":
			_, _ = w.Write(f.signature)
		case "/v0.023/tahtapilot-server_0.023_linux_amd64":
			_, _ = w.Write(f.binary)
		case "/v0.023/tahtapilot-web_0.023.tar.gz":
			_, _ = w.Write(f.archive)
		case "/healthz":
			active := f.active.Load().(string)
			if f.healthy(active) {
				_ = json.NewEncoder(w).Encode(map[string]any{
					"product": "tahtapilot", "version": active,
				})
			} else {
				http.Error(w, "unhealthy", http.StatusServiceUnavailable)
			}
		default:
			http.NotFound(w, r)
		}
	}))
	t.Cleanup(httpServer.Close)
	root := filepath.Join(f.dir, "server")
	if err := os.MkdirAll(filepath.Join(root, "releases", "0.022", "web"), 0755); err != nil {
		t.Fatal(err)
	}
	f.updater = &ServerUpdater{
		Client: httpServer.Client(), Runner: f.runner, RootDir: root, KeyPath: key,
		Source: Source{Manifest: httpServer.URL + "/manifest.json",
			Signature: httpServer.URL + "/manifest.json.sig", PackageBase: httpServer.URL, TagDir: true},
		HealthURL:     httpServer.URL + "/healthz",
		HealthTimeout: 100 * time.Millisecond,
		Sleep:         func(context.Context, time.Duration) error { return nil },
		Current:       func() (string, error) { return f.active.Load().(string), nil },
		Switch:        func(v string) error { f.active.Store(v); return nil },
	}
	return f
}

func mustTestAsset(t *testing.T, asset ReleaseAsset) json.RawMessage {
	t.Helper()
	raw, err := json.Marshal(asset)
	if err != nil {
		t.Fatal(err)
	}
	return raw
}

func testDigest(data []byte) string {
	hash := sha256.Sum256(data)
	return hex.EncodeToString(hash[:])
}

func TestServerUpdateSwapsAndChecksHealth(t *testing.T) {
	f := newServerUpdateFixture(t)
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	if f.active.Load().(string) != "0.023" || f.runner.calls != 1 {
		t.Fatalf("active=%q, restarts=%d", f.active.Load().(string), f.runner.calls)
	}
	binary, err := os.ReadFile(filepath.Join(f.updater.RootDir, "releases", "0.023", "tahtapilot-server"))
	if err != nil || !bytes.Equal(binary, f.binary) {
		t.Fatalf("server release file = %q, %v", binary, err)
	}
	html, err := os.ReadFile(filepath.Join(f.updater.RootDir, "releases", "0.023", "web", "index.html"))
	if err != nil || string(html) != "<html>TahtaPilot</html>" {
		t.Fatalf("web bundle missing or changed: %q, %v", html, err)
	}
	if err := f.updater.Round(context.Background()); err != nil || f.runner.calls != 1 {
		t.Fatalf("same version must not restart: calls=%d error=%v", f.runner.calls, err)
	}
}

func TestServerUpdateRollsBack(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.healthy = func(v string) bool { return v == "0.022" }
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unhealthy new release was accepted")
	}
	if f.active.Load().(string) != "0.022" || f.runner.calls != 2 {
		t.Fatalf("rollback not restored: active=%q restarts=%d", f.active.Load().(string), f.runner.calls)
	}
}

func TestServerUpdateKeepsThree(t *testing.T) {
	f := newServerUpdateFixture(t)
	for _, version := range []string{"0.020", "0.021"} {
		if err := os.MkdirAll(filepath.Join(f.updater.RootDir, "releases", version), 0755); err != nil {
			t.Fatal(err)
		}
	}
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	names, err := os.ReadDir(filepath.Join(f.updater.RootDir, "releases"))
	if err != nil {
		t.Fatal(err)
	}
	if len(names) != 3 || names[0].Name() != "0.021" || names[1].Name() != "0.022" || names[2].Name() != "0.023" {
		t.Fatalf("expected latest three releases, got %v", names)
	}
}

func TestWebBundleRejectsTraversal(t *testing.T) {
	for _, name := range []string{"../outside.txt", "/tmp/absolute.txt", "folder/../../outside.txt"} {
		t.Run(strings.ReplaceAll(name, "/", "_"), func(t *testing.T) {
			dir := t.TempDir()
			archive := testWebArchive(t, name)
			if err := extractWebBundle(bytes.NewReader(archive), filepath.Join(dir, "web")); err == nil {
				t.Fatal("traversal entry accepted")
			}
			if _, err := os.Stat(filepath.Join(dir, "outside.txt")); !errors.Is(err, os.ErrNotExist) {
				t.Fatalf("archive escaped target: %v", err)
			}
		})
	}
}
