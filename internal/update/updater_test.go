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
	"sync/atomic"
	"testing"
	"time"
)

type fakeRunner struct {
	calls             []string
	installed         string
	statusReply       string
	serviceActive     bool
	failInstallOnce   bool
	failSystemUpgrade bool
	onSystemUpgrade   func(context.Context)
	onInstall         func(string)
	onUpdate          func()
}

func (r *fakeRunner) Run(ctx context.Context, name string, args ...string) (string, error) {
	r.calls = append(r.calls, name+" "+strings.Join(args, " "))
	switch name {
	case "dpkg-query":
		if len(args) == 3 && args[1] == "-f=${db:Status-Abbrev}|${Version}" {
			if r.statusReply != "" {
				return r.statusReply, nil
			}
			return "ii |" + r.installed, nil
		}
		return r.installed, nil
	case "dpkg":
		return "", nil
	case "systemctl":
		if r.serviceActive {
			return "active", nil
		}
		return "inactive", errors.New("service inactive")
	case "apt-get":
		if len(args) >= 2 && args[len(args)-2] == "upgrade" && args[len(args)-1] == "--with-new-pkgs" {
			if r.onSystemUpgrade != nil {
				r.onSystemUpgrade(ctx)
			}
			if r.failSystemUpgrade {
				return "", errors.New("system upgrade failed")
			}
		}
		if len(args) > 0 && args[len(args)-1] == "update" && r.onUpdate != nil {
			r.onUpdate()
		}
		if len(args) >= 2 && args[len(args)-2] == "install" && strings.HasSuffix(args[len(args)-1], ".deb") {
			if r.failInstallOnce {
				r.failInstallOnce = false
				return "", errors.New("package install failed")
			}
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
	packageGets    int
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
		StatePath:        filepath.Join(f.dir, "state", "state.json"),
		BoardKeyPath:     filepath.Join(f.dir, "server_key.json"),
		StatusPath:       filepath.Join(f.dir, "status.json"),
		SystemStatusPath: filepath.Join(f.dir, "system.json"),
		SignalPath:       filepath.Join(f.dir, "update-now"),
		Now:              func() time.Time { return f.clock },
		FreeBytes: func(path string) (uint64, error) {
			if path != "/" {
				t.Fatalf("free space path = %q", path)
			}
			return 2 << 30, nil
		},
		Sleep: func(ctx context.Context, d time.Duration) error { f.clock = f.clock.Add(d); return ctx.Err() },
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
		f.packageGets++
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

func (f *updateFixture) useGitHubArchive(t *testing.T, available, validSignature bool) *atomic.Int32 {
	t.Helper()
	var archiveRequests atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if strings.HasPrefix(r.URL.Path, "/download/v0.022/") {
			archiveRequests.Add(1)
			if !available {
				http.NotFound(w, r)
				return
			}
			m := f.currentManifest()
			m.Version = "0.022"
			m.Codename = "Arya"
			m.Tag = "v0.022"
			m.Deb = "tahtapilot_0.022_amd64.deb"
			raw, err := json.Marshal(m)
			if err != nil {
				f.t.Error(err)
				return
			}
			switch r.URL.Path {
			case "/download/v0.022/manifest.json":
				_, _ = w.Write(raw)
			case "/download/v0.022/manifest.json.sig":
				sig := ed25519.Sign(f.priv, raw)
				if !validSignature {
					sig[0] ^= 1
				}
				_, _ = w.Write([]byte(base64.RawURLEncoding.EncodeToString(sig)))
			case "/download/v0.022/tahtapilot_0.022_amd64.deb":
				_, _ = w.Write(f.packageBytes)
			default:
				http.NotFound(w, r)
			}
			return
		}
		f.serve(w, r)
	}))
	t.Cleanup(server.Close)
	f.updater.Client = server.Client()
	f.updater.Sources = []Source{{
		Manifest: server.URL + "/manifest.json", Signature: server.URL + "/manifest.json.sig",
		PackageBase: server.URL + "/download", TagDir: true,
	}}
	return &archiveRequests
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

func writeInUseStatus(t *testing.T, f *updateFixture, at time.Time, inUse bool) {
	t.Helper()
	raw, err := json.Marshal(struct {
		At    int64 `json:"at"`
		InUse bool  `json:"inUse"`
	}{At: at.Unix(), InUse: inUse})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(f.updater.StatusPath, raw, 0600); err != nil {
		t.Fatal(err)
	}
}

func TestUpdaterInstallsReleaseWhileBoardIsInUse(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock, true)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if state := f.state(); !f.installed() || state.LastResult != "installed" || f.packageGets != 1 {
		t.Fatalf("in-use release was not installed immediately: calls=%v downloads=%d state=%+v", f.runner.calls, f.packageGets, state)
	}
}

