package board

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

const selftestCommit = "0123456789abcdef0123456789abcdef01234567"

func selftestFixture(t *testing.T) (*selftestRunner, *[]selftestReport) {
	t.Helper()
	dir := t.TempDir()
	buildPath := filepath.Join(dir, "build.json")
	writeSelftestBuild(t, buildPath, "0.023")
	var reports []selftestReport
	r := &selftestRunner{
		stateDir: dir, buildPath: buildPath, fixturesDir: dir, expectedVersion: "0.023",
		now:        func() time.Time { return time.Unix(1793394000, 0) },
		waitServer: func(context.Context, time.Duration) bool { return true },
		waitShell:  func(context.Context, string, time.Duration) bool { return true },
		convert:    func(context.Context, string, string) (int, error) { return 1, nil },
		media:      func(context.Context, string) error { return nil },
		report: func(_ context.Context, body selftestReport) error {
			reports = append(reports, body)
			return nil
		},
		sleep: func(context.Context, time.Duration) bool { return true },
	}
	return r, &reports
}

func writeSelftestBuild(t *testing.T, path, version string) {
	t.Helper()
	data, err := json.Marshal(map[string]string{"version": version, "commit": selftestCommit, "codename": "Arya"})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}
}

func TestSelftestRunsOncePerVersion(t *testing.T) {
	r, reports := selftestFixture(t)
	ran, err := r.run(context.Background())
	if err != nil || !ran || len(*reports) != 1 {
		t.Fatalf("first run: ran=%t err=%v reports=%d", ran, err, len(*reports))
	}
	if got := (*reports)[0]; got.Version != "0.023" || got.Commit != selftestCommit ||
		got.At != 1793394000 || len(got.Checks) != 5 {
		t.Fatalf("wrong report: %+v", got)
	}
	names := []string{"version", "server", "shell", "office", "media"}
	for i, check := range (*reports)[0].Checks {
		if check.Name != names[i] || check.State != "passed" || len(check.Detail) > 120 {
			t.Fatalf("unexpected check %d: %+v", i, check)
		}
	}
	ran, err = r.run(context.Background())
	if err != nil || ran || len(*reports) != 1 {
		t.Fatalf("same version reran: ran=%t err=%v reports=%d", ran, err, len(*reports))
	}
	writeSelftestBuild(t, r.buildPath, "0.024")
	r.expectedVersion = "0.024"
	ran, err = r.run(context.Background())
	if err != nil || !ran || len(*reports) != 2 {
		t.Fatalf("new version not tested: ran=%t err=%v reports=%d", ran, err, len(*reports))
	}
	raw, err := os.ReadFile(filepath.Join(r.stateDir, "selftest.json"))
	if err != nil || !strings.Contains(string(raw), "\"version\":\"0.024\"") {
		t.Fatalf("missing version marker: %s, %v", raw, err)
	}
}

func TestSelftestReportsShellMissing(t *testing.T) {
	r, reports := selftestFixture(t)
	r.waitShell = func(_ context.Context, version string, limit time.Duration) bool {
		if version != "0.023" || limit != 180*time.Second {
			t.Fatalf("shell must have matching version and 180 s limit")
		}
		return false
	}
	r.waitServer = func(_ context.Context, limit time.Duration) bool {
		if limit != 120*time.Second {
			t.Fatalf("server limit=%v", limit)
		}
		return true
	}
	if _, err := r.run(context.Background()); err != nil {
		t.Fatal(err)
	}
	got := (*reports)[0].Checks[2]
	if got.State != "failed" || got.Detail != "shell not connected (session closed?)" {
		t.Fatalf("shell failure not reported: %+v", got)
	}
}

func TestSelftestOfficeAndMedia(t *testing.T) {
	r, reports := selftestFixture(t)
	seen := []string{}
	r.convert = func(_ context.Context, input, dir string) (int, error) {
		if filepath.Base(input) != "ornek.docx" {
			t.Fatalf("wrong office fixture: %q", input)
		}
		if _, err := os.Stat(dir); err != nil {
			t.Fatalf("office output directory not available: %v", err)
		}
		return 2, nil
	}
	r.media = func(_ context.Context, input string) error {
		seen = append(seen, filepath.Base(input))
		if filepath.Base(input) == "ornek.mp3" {
			return errors.New("private path must not leak")
		}
		return nil
	}
	_, err := r.run(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if strings.Join(seen, ",") != "ornek-h264.mp4,ornek.mp3" {
		t.Fatalf("missing media checks: %v", seen)
	}
	checks := (*reports)[0].Checks
	if checks[3].State != "passed" || !strings.Contains(checks[3].Detail, "2 pages") {
		t.Fatalf("office details incorrect: %+v", checks[3])
	}
	if checks[4].State != "failed" || strings.Contains(checks[4].Detail, "private") ||
		!strings.Contains(checks[4].Detail, "ornek-h264.mp4") {
		t.Fatalf("media failure details incorrect: %+v", checks[4])
	}
}
