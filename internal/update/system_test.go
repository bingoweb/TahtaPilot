package update

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"
)

type systemRoundRunner struct {
	calls        []string
	plan         string
	installed    int
	afterInstall func(int)
	failCommand  string
}

func (r *systemRoundRunner) Run(_ context.Context, name string, args ...string) (string, error) {
	command := name + " " + strings.Join(args, " ")
	r.calls = append(r.calls, command)
	if command == r.failCommand {
		return "", errors.New("system command failed")
	}
	if command == "apt-get -s upgrade --with-new-pkgs" {
		return r.plan, nil
	}
	if strings.Contains(command, " install --only-upgrade --no-remove ") {
		r.installed++
		if r.afterInstall != nil {
			r.afterInstall(r.installed)
		}
	}
	return "", nil
}

func newSystemTestFixture(t *testing.T, plan string) (*updateFixture, *systemRoundRunner) {
	t.Helper()
	f := newUpdateFixture(t)
	r := &systemRoundRunner{plan: plan}
	f.updater.Runner = r
	f.updater.SystemStatePath = filepath.Join(f.dir, "system-state.json")
	return f, r
}

func systemStatusForTest(t *testing.T, f *updateFixture) struct {
	At        string `json:"at"`
	Result    string `json:"result"`
	Remaining int    `json:"remaining"`
} {
	t.Helper()
	var status struct {
		At        string `json:"at"`
		Result    string `json:"result"`
		Remaining int    `json:"remaining"`
	}
	raw, err := os.ReadFile(f.updater.SystemStatusPath)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(raw, &status); err != nil {
		t.Fatal(err)
	}
	return status
}

func systemStateForTest(t *testing.T, f *updateFixture) struct {
	LastAttempt string `json:"lastAttempt"`
	LastUpgrade string `json:"lastUpgrade"`
} {
	t.Helper()
	var state struct {
		LastAttempt string `json:"lastAttempt"`
		LastUpgrade string `json:"lastUpgrade"`
	}
	raw, err := os.ReadFile(f.updater.SystemStatePath)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(raw, &state); err != nil {
		t.Fatal(err)
	}
	return state
}

func TestSystemRoundInstallsPackageByPackage(t *testing.T) {
	f, r := newSystemTestFixture(t, "Reading package lists...\nInst alpha [1.0] (2.0 repo)\nInst libfoo+2 [1] (2 repo)\nConf alpha (2.0 repo)\n")
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	want := []string{
		"dpkg --configure -a",
		"apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 update",
		"apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Acquire::http::Dl-Limit=2048 -y --download-only upgrade --with-new-pkgs",
		"apt-get -s upgrade --with-new-pkgs",
		"apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install --only-upgrade --no-remove alpha",
		"apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install --only-upgrade --no-remove libfoo+2",
		"apt-get clean",
	}
	if strings.Join(r.calls, "\n") != strings.Join(want, "\n") {
		t.Fatalf("system commands:\n%s\nwant:\n%s", strings.Join(r.calls, "\n"), strings.Join(want, "\n"))
	}
	state, status := systemStateForTest(t, f), systemStatusForTest(t, f)
	at := f.clock.UTC().Format(time.RFC3339)
	if state.LastAttempt != at || state.LastUpgrade != at || status.Result != "upgraded" || status.Remaining != 0 {
		t.Fatalf("state=%+v status=%+v", state, status)
	}
	if runtime.GOOS != "windows" {
		if info, err := os.Stat(f.updater.SystemStatePath); err != nil || info.Mode().Perm() != 0o600 {
			t.Fatalf("system state file mode: %v, %v", info, err)
		}
		if info, err := os.Stat(f.updater.SystemStatusPath); err != nil || info.Mode().Perm() != 0o644 {
			t.Fatalf("system status file mode: %v, %v", info, err)
		}
	}
}