func TestUpdaterInUseOnlyForFreshActiveStatus(t *testing.T) {
	f := newUpdateFixture(t)
	if f.updater.inUse() {
		t.Fatal("missing status reported as in use")
	}
	for _, tc := range []struct {
		name   string
		age    time.Duration
		active bool
		want   bool
	}{
		{"fresh active", 0, true, true},
		{"120-second boundary", 120 * time.Second, true, true},
		{"stale active", 121 * time.Second, true, false},
		{"fresh inactive", 0, false, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			writeInUseStatus(t, f, f.clock.Add(-tc.age), tc.active)
			if got := f.updater.inUse(); got != tc.want {
				t.Fatalf("inUse() = %t, want %t", got, tc.want)
			}
		})
	}
	if err := os.WriteFile(f.updater.StatusPath, []byte("invalid status"), 0600); err != nil {
		t.Fatal(err)
	}
	if f.updater.inUse() {
		t.Fatal("invalid status reported as in use")
	}
}

func TestUpdaterSkipsSystemUpgradeWhileBoardInUse(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock, true)
	f.runner.onInstall = func(string) {
		raw, _ := json.Marshal(map[string]any{"version": f.version, "at": f.clock.Unix(), "inUse": true})
		if err := os.WriteFile(f.updater.StatusPath, raw, 0600); err != nil {
			t.Fatal(err)
		}
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if state := f.state(); state.LastResult != "installed" || state.LastSystemAttempt != "" || !f.installed() {
		t.Fatalf("release should install without upgrading system: calls=%v state=%+v", f.runner.calls, state)
	}
	for _, call := range f.runner.calls {
		if strings.Contains(call, "upgrade --with-new-pkgs") {
			t.Fatalf("system upgrade ran during phone control: %q", call)
		}
	}
}

func TestUpdaterRunsSystemUpgradeWhenUpToDate(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.installed = f.version
	writeInUseStatus(t, f, f.clock, false)
	if f.updater.inUse() {
		t.Fatal("inactive board reported as in use")
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if got := f.state().LastResult; got != "up-to-date" {
		t.Fatalf("last result = %q", got)
	}
	for _, call := range f.runner.calls {
		if strings.Contains(call, "upgrade --with-new-pkgs") {
			return
		}
	}
	t.Fatalf("up-to-date round did not upgrade system: %v", f.runner.calls)
}

func TestUpdaterInstallsWithStaleInUseStatus(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock.Add(-121*time.Second), true)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if !f.installed() || f.state().LastResult != "installed" {
		t.Fatalf("stale status blocked install: calls=%v state=%+v", f.runner.calls, f.state())
	}
}

func TestUpdaterSkipsSystemWhenUpToDateAndBoardInUse(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock, true)
	f.runner.installed = f.version
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if state := f.state(); state.LastResult != "up-to-date" || state.LastSystemAttempt != "" {
		t.Fatalf("up-to-date in-use status: %+v", state)
	}
	for _, call := range f.runner.calls {
		if strings.Contains(call, "upgrade --with-new-pkgs") {
			t.Fatalf("system upgrade ran during phone control: %q", call)
		}
	}
}

