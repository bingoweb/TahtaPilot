package board

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync/atomic"
	"testing"
	"time"
	"unicode/utf8"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const selftestCommit = "0123456789abcdef0123456789abcdef01234567"

func selftestFixture(t *testing.T) (*selftestRunner, *[]selftestReport) {
	t.Helper()
	dir := t.TempDir()
	if err := os.Chmod(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	buildPath := filepath.Join(dir, "build.json")
	writeSelftestBuild(t, buildPath, "0.023")
	for _, name := range []string{"ornek-h264.mp4", "ornek.mp3"} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(name), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	systemStatusPath := filepath.Join(dir, "system.json")
	if err := os.WriteFile(systemStatusPath, []byte(`{"at":"2026-11-01T00:00:00Z","result":"upgraded","rebootRequired":false}`), 0o644); err != nil {
		t.Fatal(err)
	}
	var reports []selftestReport
	stageResult := make(chan Frame, 1)
	pages, ready := 2, true
	r := &selftestRunner{
		stateDir: dir, buildPath: buildPath, fixturesDir: dir, expectedVersion: "0.023",
		systemStatusPath: systemStatusPath,
		vaultDir:         filepath.Join(dir, "vault"),
		clock:            func() (time.Duration, bool) { return 0, true },
		now:              func() time.Time { return time.Unix(1793394000, 0) },
		waitServer:       func(context.Context, time.Duration) bool { return true },
		waitShell:        func(context.Context, string, time.Duration) bool { return true },
		convert: func(_ context.Context, _ string, output string) (int, error) {
			return 1, os.WriteFile(filepath.Join(output, "ornek.pdf"), []byte("%PDF-1.7 fixture"), 0o600)
		},
		media:        func(context.Context, string) error { return nil },
		stageResult:  stageResult,
		stageTimeout: time.Second,
		sendStage: func(frame Frame) error {
			if frame.T != "selftest-stage" {
				t.Fatalf("unexpected stage request: %+v", frame)
			}
			stageResult <- Frame{T: "selftest-stage-result", PdfPages: &pages, Video: &ready, Audio: &ready}
			return nil
		},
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

func TestSelftestStageChecksShellAndCleansVault(t *testing.T) {
	r, reports := selftestFixture(t)
	called := false
	response := r.sendStage
	r.sendStage = func(frame Frame) error {
		called = true
		if frame.T != "selftest-stage" {
			t.Fatalf("wrong frame: %+v", frame)
		}
		for path, contents := range map[string]string{
			"selftestpdf00000000000.pdf": "%PDF-1.7 fixture",
			"selftestvideo000000000.mp4": "ornek-h264.mp4",
			"selftestaudio000000000.mp3": "ornek.mp3",
		} {
			data, err := os.ReadFile(filepath.Join(r.vaultDir, path))
			if err != nil || string(data) != contents {
				t.Fatalf("stage vault %s = %q, %v", path, data, err)
			}
			info, err := os.Stat(filepath.Join(r.vaultDir, path))
			if err != nil || (runtime.GOOS != "windows" && info.Mode().Perm() != 0o644) {
				t.Fatalf("stage vault mode %s: %v, %v", path, info, err)
			}
		}
		return response(frame)
	}
	if _, err := r.run(context.Background()); err != nil || !called {
		t.Fatalf("stage did not run: called=%t err=%v", called, err)
	}
	check := (*reports)[0].Checks[7]
	if check.Name != "stage" || check.State != "passed" ||
		check.Detail != "pdf 2 pages, video ok, audio ok" {
		t.Fatalf("stage check: %+v", check)
	}
	for _, path := range []string{
		"selftestpdf00000000000.pdf", "selftestvideo000000000.mp4", "selftestaudio000000000.mp3",
	} {
		if _, err := os.Stat(filepath.Join(r.vaultDir, path)); !os.IsNotExist(err) {
			t.Fatalf("temporary stage file not removed: %s, %v", path, err)
		}
	}
}

func TestSelftestStageTimeoutFailsAndCleansVault(t *testing.T) {
	r, reports := selftestFixture(t)
	r.sendStage = func(frame Frame) error {
		if frame.T != "selftest-stage" {
			t.Fatalf("wrong frame: %+v", frame)
		}
		return nil
	}
	r.stageTimeout = 5 * time.Millisecond
	if _, err := r.run(context.Background()); err != nil {
		t.Fatal(err)
	}
	check := (*reports)[0].Checks[7]
	if check.State != "failed" || check.Detail != "no answer from the stage" {
		t.Fatalf("stage timeout: %+v", check)
	}
	for _, path := range []string{
		"selftestpdf00000000000.pdf", "selftestvideo000000000.mp4", "selftestaudio000000000.mp3",
	} {
		if _, err := os.Stat(filepath.Join(r.vaultDir, path)); !os.IsNotExist(err) {
			t.Fatalf("stage timeout kept file %s: %v", path, err)
		}
	}
}

func TestSelftestStageUnpreparedFiles(t *testing.T) {
	r, reports := selftestFixture(t)
	r.convert = func(context.Context, string, string) (int, error) {
		return 0, errors.New("conversion failed")
	}
	called := false
	r.sendStage = func(Frame) error {
		called = true
		return nil
	}
	if ran, err := r.run(context.Background()); err != nil || !ran {
		t.Fatalf("self-test run: ran=%t err=%v", ran, err)
	}
	check := (*reports)[0].Checks[7]
	if check.Name != "stage" || check.State != "failed" || check.Detail != "test files not prepared" {
		t.Fatalf("unprepared stage detail: %+v", check)
	}
	if called {
		t.Fatal("stage request sent despite failed preparation")
	}
}

func TestSelftestStageSendError(t *testing.T) {
	r, reports := selftestFixture(t)
	called := false
	r.sendStage = func(frame Frame) error {
		called = true
		if frame.T != "selftest-stage" {
			t.Fatalf("wrong frame: %+v", frame)
		}
		return errors.New("stage disconnected")
	}
	if ran, err := r.run(context.Background()); err != nil || !ran || !called {
		t.Fatalf("self-test run: ran=%t err=%v stage called=%t", ran, err, called)
	}
	check := (*reports)[0].Checks[7]
	if check.Name != "stage" || check.State != "failed" || check.Detail != "stage not connected" {
		t.Fatalf("disconnected stage detail: %+v", check)
	}
	for _, name := range []string{
		"selftestpdf00000000000.pdf", "selftestvideo000000000.mp4", "selftestaudio000000000.mp3",
	} {
		if _, err := os.Stat(filepath.Join(r.vaultDir, name)); !os.IsNotExist(err) {
			t.Fatalf("stage send error kept file %s: %v", name, err)
		}
	}
}

func TestSelftestRunsOncePerVersion(t *testing.T) {
	r, reports := selftestFixture(t)
	ran, err := r.run(context.Background())
	if err != nil || !ran || len(*reports) != 1 {
		t.Fatalf("first run: ran=%t err=%v reports=%d", ran, err, len(*reports))
	}
	if got := (*reports)[0]; got.Version != "0.023" || got.Commit != selftestCommit ||
		got.At != 1793394000 || len(got.Checks) != 9 {
		t.Fatalf("wrong report: %+v", got)
	}
	names := []string{"version", "server", "clock", "shell", "office", "media", "vault", "stage", "system"}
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

func TestSelftestSystemDetails(t *testing.T) {
	for _, tc := range []struct {
		name, raw, wantState, wantDetail string
	}{
		{"missing", "", "passed", "no system update yet"},
		{"upgraded", `{"at":"2026-11-01T00:00:00Z","result":"upgraded","rebootRequired":false,"remaining":0}`, "passed", "upgraded 2026-11-01T00:00:00Z remaining=0"},
		{"paused in use", `{"at":"2026-11-01T00:00:00Z","result":"paused-in-use","rebootRequired":false,"remaining":3}`, "passed", "paused-in-use 2026-11-01T00:00:00Z remaining=3"},
		{"failed with restart pending", `{"at":"2026-11-01T00:00:00Z","result":"failed","rebootRequired":true,"remaining":2}`, "failed", "failed 2026-11-01T00:00:00Z remaining=2 · restart pending"},
		{"low disk", `{"at":"2026-11-01T00:00:00Z","result":"low-disk","rebootRequired":false,"remaining":0}`, "failed", "low-disk 2026-11-01T00:00:00Z remaining=0"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			r, reports := selftestFixture(t)
			if tc.raw == "" {
				if err := os.Remove(r.systemStatusPath); err != nil {
					t.Fatal(err)
				}
			} else if err := os.WriteFile(r.systemStatusPath, []byte(tc.raw), 0o644); err != nil {
				t.Fatal(err)
			}
			if _, err := r.run(context.Background()); err != nil {
				t.Fatal(err)
			}
			got := (*reports)[0].Checks[8]
			if got.Name != "system" || got.State != tc.wantState || got.Detail != tc.wantDetail {
				t.Fatalf("system check = %+v", got)
			}
		})
	}
}

func TestSelftestRetriesDeliveryPastTenFailures(t *testing.T) {
	r, _ := selftestFixture(t)
	attempts, delays := 0, 0
	r.report = func(_ context.Context, _ selftestReport) error {
		attempts++
		if _, err := os.Stat(filepath.Join(r.stateDir, "selftest.json")); !os.IsNotExist(err) {
			t.Fatalf("marker written before delivery: %v", err)
		}
		if attempts <= 12 {
			return errors.New("temporary network outage")
		}
		return nil
	}
	r.sleep = func(_ context.Context, delay time.Duration) bool {
		delays++
		if delay > 36*time.Second {
			t.Fatalf("retry delay unbounded: %v", delay)
		}
		return true
	}
	if ran, err := r.run(context.Background()); err != nil || !ran || attempts != 13 || delays != 12 {
		t.Fatalf("delivery ran=%t err=%v attempts=%d delays=%d", ran, err, attempts, delays)
	}
	if _, err := os.Stat(filepath.Join(r.stateDir, "selftest.json")); err != nil {
		t.Fatalf("success marker missing: %v", err)
	}
}

func TestSelftestRemoteRequestRunsAgainWithSameVersion(t *testing.T) {
	r, _ := selftestFixture(t)
	var count atomic.Int32
	delivered := make(chan int32, 4)
	r.report = func(_ context.Context, _ selftestReport) error {
		n := count.Add(1)
		delivered <- n
		return nil
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	c := newSelftestCoordinator(r.stateDir, r)
	done := make(chan struct{})
	go func() { defer close(done); c.run(ctx, nil) }()
	await := func(want int32) {
		t.Helper()
		select {
		case n := <-delivered:
			if n != want {
				t.Fatalf("run=%d, want=%d", n, want)
			}
		case <-time.After(3 * time.Second):
			t.Fatalf("timed out waiting for run %d", want)
		}
	}
	await(1)
	c.request(1793394000)
	await(2)
	marker := filepath.Join(r.stateDir, "selftest-request.json")
	deadline := time.Now().Add(2 * time.Second)
	for {
		raw, err := os.ReadFile(marker)
		var state struct {
			Handled int64 `json:"handled"`
		}
		if err == nil && json.Unmarshal(raw, &state) == nil && state.Handled == 1793394000 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("handled marker missing: %s, %v", raw, err)
		}
		time.Sleep(5 * time.Millisecond)
	}
	c.request(1793394000)
	select {
	case n := <-delivered:
		t.Fatalf("duplicate token reran selftest: %d", n)
	case <-time.After(40 * time.Millisecond):
	}
	c.request(1793394001)
	await(3)
	cancel()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("worker did not stop")
	}
}

func TestSelftestDeliveryStopsOnCancellation(t *testing.T) {
	r, _ := selftestFixture(t)
	ctx, cancel := context.WithCancel(context.Background())
	var attempts int
	r.report = func(_ context.Context, _ selftestReport) error {
		attempts++
		return errors.New("offline")
	}
	r.sleep = func(_ context.Context, _ time.Duration) bool {
		cancel()
		return false
	}
	if ran, err := r.run(ctx); !ran || !errors.Is(err, context.Canceled) || attempts != 1 {
		t.Fatalf("cancelled delivery: ran=%t err=%v attempts=%d", ran, err, attempts)
	}
	if _, err := os.Stat(filepath.Join(r.stateDir, "selftest.json")); !os.IsNotExist(err) {
		t.Fatalf("cancelled delivery wrote marker: %v", err)
	}
}

func TestSelftestRequestArrivingDuringRunIsQueued(t *testing.T) {
	r, _ := selftestFixture(t)
	var count atomic.Int32
	started := make(chan struct{})
	release := make(chan struct{})
	delivered := make(chan int32, 4)
	r.report = func(ctx context.Context, _ selftestReport) error {
		n := count.Add(1)
		if n == 2 {
			close(started)
			select {
			case <-release:
			case <-ctx.Done():
				return ctx.Err()
			}
		}
		delivered <- n
		return nil
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	c := newSelftestCoordinator(r.stateDir, r)
	done := make(chan struct{})
	go func() { defer close(done); c.run(ctx, nil) }()
	wait := func(want int32) {
		t.Helper()
		select {
		case n := <-delivered:
			if n != want {
				t.Fatalf("got run %d, want %d", n, want)
			}
		case <-time.After(3 * time.Second):
			t.Fatalf("timed out waiting for run %d", want)
		}
	}
	wait(1)
	c.request(1793394000)
	select {
	case <-started:
	case <-time.After(3 * time.Second):
		t.Fatal("second run did not begin")
	}
	c.request(1793394001)
	if count.Load() != 2 {
		t.Fatalf("overlapping runs: %d", count.Load())
	}
	close(release)
	wait(2)
	wait(3)
	deadline := time.Now().Add(10 * time.Second)
	for {
		data, err := os.ReadFile(filepath.Join(r.stateDir, "selftest-request.json"))
		var marker struct {
			Handled int64 `json:"handled"`
		}
		if err == nil && json.Unmarshal(data, &marker) == nil && marker.Handled == 1793394001 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("latest request marker missing: %s, %v", data, err)
		}
		time.Sleep(5 * time.Millisecond)
	}
	cancel()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("worker did not stop")
	}
}

func TestSelftestHandledMarkerRetriesWrite(t *testing.T) {
	r, _ := selftestFixture(t)
	var writes atomic.Int32
	previous := writeMarkerFile
	writeMarkerFile = func(path string, data []byte, perm os.FileMode) error {
		if writes.Add(1) <= 3 {
			return errors.New("injected marker write failure")
		}
		return identity.WriteFileAtomic(path, data, perm)
	}
	t.Cleanup(func() { writeMarkerFile = previous })

	delivered := make(chan struct{}, 2)
	r.report = func(context.Context, selftestReport) error {
		delivered <- struct{}{}
		return nil
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	c := newSelftestCoordinator(r.stateDir, r)
	done := make(chan struct{})
	go func() { defer close(done); c.run(ctx, nil) }()
	for i := 0; i < 2; i++ {
		if i == 1 {
			c.request(1793394001)
		}
		select {
		case <-delivered:
		case <-time.After(3 * time.Second):
			t.Fatalf("timed out waiting for report %d", i+1)
		}
	}
	deadline := time.Now().Add(3 * time.Second)
	for {
		data, err := os.ReadFile(filepath.Join(r.stateDir, "selftest-request.json"))
		var marker struct {
			Handled int64 `json:"handled"`
		}
		if err == nil && json.Unmarshal(data, &marker) == nil && marker.Handled == 1793394001 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("handled marker not retried: %s, %v", data, err)
		}
		time.Sleep(5 * time.Millisecond)
	}
	if got := writes.Load(); got != 4 {
		t.Fatalf("marker write attempts = %d, want 4", got)
	}
	cancel()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("worker did not stop")
	}
}