func TestSystemRoundPausesWhenInUse(t *testing.T) {
	f, r := newSystemTestFixture(t, "Inst alpha [1] (2 repo)\nInst beta [1] (2 repo)\nInst gamma [1] (2 repo)")
	r.afterInstall = func(installed int) {
		if installed == 1 {
			writeInUseStatus(t, f, f.clock, true)
		}
	}
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	if r.installed != 1 {
		t.Fatalf("installed %d packages, want one", r.installed)
	}
	if status := systemStatusForTest(t, f); status.Result != "paused-in-use" || status.Remaining != 2 {
		t.Fatalf("paused status = %+v", status)
	}
	if state := systemStateForTest(t, f); state.LastAttempt != "" || state.LastUpgrade != "" {
		t.Fatalf("paused state = %+v", state)
	}
	writeInUseStatus(t, f, f.clock, false)
	r.plan = "Inst beta [1] (2 repo)\nInst gamma [1] (2 repo)"
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	if r.installed != 3 || systemStatusForTest(t, f).Result != "upgraded" {
		t.Fatalf("remaining packages not resumed: calls=%v", r.calls)
	}
}

func TestSystemRoundRejectsBadPlanName(t *testing.T) {
	f, r := newSystemTestFixture(t, "Inst good [1] (2 repo)\nInst bad_name [1] (2 repo)")
	if err := f.updater.SystemRound(context.Background()); err == nil {
		t.Fatal("bad package name accepted")
	}
	if status := systemStatusForTest(t, f); status.Result != "failed" {
		t.Fatalf("bad plan status = %+v", status)
	}
	for _, call := range r.calls {
		if strings.Contains(call, " install --only-upgrade ") || call == "apt-get clean" {
			t.Fatalf("invalid plan applied: %q", call)
		}
	}
}

func TestSystemRoundLowDisk(t *testing.T) {
	f, r := newSystemTestFixture(t, "Inst alpha [1] (2 repo)")
	f.updater.FreeBytes = func(string) (uint64, error) { return (2 << 30) - 1, nil }
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	if len(r.calls) != 0 || systemStatusForTest(t, f).Result != "low-disk" {
		t.Fatalf("low disk executed commands: %v", r.calls)
	}
	if state := systemStateForTest(t, f); state.LastAttempt == "" || state.LastUpgrade != "" {
		t.Fatalf("low disk state = %+v", state)
	}
}

func TestSystemRoundSeparateState(t *testing.T) {
	f, _ := newSystemTestFixture(t, "")
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(f.updater.StatePath); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("system run wrote app state: %v", err)
	}
	if state := systemStateForTest(t, f); state.LastUpgrade == "" {
		t.Fatalf("empty plan did not succeed: %+v", state)
	}
}

func TestSystemRoundSkipsWithinCooldown(t *testing.T) {
	f, r := newSystemTestFixture(t, "")
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	r.calls = nil
	f.clock = f.clock.Add(23 * time.Hour)
	if err := f.updater.SystemRound(context.Background()); err != nil || len(r.calls) != 0 {
		t.Fatalf("success cooldown ignored: err=%v calls=%v", err, r.calls)
	}
}

func TestSystemRoundFailedCommandStopsAndWaits(t *testing.T) {
	f, r := newSystemTestFixture(t, "Inst alpha [1] (2 repo)")
	r.failCommand = "apt-get -s upgrade --with-new-pkgs"
	if err := f.updater.SystemRound(context.Background()); err == nil {
		t.Fatal("failed simulation returned success")
	}
	if status := systemStatusForTest(t, f); status.Result != "failed" {
		t.Fatalf("failed command status = %+v", status)
	}
	if state := systemStateForTest(t, f); state.LastAttempt == "" || state.LastUpgrade != "" {
		t.Fatalf("failed command state = %+v", state)
	}
	r.calls = nil
	f.clock = f.clock.Add(5 * time.Hour)
	if err := f.updater.SystemRound(context.Background()); err != nil || len(r.calls) != 0 {
		t.Fatalf("failure cooldown ignored: err=%v calls=%v", err, r.calls)
	}
}

func TestSystemRoundUnreadableStateContinues(t *testing.T) {
	f, _ := newSystemTestFixture(t, "")
	if err := os.WriteFile(f.updater.SystemStatePath, []byte("not JSON"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := f.updater.SystemRound(context.Background()); err != nil {
		t.Fatal(err)
	}
	if state := systemStateForTest(t, f); state.LastUpgrade == "" {
		t.Fatalf("invalid system state blocked updates: %+v", state)
	}
}