func TestUpgradeSystemSkipsEveryCommandWhileInUse(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock, true)
	state := &State{}
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	if len(f.runner.calls) != 0 || state.LastSystemAttempt != "" {
		t.Fatalf("system upgrade ran during phone control: %+v %v", state, f.runner.calls)
	}
	if _, err := os.Stat(f.updater.SystemStatusPath); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("in-use board should not have a new system status: %v", err)
	}
}

func TestUpgradeSystemSchedule(t *testing.T) {
	f := newUpdateFixture(t)
	state := &State{LastSystemUpgrade: f.clock.Add(-23 * time.Hour).Format(time.RFC3339)}
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	if len(f.runner.calls) != 0 || state.LastSystemAttempt != "" {
		t.Fatalf("success within 24 hours should be skipped: %+v %v", state, f.runner.calls)
	}
	state.LastSystemUpgrade = f.clock.Add(-48 * time.Hour).Format(time.RFC3339)
	state.LastSystemAttempt = f.clock.Add(-2 * time.Hour).Format(time.RFC3339)
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	if len(f.runner.calls) != 0 {
		t.Fatalf("failed attempt within 6 hours should be skipped: %v", f.runner.calls)
	}
	state.LastSystemAttempt = f.clock.Add(-7 * time.Hour).Format(time.RFC3339)
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	if len(f.runner.calls) != 4 || state.LastSystemUpgrade != f.clock.UTC().Format(time.RFC3339) {
		t.Fatalf("seven-hour attempt did not run: %+v %v", state, f.runner.calls)
	}
}

func TestUpgradeSystemLowDisk(t *testing.T) {
	f := newUpdateFixture(t)
	f.updater.FreeBytes = func(string) (uint64, error) { return (2 << 30) - 1, nil }
	state := &State{}
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	if len(f.runner.calls) != 0 || state.LastSystemUpgrade != "" || state.LastSystemAttempt == "" {
		t.Fatalf("low disk ran commands or did not record attempt: %+v %v", state, f.runner.calls)
	}
	raw, err := os.ReadFile(f.updater.SystemStatusPath)
	if err != nil || !strings.Contains(string(raw), "\"result\":\"low-disk\"") {
		t.Fatalf("low disk status = %s, %v", raw, err)
	}
}

func TestUpgradeSystemCommandOrderAndStatus(t *testing.T) {
	f := newUpdateFixture(t)
	state := &State{}
	if err := f.updater.upgradeSystem(context.Background(), state); err != nil {
		t.Fatal(err)
	}
	want := []string{
		"dpkg --configure -a",
		"apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 update",
		"apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Acquire::http::Dl-Limit=2048 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y upgrade --with-new-pkgs",
		"apt-get clean",
	}
	if len(f.runner.calls) != len(want) {
		t.Fatalf("system commands = %v, want %v", f.runner.calls, want)
	}
	for i, call := range want {
		if f.runner.calls[i] != call {
			t.Fatalf("command %d = %q, want %q", i, f.runner.calls[i], call)
		}
	}
	at := f.clock.UTC().Format(time.RFC3339)
	if state.LastSystemAttempt != at || state.LastSystemUpgrade != at {
		t.Fatalf("system timestamps = %+v", state)
	}
	raw, err := os.ReadFile(f.updater.SystemStatusPath)
	if err != nil {
		t.Fatal(err)
	}
	var status struct {
		At             string `json:"at"`
		Result         string `json:"result"`
		RebootRequired *bool  `json:"rebootRequired"`
	}
	if err := json.Unmarshal(raw, &status); err != nil || status.At != at || status.Result != "upgraded" || status.RebootRequired == nil {
		t.Fatalf("system status = %+v, %v", status, err)
	}
}

func TestUpgradeSystemFailureDoesNotClean(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.failSystemUpgrade = true
	state := &State{}
	if err := f.updater.upgradeSystem(context.Background(), state); err == nil {
		t.Fatal("failed apt upgrade returned success")
	}
	if len(f.runner.calls) != 3 || state.LastSystemUpgrade != "" {
		t.Fatalf("failed upgrade cleaned or set success: %+v %v", state, f.runner.calls)
	}
	raw, err := os.ReadFile(f.updater.SystemStatusPath)
	if err != nil || !strings.Contains(string(raw), "\"result\":\"failed\"") {
		t.Fatalf("failed status = %s, %v", raw, err)
	}
}