func TestSelftestSignedPollNotifiesOnce(t *testing.T) {
	key, err := identity.Generate(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	server := fakeLongPollServer(t, key, func(_ *http.Request) (int, []byte, bool) {
		return 200, []byte(`{"cursor":0,"envelopes":[],"selftest":1793394001}`), true
	})
	defer server.Close()
	l := newFakePoll(t, key, server)
	var got atomic.Int64
	l.OnSelftest = func(n int64) { got.Store(n) }
	if _, err := l.Receive(context.Background()); err != nil || got.Load() != 1793394001 {
		t.Fatalf("verified poll: err=%v token=%d", err, got.Load())
	}
	bad := fakeLongPollServer(t, key, func(_ *http.Request) (int, []byte, bool) {
		return 200, []byte(`{"cursor":0,"envelopes":[],"selftest":1793394002}`), false
	})
	defer bad.Close()
	l2 := newFakePoll(t, key, bad)
	l2.OnSelftest = func(n int64) { got.Store(n) }
	if _, err := l2.Receive(context.Background()); err == nil || got.Load() != 1793394001 {
		t.Fatalf("unsigned poll reached callback: err=%v token=%d", err, got.Load())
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
	got := (*reports)[0].Checks[3]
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
	if checks[4].State != "passed" || !strings.Contains(checks[4].Detail, "2 pages") {
		t.Fatalf("office details incorrect: %+v", checks[4])
	}
	if checks[5].State != "passed" || checks[5].Detail != "ornek-h264.mp4, ornek.mp3" {
		t.Fatalf("media success details incorrect: %+v", checks[5])
	}
	t.Run("decoder failure detail", func(t *testing.T) {
		r, reports := selftestFixture(t)
		r.media = func(_ context.Context, input string) error {
			if filepath.Base(input) == "ornek.mp3" {
				return errors.New("ornek.mp3: no decoder")
			}
			return nil
		}
		if _, err := r.run(context.Background()); err != nil {
			t.Fatal(err)
		}
		got := (*reports)[0].Checks[5]
		if got.State != "failed" || got.Detail != "ornek.mp3: no decoder" {
			t.Fatalf("media decoder detail incorrect: %+v", got)
		}
	})
}

func TestSelftestMediaDetail(t *testing.T) {
	const file = "/usr/share/tahtapilot/fixtures/ornek.mp3"
	for _, tc := range []struct {
		name   string
		out    string
		runErr error
		want   string
	}{
		{
			name: "missing decoder",
			out: "ERROR: from element /GstPipeline:pipeline0/GstDecodeBin:decodebin0: Your GStreamer installation is missing a plug-in.\n" +
				"Additional debug info:\n" +
				"../gst/playback/gstdecodebin2.c(4704): gst_decode_bin_expose (): /GstPipeline:pipeline0/GstDecodeBin:decodebin0:\n" +
				"no suitable plugins found:\n" +
				"Missing decoder: ID3 tag (application/x-id3)\n\n" +
				"ERROR: pipeline doesn't want to preroll.\n",
			runErr: errors.New("exit status 1"),
			want:   "Missing decoder: ID3 tag (application/x-id3)",
		},
		{
			name: "element error before summary",
			out: "ERROR: from element /GstPipeline:pipeline0/GstFileSrc:filesrc0: Could not open resource for reading.\n" +
				"ERROR: pipeline doesn't want to preroll.\n",
			runErr: errors.New("exit status 1"),
			want:   "Could not open resource for reading.",
		},
		{
			name:   "resource path is removed",
			out:    "ERROR: from element /GstPipeline:pipeline0/GstFileSrc:filesrc0: Resource not found: " + file,
			runErr: errors.New("exit status 1"),
			want:   "Resource not found: ornek.mp3",
		},
		{
			name:   "no command output",
			runErr: errors.New("exit status 1"),
			want:   "exit status 1",
		},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if got := selftestMediaDetail(file, []byte(tc.out), tc.runErr); got != tc.want {
				t.Fatalf("media detail = %q, want %q", got, tc.want)
			}
		})
	}
}

