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

	"github.com/taylansoylu/tahtapilot/internal/version"
)

type serverUpdateRunner struct {
	calls     int
	rustCalls int
	onRust    func()
}

func (r *serverUpdateRunner) Run(_ context.Context, name string, args ...string) (string, error) {
	if name == "systemctl" && len(args) == 2 && args[0] == "restart" && args[1] == "tahtapilot-sunucu" {
		r.rustCalls++
		if r.onRust != nil {
			r.onRust()
		}
		return "", nil
	}
	if name != "systemctl" || len(args) != 2 || args[0] != "restart" || args[1] != "tahtapilot-server" {
		return "", fmt.Errorf("unexpected server update command %s %v", name, args)
	}
	r.calls++
	return "", nil
}

type serverUpdateFixture struct {
	t             *testing.T
	dir           string
	active        atomic.Value
	healthy       func(string) bool
	binary        []byte
	archive       []byte
	manifest      []byte
	signature     []byte
	assetRequests atomic.Int64
	runner        *serverUpdateRunner
	updater       *ServerUpdater
	priv          ed25519.PrivateKey
	version       string
	rust          []byte
	rustActive    atomic.Value
	rustHealthy   func(string) bool
}

// withRust signs the release again with a Rust server in it and installs an
// older Rust server where the updater expects it.
func (f *serverUpdateFixture) withRust(url string) {
	t := f.t
	t.Helper()
	f.rust = []byte("new rust server")
	f.rustActive.Store("0.022")
	f.rustHealthy = func(string) bool { return true }
	var m Manifest
	if err := json.Unmarshal(f.manifest, &m); err != nil {
		t.Fatal(err)
	}
	m.RustServer = mustTestAsset(t, ReleaseAsset{File: "tahtapilot-sunucu_" + f.version + "_linux_amd64",
		SHA256: testDigest(f.rust), Size: int64(len(f.rust))})
	raw, err := json.Marshal(m)
	if err != nil {
		t.Fatal(err)
	}
	f.manifest = raw
	f.signature = []byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(f.priv, raw)) + "\n")
	f.updater.RustPath = filepath.Join(f.dir, "opt", "tahtapilot-sunucu")
	f.updater.RustHealthURL = url + "/rust-health"
	if err := os.MkdirAll(filepath.Dir(f.updater.RustPath), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(f.updater.RustPath, []byte("old rust server"), 0755); err != nil {
		t.Fatal(err)
	}
	f.runner.onRust = func() {
		running, _ := os.ReadFile(f.updater.RustPath)
		if bytes.Equal(running, f.rust) {
			f.rustActive.Store(f.version)
		} else {
			f.rustActive.Store("0.022")
		}
	}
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

func newServerUpdateFixture(t *testing.T, requestedVersion ...string) *serverUpdateFixture {
	t.Helper()
	releaseVersion := "0.023"
	if len(requestedVersion) > 0 {
		releaseVersion = requestedVersion[0]
	}
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	f := &serverUpdateFixture{
		t: t, dir: t.TempDir(), binary: []byte("new server binary"),
		archive: testWebArchive(t, "index.html"), runner: &serverUpdateRunner{},
		priv: priv, version: releaseVersion,
	}
	f.active.Store("0.022")
	f.healthy = func(string) bool { return true }
	key := filepath.Join(f.dir, "release-key.pub")
	if err := os.WriteFile(key, []byte(base64.RawURLEncoding.EncodeToString(pub)+"\n"), 0600); err != nil {
		t.Fatal(err)
	}
	m := testManifest(releaseVersion)
	m.Codename = version.Codename(releaseVersion)
	m.Server = mustTestAsset(t, ReleaseAsset{File: "tahtapilot-server_" + releaseVersion + "_linux_amd64",
		SHA256: testDigest(f.binary), Size: int64(len(f.binary))})
	m.Web = mustTestAsset(t, ReleaseAsset{File: "tahtapilot-web_" + releaseVersion + ".tar.gz",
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
		case "/v" + releaseVersion + "/tahtapilot-server_" + releaseVersion + "_linux_amd64":
			f.assetRequests.Add(1)
			_, _ = w.Write(f.binary)
		case "/v" + releaseVersion + "/tahtapilot-web_" + releaseVersion + ".tar.gz":
			f.assetRequests.Add(1)
			_, _ = w.Write(f.archive)
		case "/v" + releaseVersion + "/tahtapilot-sunucu_" + releaseVersion + "_linux_amd64":
			f.assetRequests.Add(1)
			_, _ = w.Write(f.rust)
		case "/rust-health":
			active := f.rustActive.Load().(string)
			if f.rustHealthy(active) {
				_ = json.NewEncoder(w).Encode(map[string]any{
					"product": "tahtapilot-sunucu", "version": active,
				})
			} else {
				http.Error(w, "unhealthy", http.StatusServiceUnavailable)
			}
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
	raw, err := os.ReadFile(filepath.Join(f.updater.RootDir, "state.json"))
	if err != nil || string(raw) != "{\"failedVersion\":\"0.023\"}\n" {
		t.Fatalf("failed release state was not saved atomically: %q, %v", raw, err)
	}
}

func TestServerUpdateSkipsFailedVersion(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.healthy = func(v string) bool { return v != "0.023" }
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unhealthy new release accepted")
	}
	raw, err := os.ReadFile(filepath.Join(f.updater.RootDir, "state.json"))
	if err != nil || string(raw) != "{\"failedVersion\":\"0.023\"}\n" {
		t.Fatalf("failedVersion not recorded: %q, %v", raw, err)
	}
	calls, assets := f.runner.calls, f.assetRequests.Load()
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatalf("failed release was not skipped: %v", err)
	}
	if f.runner.calls != calls || f.assetRequests.Load() != assets {
		t.Fatalf("failed release retried: restarts=%d asset requests=%d", f.runner.calls-calls, f.assetRequests.Load()-assets)
	}
	newer := newServerUpdateFixture(t, "0.024")
	newer.updater.RootDir = f.updater.RootDir
	newer.updater.Runner = f.runner
	newer.updater.Current = f.updater.Current
	newer.updater.Switch = f.updater.Switch
	newer.updater.HealthURL = f.updater.HealthURL
	if err := newer.updater.Round(context.Background()); err != nil {
		t.Fatalf("new release could not install after failed version: %v", err)
	}
	if got := f.active.Load().(string); got != "0.024" || f.runner.calls != calls+1 {
		t.Fatalf("new release not installed: active=%s restarts=%d", got, f.runner.calls-calls)
	}
	raw, err = os.ReadFile(filepath.Join(f.updater.RootDir, "state.json"))
	if err != nil || string(raw) != "{\"failedVersion\":\"0.023\"}\n" {
		t.Fatalf("new release must not clear the failed version: %q, %v", raw, err)
	}
}

func TestServerUpdateRejectsInvalidState(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.updater.StatePath = filepath.Join(f.dir, "custom-state.json")
	for _, raw := range []string{
		"not-json",
		"{}",
		"{\"failedVersion\":\"invalid\"}",
		"{\"failedVersion\":\"0.023\",\"extra\":true}",
	} {
		if err := os.WriteFile(f.updater.StatePath, []byte(raw), 0600); err != nil {
			t.Fatal(err)
		}
		if err := f.updater.Round(context.Background()); err == nil {
			t.Fatalf("invalid state %q accepted", raw)
		}
	}
	if err := os.Remove(f.updater.StatePath); err != nil {
		t.Fatal(err)
	}
	if err := os.Mkdir(f.updater.StatePath, 0700); err != nil {
		t.Fatal(err)
	}
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unreadable state directory accepted")
	}
	if f.assetRequests.Load() != 0 || f.runner.calls != 0 {
		t.Fatal("invalid state triggered an asset request or service restart")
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

func (f *serverUpdateFixture) url() string {
	return strings.TrimSuffix(f.updater.Source.Manifest, "/manifest.json")
}

func TestServerUpdateInstallsRustServer(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || !bytes.Equal(running, f.rust) {
		t.Fatalf("Rust server not installed: %q, %v", running, err)
	}
	previous, err := os.ReadFile(f.updater.RustPath + ".prev")
	if err != nil || string(previous) != "old rust server" {
		t.Fatalf("previous Rust server not kept: %q, %v", previous, err)
	}
	if f.active.Load().(string) != "0.023" || f.runner.calls != 1 || f.runner.rustCalls != 1 {
		t.Fatalf("active=%q restarts=%d rust restarts=%d", f.active.Load().(string), f.runner.calls, f.runner.rustCalls)
	}
}

func TestServerUpdateRestoresRustServer(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	f.rustHealthy = func(v string) bool { return v == "0.022" }
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unhealthy Rust server accepted")
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || string(running) != "old rust server" || f.rustActive.Load().(string) != "0.022" {
		t.Fatalf("previous Rust server not restored: %q, %v", running, err)
	}
	// The whole release goes back: Go too, and the version is not retried.
	if f.active.Load().(string) != "0.022" || f.runner.calls != 2 || f.runner.rustCalls != 2 {
		t.Fatalf("active=%q restarts=%d rust restarts=%d", f.active.Load().(string), f.runner.calls, f.runner.rustCalls)
	}
	raw, err := os.ReadFile(filepath.Join(f.updater.RootDir, "state.json"))
	if err != nil || string(raw) != "{\"failedVersion\":\"0.023\"}\n" {
		t.Fatalf("failed release not recorded: %q, %v", raw, err)
	}
}

func TestServerUpdateRefusesRustServerWithoutPath(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	f.updater.RustPath = ""
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("Rust server release accepted without a place for it")
	}
	if f.assetRequests.Load() != 0 || f.runner.calls != 0 || f.runner.rustCalls != 0 {
		t.Fatal("refused release downloaded or restarted something")
	}
}

func TestServerUpdateLeavesRustAloneWhenGoFails(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	f.healthy = func(v string) bool { return v == "0.022" }
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unhealthy Go release accepted")
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || string(running) != "old rust server" || f.runner.rustCalls != 0 {
		t.Fatalf("Rust server touched after a failed Go release: %q, %v, restarts=%d", running, err, f.runner.rustCalls)
	}
}

func TestServerUpdateInstallsTheFirstRustServer(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	if err := os.Remove(f.updater.RustPath); err != nil {
		t.Fatal(err)
	}
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || !bytes.Equal(running, f.rust) {
		t.Fatalf("first Rust server not installed: %q, %v", running, err)
	}
	if _, err := os.Stat(f.updater.RustPath + ".prev"); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("a first install has no previous binary: %v", err)
	}
}

