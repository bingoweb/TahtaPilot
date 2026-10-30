package update

import (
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
	"testing"
	"time"
)

type fakeRunner struct {
	calls         []string
	installed     string
	serviceActive bool
	onInstall     func(string)
	onUpdate      func()
}

func (r *fakeRunner) Run(_ context.Context, name string, args ...string) (string, error) {
	r.calls = append(r.calls, name+" "+strings.Join(args, " "))
	switch name {
	case "dpkg-query":
		return r.installed, nil
	case "systemctl":
		if r.serviceActive {
			return "active", nil
		}
		return "inactive", errors.New("service inactive")
	case "apt-get":
		if len(args) > 0 && args[len(args)-1] == "update" && r.onUpdate != nil {
			r.onUpdate()
		}
		if len(args) >= 2 && args[len(args)-2] == "install" && strings.HasSuffix(args[len(args)-1], ".deb") {
			if r.onInstall != nil {
				r.onInstall(args[len(args)-1])
			}
		}
		return "", nil
	}
	return "", fmt.Errorf("unexpected command: %s", name)
}

type updateFixture struct {
	t              *testing.T
	dir            string
	clock          time.Time
	version        string
	oldFor         int
	manifestGets   int
	badSHA         bool
	packageBytes   []byte
	rangeRequested bool
	priv           ed25519.PrivateKey
	runner         *fakeRunner
	updater        *Updater
	server         *httptest.Server
}

func newUpdateFixture(t *testing.T) *updateFixture {
	t.Helper()
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	f := &updateFixture{
		t: t, dir: t.TempDir(), clock: time.Now().Truncate(time.Second),
		version: "0.023", priv: priv, packageBytes: []byte("verified test deb payload"),
		runner: &fakeRunner{installed: "0.022", serviceActive: true},
	}
	keyPath := filepath.Join(f.dir, "release-key.pub")
	if err := os.WriteFile(keyPath, []byte(base64.RawURLEncoding.EncodeToString(pub)+"\n"), 0600); err != nil {
		t.Fatal(err)
	}
	f.runner.onInstall = func(string) {
		body, _ := json.Marshal(map[string]any{"version": f.version, "at": f.clock.Unix()})
		if err := os.WriteFile(filepath.Join(f.dir, "status.json"), body, 0600); err != nil {
			t.Fatal(err)
		}
	}
	f.server = httptest.NewServer(http.HandlerFunc(f.serve))
	t.Cleanup(f.server.Close)
	f.updater = &Updater{
		Client: f.server.Client(), Runner: f.runner,
		Sources: []Source{{Manifest: f.server.URL + "/manifest.json", Signature: f.server.URL + "/manifest.json.sig", PackageBase: f.server.URL}},
		KeyPath: keyPath, CacheDir: filepath.Join(f.dir, "cache"),
		StatePath:    filepath.Join(f.dir, "state", "state.json"),
		BoardKeyPath: filepath.Join(f.dir, "server_key.json"),
		StatusPath:   filepath.Join(f.dir, "status.json"),
		SignalPath:   filepath.Join(f.dir, "update-now"),
		Now:          func() time.Time { return f.clock },
		Sleep:        func(ctx context.Context, d time.Duration) error { f.clock = f.clock.Add(d); return ctx.Err() },
	}
	return f
}

func (f *updateFixture) currentManifest() Manifest {
	v := f.version
	if f.manifestGets <= f.oldFor {
		v = "0.022"
	}
	m := testManifest(v)
	m.Codename = "Melinda"
	if v == "0.022" {
		m.Codename = "Arya"
	}
	m.Size = int64(len(f.packageBytes))
	sum := sha256.Sum256(f.packageBytes)
	m.SHA256 = hex.EncodeToString(sum[:])
	if f.badSHA {
		m.SHA256 = strings.Repeat("0", 64)
	}
	return m
}

func (f *updateFixture) serve(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path == "/broken/manifest.json" {
		http.Error(w, "unavailable", http.StatusServiceUnavailable)
		return
	}
	if r.URL.Path == "/manifest.json" {
		f.manifestGets++
	}
	if strings.HasSuffix(r.URL.Path, "manifest.json") || strings.HasSuffix(r.URL.Path, "manifest.json.sig") {
		raw, err := json.Marshal(f.currentManifest())
		if err != nil {
			f.t.Fatal(err)
		}
		if strings.HasSuffix(r.URL.Path, ".sig") {
			_, _ = w.Write([]byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(f.priv, raw))))
			return
		}
		_, _ = w.Write(raw)
		return
	}
	if strings.HasSuffix(r.URL.Path, ".deb") {
		if got := r.Header.Get("Range"); got != "" {
			f.rangeRequested = true
			var n int
			if _, err := fmt.Sscanf(got, "bytes=%d-", &n); err != nil || n < 0 || n >= len(f.packageBytes) {
				http.Error(w, "range", 416)
				return
			}
			w.Header().Set("Content-Range", fmt.Sprintf("bytes %d-%d/%d", n, len(f.packageBytes)-1, len(f.packageBytes)))
			w.WriteHeader(http.StatusPartialContent)
			_, _ = w.Write(f.packageBytes[n:])
			return
		}
		_, _ = w.Write(f.packageBytes)
		return
	}
	http.NotFound(w, r)
}