func TestUpgradeSystemIndependentOfParentCancellation(t *testing.T) {
	f := newUpdateFixture(t)
	parent, cancel := context.WithCancel(context.Background())
	cancel()
	called := false
	f.runner.onSystemUpgrade = func(ctx context.Context) {
		called = true
		if ctx.Err() != nil {
			t.Fatalf("system upgrade inherited cancelled parent: %v", ctx.Err())
		}
	}
	if err := f.updater.upgradeSystem(parent, &State{}); err != nil || !called {
		t.Fatalf("cancelled parent interrupted system upgrade: called=%t err=%v", called, err)
	}
}

func TestUpdaterRollsBackDuringLesson(t *testing.T) {
	f := newUpdateFixture(t)
	writeInUseStatus(t, f, f.clock, true)
	f.runner.serviceActive = false
	if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb"), []byte("previous"), 0600); err != nil {
		t.Fatal(err)
	}
	_ = f.round()
	if state := f.state(); state.LastResult != "rollback" || state.FailedVersion != f.version {
		t.Fatalf("in-use rollback state: %+v", state)
	}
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
		f.runner.calls[1] != "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 update" ||
		!strings.Contains(f.runner.calls[2], " -y install ") ||
		f.runner.calls[3] != "systemctl is-active tahtapilotd" {
		t.Fatalf("command order: %v", f.runner.calls)
	}
	wantInstall := "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install " +
		filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb")
	if f.runner.calls[2] != wantInstall {
		t.Fatalf("install command = %q, want %q", f.runner.calls[2], wantInstall)
	}
	if f.state().InstalledVersion != "0.023" {
		t.Fatal("state version missing")
	}
}

func TestUpdaterInstallFailureWithUntouchedPackageRetriesLater(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.failInstallOnce = true
	if err := f.round(); err == nil {
		t.Fatal("first package install unexpectedly succeeded")
	}
	if f.state().LastResult != "install-failed" {
		t.Fatalf("first result = %q", f.state().LastResult)
	}
	if f.state().FailedVersion != "" {
		t.Fatalf("untouched package marked failed: %+v", f.state())
	}
	queried := false
	for _, call := range f.runner.calls {
		if call == "dpkg-query -W -f=${db:Status-Abbrev}|${Version} tahtapilot" {
			queried = true
			break
		}
		if strings.HasPrefix(call, "dpkg ") {
			t.Fatalf("untouched package reconfigured: %q", call)
		}
	}
	if !queried {
		t.Fatalf("package status not checked: %v", f.runner.calls)
	}
	packagePath := filepath.Join(f.updater.CacheDir, "tahtapilot_0.023_amd64.deb")
	if _, err := os.Stat(packagePath); err != nil {
		t.Fatalf("verified package removed after failed installation: %v", err)
	}
	if f.packageGets != 1 {
		t.Fatalf("first package downloads = %d, want 1", f.packageGets)
	}
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if f.state().LastResult != "installed" || f.packageGets != 1 {
		t.Fatalf("second result=%q package downloads=%d, want installed and 1", f.state().LastResult, f.packageGets)
	}
}