// A round cut off after the Go switch: the release is current but the
// Rust server never got it. The next round puts it in place.
func TestServerUpdateFinishesAnInterruptedRound(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	f.active.Store("0.023")
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || !bytes.Equal(running, f.rust) || f.runner.calls != 0 || f.runner.rustCalls != 1 {
		t.Fatalf("Rust server not finished: %q, %v, restarts=%d/%d", running, err, f.runner.calls, f.runner.rustCalls)
	}
	// A healthy current release is left alone.
	if err := f.updater.Round(context.Background()); err != nil || f.runner.rustCalls != 1 {
		t.Fatalf("healthy release restarted again: %v, rust restarts=%d", err, f.runner.rustCalls)
	}
}

// A round cut off after the new Rust binary was written but before it was
// checked: the binary in place is this release's, .prev the older one. A bad
// binary gives way to .prev, which must not be lost on the way.
func TestServerUpdateRecoversAnUncheckedRustServer(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	f.active.Store("0.023")
	if err := os.Rename(f.updater.RustPath, f.updater.RustPath+".prev"); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(f.updater.RustPath, f.rust, 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(f.updater.RustPath+".unchecked", []byte("0.023\n"), 0644); err != nil {
		t.Fatal(err)
	}
	f.rustHealthy = func(v string) bool { return v == "0.022" }
	if err := f.updater.Round(context.Background()); err == nil {
		t.Fatal("unhealthy Rust server accepted")
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || string(running) != "old rust server" || f.rustActive.Load().(string) != "0.022" {
		t.Fatalf("older Rust server not restored: %q, %v", running, err)
	}
	raw, err := os.ReadFile(filepath.Join(f.updater.RootDir, "state.json"))
	if err != nil || string(raw) != "{\"failedVersion\":\"0.023\"}\n" {
		t.Fatalf("failed release not recorded: %q, %v", raw, err)
	}
	restarts := f.runner.rustCalls
	if err := f.updater.Round(context.Background()); err != nil || f.runner.rustCalls != restarts {
		t.Fatalf("failed release retried: %v, rust restarts=%d", err, f.runner.rustCalls-restarts)
	}
}

// A binary that once reported its release and later stops answering is not
// rolled back: the cause is elsewhere, and the release stays installable.
func TestServerUpdateKeepsAConfirmedRustServer(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(f.updater.RustPath + ".unchecked"); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("confirmed binary still marked unchecked: %v", err)
	}
	f.rustHealthy = func(string) bool { return false }
	restarts := f.runner.rustCalls
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	running, err := os.ReadFile(f.updater.RustPath)
	if err != nil || !bytes.Equal(running, f.rust) || f.runner.rustCalls != restarts {
		t.Fatalf("confirmed Rust server replaced or restarted: %q, %v, restarts=%d", running, err, f.runner.rustCalls-restarts)
	}
	if _, err := os.Stat(filepath.Join(f.updater.RootDir, "state.json")); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("release marked failed: %v", err)
	}
}

// An interrupted atomic write leaves a temporary copy; the next install
// removes it.
func TestServerUpdateRemovesALeftoverRustCopy(t *testing.T) {
	f := newServerUpdateFixture(t)
	f.withRust(f.url())
	leftover := filepath.Join(filepath.Dir(f.updater.RustPath), ".tmp-"+filepath.Base(f.updater.RustPath)+"-123")
	if err := os.WriteFile(leftover, []byte("half"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := f.updater.Round(context.Background()); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(leftover); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("leftover copy kept: %v", err)
	}
}