func TestSelftestDetailCutKeepsRunes(t *testing.T) {
	r, reports := selftestFixture(t)
	r.media = func(_ context.Context, input string) error {
		if filepath.Base(input) == "ornek.mp3" {
			return errors.New("ornek.mp3: " + strings.Repeat("ş", 130))
		}
		return nil
	}
	if _, err := r.run(context.Background()); err != nil {
		t.Fatal(err)
	}
	detail := (*reports)[0].Checks[5].Detail
	if !strings.HasPrefix(detail, "ornek.mp3: ") || len(detail) > 120 || !utf8.ValidString(detail) {
		t.Fatalf("media detail truncated incorrectly: %q (%d bytes)", detail, len(detail))
	}
}

func TestClockOffsetReturnsKnownState(t *testing.T) {
	l := &LongPoll{}
	if offset, known := l.ClockOffset(); offset != 0 || known {
		t.Fatalf("clock before server time: %v, known=%v", offset, known)
	}
	local := time.UnixMilli(1793394000000)
	l.adjustClock(local.Add(1500*time.Millisecond).UnixMilli(), local)
	if offset, known := l.ClockOffset(); offset != 1500*time.Millisecond || !known {
		t.Fatalf("clock after server time: %v, known=%v", offset, known)
	}
}

func TestSelftestClockDifference(t *testing.T) {
	for _, tc := range []struct {
		name   string
		offset time.Duration
		known  bool
		state  string
		detail string
	}{
		{"known", 1500 * time.Millisecond, true, "passed", "+1500 ms"},
		{"unknown", 0, false, "failed", "no server time"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			r, reports := selftestFixture(t)
			r.clock = func() (time.Duration, bool) { return tc.offset, tc.known }
			if _, err := r.run(context.Background()); err != nil {
				t.Fatal(err)
			}
			clock := (*reports)[0].Checks[2]
			if clock.Name != "clock" || clock.State != tc.state || clock.Detail != tc.detail {
				t.Fatalf("clock check = %+v", clock)
			}
		})
	}
}