func (f *updateFixture) round() error { return f.updater.Round(context.Background()) }
func (f *updateFixture) state() State {
	f.t.Helper()
	b, err := os.ReadFile(f.updater.StatePath)
	if err != nil {
		f.t.Fatal(err)
	}
	var s State
	if err := json.Unmarshal(b, &s); err != nil {
		f.t.Fatal(err)
	}
	return s
}
func (f *updateFixture) installed() bool {
	for _, call := range f.runner.calls {
		if strings.Contains(call, " -y install ") && strings.Contains(call, "tahtapilot_0.023_amd64.deb") {
			return true
		}
	}
	return false
}

func TestUpdaterInstallsAtOnce(t *testing.T) {
	f := newUpdateFixture(t)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if !f.installed() {
		t.Fatalf("package not installed: %v", f.runner.calls)
	}
	if len(f.runner.calls) < 4 {
		t.Fatalf("commands: %v", f.runner.calls)
	}
	if !strings.HasPrefix(f.runner.calls[0], "dpkg-query -W -f=") ||
		!strings.Contains(f.runner.calls[1], " update") ||
		!strings.Contains(f.runner.calls[2], " -y install ") ||
		f.runner.calls[3] != "systemctl is-active tahtapilotd" {
		t.Fatalf("command order: %v", f.runner.calls)
	}
	wantInstall := "apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install " +
		filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb")
	if f.runner.calls[2] != wantInstall {
		t.Fatalf("install command = %q, want %q", f.runner.calls[2], wantInstall)
	}
	if f.state().InstalledVersion != "0.023" {
		t.Fatal("state version missing")
	}
}

func TestUpdaterHealthWindowStartsAfterInstall(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.onUpdate = func() { f.clock = f.clock.Add(2 * time.Minute) }
	f.runner.onInstall = func(string) {
		raw, _ := json.Marshal(map[string]any{"version": "0.022", "at": f.clock.Unix()})
		if err := os.WriteFile(f.updater.StatusPath, raw, 0600); err != nil {
			t.Fatal(err)
		}
	}
	f.updater.Sleep = func(ctx context.Context, d time.Duration) error {
		f.clock = f.clock.Add(d)
		raw, _ := json.Marshal(map[string]any{"version": f.version, "at": f.clock.Unix()})
		if err := os.WriteFile(f.updater.StatusPath, raw, 0600); err != nil {
			t.Fatal(err)
		}
		return ctx.Err()
	}
	if err := f.round(); err != nil {
		t.Fatalf("health grace period began before apt-get install returned: %v", err)
	}
	if !f.installed() || f.state().InstalledVersion != "0.023" {
		t.Fatal("healthy installed version not recorded")
	}
}