func TestUpdaterInstallFailureWithHalfInstalledPackageRollsBack(t *testing.T) {
	f := newUpdateFixture(t)
	f.runner.failInstallOnce = true
	f.runner.statusReply = "iF |0.023"
	if err := os.MkdirAll(f.updater.CacheDir, 0700); err != nil {
		t.Fatal(err)
	}
	previous := filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb")
	if err := os.WriteFile(previous, []byte("previous package"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := f.round(); err == nil || !strings.Contains(err.Error(), "package install failed") {
		t.Fatalf("install error not retained: %v", err)
	}
	if state := f.state(); state.LastResult != "install-rollback" || state.FailedVersion != "0.023" {
		t.Fatalf("half-installed package state: %+v", state)
	}
	wantRollback := "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y --allow-downgrades install " + previous
	queryAt, configureAt, rollbackAt := -1, -1, -1
	for i, call := range f.runner.calls {
		switch call {
		case "dpkg-query -W -f=${db:Status-Abbrev}|${Version} tahtapilot":
			queryAt = i
		case "dpkg --configure -a":
			if configureAt == -1 {
				configureAt = i
			}
		case wantRollback:
			rollbackAt = i
		}
	}
	if queryAt < 0 || configureAt <= queryAt || rollbackAt <= configureAt {
		t.Fatalf("package repair/rollback order: %v", f.runner.calls)
	}
}

func TestExecRunnerRefusesOtherDPKGArguments(t *testing.T) {
	for _, args := range [][]string{
		{"--configure"}, {"--configure", "--all"}, {"--configure", "-a", "tahtapilot"},
		{"-a", "--configure"}, {"--remove", "tahtapilot"},
	} {
		if _, err := (ExecRunner{}).Run(context.Background(), "dpkg", args...); err == nil || err.Error() != "unsupported update command" {
			t.Fatalf("dpkg %v returned %v, want unsupported update command", args, err)
		}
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

func TestUpdaterCachesInstalledReleaseForRollback(t *testing.T) {
	f := newUpdateFixture(t)
	f.useGitHubArchive(t, true, true)
	f.runner.serviceActive = false
	if err := f.round(); err == nil {
		t.Fatal("unhealthy update unexpectedly succeeded")
	}
	previous := filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb")
	b, err := os.ReadFile(previous)
	if err != nil || string(b) != string(f.packageBytes) {
		t.Fatalf("cached installed release: %q, %v", b, err)
	}
	wantRollback := "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y --allow-downgrades install " + previous
	rollback := false
	for _, call := range f.runner.calls {
		if call == wantRollback {
			rollback = true
		}
	}
	if !rollback || f.state().LastResult != "rollback" {
		t.Fatalf("installed release not restored: %v, state=%+v", f.runner.calls, f.state())
	}
}

func TestUpdaterInstallsWhenPreviousReleaseUnavailable(t *testing.T) {
	f := newUpdateFixture(t)
	archiveRequests := f.useGitHubArchive(t, false, false)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if archiveRequests.Load() == 0 || !f.installed() || f.state().LastResult != "installed" {
		t.Fatalf("new release not installed after 404: requests=%d, calls=%v, state=%+v", archiveRequests.Load(), f.runner.calls, f.state())
	}
	if _, err := os.Stat(filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb")); !os.IsNotExist(err) {
		t.Fatalf("unavailable previous package cached: %v", err)
	}
}

func TestUpdaterRejectsUnsignedPreviousRelease(t *testing.T) {
	f := newUpdateFixture(t)
	archiveRequests := f.useGitHubArchive(t, true, false)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	if archiveRequests.Load() < 2 || !f.installed() || f.state().LastResult != "installed" {
		t.Fatalf("new release not installed after invalid prior signature: requests=%d, calls=%v, state=%+v", archiveRequests.Load(), f.runner.calls, f.state())
	}
	if _, err := os.Stat(filepath.Join(f.updater.CacheDir, "tahtapilot_0.022_amd64.deb")); !os.IsNotExist(err) {
		t.Fatalf("unsigned previous release cached: %v", err)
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
	wantRollback := "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y --allow-downgrades install " +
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

func TestSystemUpgradeOncePerDay(t *testing.T) {
	f := newUpdateFixture(t)
	f.oldFor = 10
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	f.clock = f.clock.Add(time.Minute)
	if err := f.round(); err != nil {
		t.Fatal(err)
	}
	upgrades := 0
	wantUpgrade := "apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Acquire::http::Dl-Limit=2048 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y upgrade --with-new-pkgs"
	for _, call := range f.runner.calls {
		if strings.Contains(call, "upgrade --with-new-pkgs") {
			if call != wantUpgrade {
				t.Fatalf("system upgrade command = %q, want %q", call, wantUpgrade)
			}
			upgrades++
		}
	}
	if upgrades != 1 {
		t.Fatalf("system upgrade calls = %d", upgrades)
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