func TestSelftestVaultReadability(t *testing.T) {
	t.Run("0755 state and vault are readable", func(t *testing.T) {
		r, reports := selftestFixture(t)
		if err := os.Chmod(r.stateDir, 0o755); err != nil {
			t.Fatal(err)
		}
		if _, err := r.run(context.Background()); err != nil {
			t.Fatal(err)
		}
		vault := (*reports)[0].Checks[6]
		if vault.Name != "vault" || vault.State != "passed" || vault.Detail != "readable by the session" {
			t.Fatalf("readable vault: %+v", vault)
		}
	})
	t.Run("0700 state blocks session access", func(t *testing.T) {
		r, reports := selftestFixture(t)
		if err := os.Chmod(r.stateDir, 0o700); err != nil {
			t.Fatal(err)
		}
		// Windows chmod cannot represent Unix search permissions on directories.
		if runtime.GOOS == "windows" {
			return
		}
		if _, err := r.run(context.Background()); err != nil {
			t.Fatal(err)
		}
		vault := (*reports)[0].Checks[6]
		if vault.State != "failed" || vault.Detail != "state directory not readable by the session" {
			t.Fatalf("0700 vault: %+v", vault)
		}
	})
	t.Run("private symlink blocks session access", func(t *testing.T) {
		dir := t.TempDir()
		private := filepath.Join(dir, "private")
		if err := os.MkdirAll(private, 0o755); err != nil {
			t.Fatal(err)
		}
		link := filepath.Join(dir, "linked-state")
		if err := os.Symlink(private, link); err != nil {
			if runtime.GOOS == "windows" {
				return // Windows may not permit test-user directory symlinks.
			}
			t.Fatal(err)
		}
		r, reports := selftestFixture(t)
		r.stateDir, r.vaultDir = link, filepath.Join(link, "vault")
		if _, err := r.run(context.Background()); err != nil {
			t.Fatal(err)
		}
		vault := (*reports)[0].Checks[6]
		if vault.State != "failed" || vault.Detail != "state directory not readable by the session" {
			t.Fatalf("private symlink vault: %+v", vault)
		}
	})
}