func TestUpdaterRetriesInSignalWindow(t *testing.T) {
	f := newUpdateFixture(t)
	f.oldFor = 2
	if err := os.WriteFile(f.updater.SignalPath, []byte("1"), 0600); err != nil {
		t.Fatal(err)
	}
	signalTime := f.clock.Add(-30 * time.Second)
	if err := os.Chtimes(f.updater.SignalPath, signalTime, signalTime); err != nil {
		t.Fatal(err)
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if f.manifestGets != 3 || !f.installed() {
		t.Fatalf("signal retry: gets=%d calls=%v", f.manifestGets, f.runner.calls)
	}
}

func TestUpdaterNoRetryOutsideWindow(t *testing.T) {
	f := newUpdateFixture(t)
	f.oldFor = 5
	if err := os.WriteFile(f.updater.SignalPath, []byte("1"), 0600); err != nil {
		t.Fatal(err)
	}
	older := f.clock.Add(-4 * time.Minute)
	if err := os.Chtimes(f.updater.SignalPath, older, older); err != nil {
		t.Fatal(err)
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if f.manifestGets != 1 || f.installed() {
		t.Fatalf("outside window: gets=%d calls=%v", f.manifestGets, f.runner.calls)
	}
}

func TestUpdaterFallsBackToMirror(t *testing.T) {
	f := newUpdateFixture(t)
	f.updater.Sources = append([]Source{{Manifest: f.server.URL + "/broken/manifest.json", Signature: f.server.URL + "/manifest.json.sig", PackageBase: f.server.URL}}, f.updater.Sources...)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if !f.installed() || f.manifestGets != 1 {
		t.Fatalf("fallback: gets=%d calls=%v", f.manifestGets, f.runner.calls)
	}
}

func TestUpdaterRejectsBadSha(t *testing.T) {
	f := newUpdateFixture(t)
	f.badSHA = true
	if err := f.round(); err == nil {
		t.Fatal("bad sha accepted")
	}
	if f.installed() {
		t.Fatal("bad package was installed")
	}
	if _, err := os.Stat(filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb.part")); !os.IsNotExist(err) {
		t.Fatalf("part kept after sha mismatch: %v", err)
	}
}

func TestUpdaterRollsBackWhenServiceFails(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.serviceActive = false
	if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb"), []byte("previous package"), 0600); err != nil {
		t.Fatal(err)
	}
	_ = f.round()
	if f.state().FailedVersion != "0.023" {
		t.Fatal("failedVersion not written")
	}
	rollback := false
	wantRollback := "apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y --allow-downgrades install " +
		filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb")
	for _, call := range f.runner.calls {
		if strings.Contains(call, "--allow-downgrades") {
			if call != wantRollback {
				t.Fatalf("rollback command = %q, want %q", call, wantRollback)
			}
			rollback = true
		}
	}
	if !rollback {
		t.Fatalf("rollback not executed: %v", f.runner.calls)
	}
	if _, err := os.Stat(filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb")); !os.IsNotExist(err) {
		t.Fatalf("failed release package retained: %v", err)
	}
	f.runner.calls = nil
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if f.installed() {
		t.Fatal("previously failed release retried")
	}
}

func TestUpdaterRollsBackWhenNewVersionNotReported(t *testing.T) {
	f := newUpdateFixture(t)
	if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb"), []byte("previous package"), 0600); err != nil {
		t.Fatal(err)
	}
	f.runner.onInstall = func(string) {
		raw, _ := json.Marshal(map[string]any{"version": "0.022", "at": f.clock.Unix()})
		_ = os.WriteFile(f.updater.StatusPath, raw, 0600)
	}
	_ = f.round()
	if f.state().FailedVersion != "0.023" {
		t.Fatal("old daemon version accepted")
	}
	rollback := false
	for _, call := range f.runner.calls {
		if strings.Contains(call, "--allow-downgrades") {
			rollback = true
		}
	}
	if !rollback {
		t.Fatalf("rollback missing: %v", f.runner.calls)
	}
}

func TestUpdaterResumesDownload(t *testing.T) {
	f := newUpdateFixture(t)
	if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb.part"), f.packageBytes[:6], 0600); err != nil {
		t.Fatal(err)
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if !f.rangeRequested || !f.installed() {
		t.Fatalf("resume failed: range=%v commands=%v", f.rangeRequested, f.runner.calls)
	}
}

func TestUpdaterPrunesStalePartials(t *testing.T) {
	t.Run("installed", func(t *testing.T) {
		f := newUpdateFixture(t)
		if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
			t.Fatal(err)
		}
		stale := filepath.Join(f.updater.CacheDir, "tahtapilot_0.021_amd64.deb.part")
		if err := os.WriteFile(stale, []byte("interrupted download"), 0600); err != nil {
			t.Fatal(err)
		}
		if err := f.round(); err != nil {
			t.Fatal(err)
		}
		if f.state().LastResult != "installed" {
			t.Fatalf("last result = %q", f.state().LastResult)
		}
		if _, err := os.Stat(stale); !os.IsNotExist(err) {
			t.Fatalf("stale partial retained after install: %v", err)
		}
	})
	t.Run("up-to-date", func(t *testing.T) {
		f := newUpdateFixture(t)
		f.oldFor = 10
		if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
			t.Fatal(err)
		}
		stale := filepath.Join(f.updater.CacheDir, "tahtapilot_0.021_amd64.deb.part")
		if err := os.WriteFile(stale, []byte("interrupted download"), 0600); err != nil {
			t.Fatal(err)
		}
		if err := f.round(); err != nil {
			t.Fatal(err)
		}
		if f.state().LastResult != "up-to-date" {
			t.Fatalf("last result = %q", f.state().LastResult)
		}
		if _, err := os.Stat(stale); err != nil {
			t.Fatalf("partial removed during up-to-date round: %v", err)
		}
	})
}

func TestDepsUpgradeOncePerDay(t *testing.T) {
	f := newUpdateFixture(t)
	f.oldFor = 10
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	f.clock = f.clock.Add(time.Minute)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	deps := 0
	wantUpgrade := "apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install --only-upgrade " +
		strings.Join(requiredDependencies, " ")
	for _, call := range f.runner.calls {
		if strings.Contains(call, "--only-upgrade") {
			if call != wantUpgrade {
				t.Fatalf("dependency upgrade command = %q, want %q", call, wantUpgrade)
			}
			deps++
		}
	}
	if deps != 1 {
		t.Fatalf("dependency upgrade calls = %d", deps)
	}
	if f.manifestGets != 2 {
		t.Fatalf("manifest requests=%d", f.manifestGets)
	}
}

func TestEveryRoundChecks(t *testing.T) {
	f := newUpdateFixture(t)
	f.oldFor = 10
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	f.clock = f.clock.Add(time.Minute)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if f.manifestGets != 2 {
		t.Fatalf("two rounds yielded %d manifest requests", f.manifestGets)
	}
}
