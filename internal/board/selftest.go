package board

import (
	"context"
	"encoding/json"
	"fmt"
	"math/rand/v2"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const (
	selftestBuildPath    = "/usr/share/tahtapilot/build.json"
	selftestFixturesPath = "/usr/share/tahtapilot/selftest"
)

type selftestCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"`
	Detail string `json:"detail"`
}

type selftestReport struct {
	Version string          `json:"version"`
	Commit  string          `json:"commit"`
	Checks  []selftestCheck `json:"checks"`
	At      int64           `json:"at"`
}

type selftestRunner struct {
	stateDir        string
	vaultDir        string
	buildPath       string
	fixturesDir     string
	expectedVersion string
	now             func() time.Time
	clock           func() (time.Duration, bool)
	waitServer      func(context.Context, time.Duration) bool
	waitShell       func(context.Context, string, time.Duration) bool
	convert         func(context.Context, string, string) (int, error)
	media           func(context.Context, string) error
	report          func(context.Context, selftestReport) error
	sleep           func(context.Context, time.Duration) bool
}

func waitSelftestSignal(ctx context.Context, signal <-chan struct{}, limit time.Duration) bool {
	timer := time.NewTimer(limit)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return false
	case <-signal:
		return true
	case <-timer.C:
		return false
	}
}

func checkSelftestMedia(ctx context.Context, file string) error {
	runCtx, cancel := context.WithTimeout(ctx, 60*time.Second)
	defer cancel()
	cmd := exec.CommandContext(runCtx, "gst-launch-1.0", "-q",
		"filesrc", "location="+file, "!", "decodebin", "!", "fakesink", "sync=false")
	return cmd.Run()
}

func (r *selftestRunner) run(ctx context.Context) (bool, error) {
	return r.runWithForce(ctx, false)
}

func (r *selftestRunner) runWithForce(ctx context.Context, force bool) (bool, error) {
	raw, err := os.ReadFile(r.buildPath)
	if err != nil {
		return false, fmt.Errorf("selftest build metadata unavailable: %w", err)
	}
	var build struct {
		Version string `json:"version"`
		Commit  string `json:"commit"`
	}
	if err := json.Unmarshal(raw, &build); err != nil {
		return false, fmt.Errorf("selftest build metadata invalid: %w", err)
	}
	marker := filepath.Join(r.stateDir, "selftest.json")
	if data, err := os.ReadFile(marker); err == nil && !force {
		var previous struct {
			Version string `json:"version"`
		}
		if json.Unmarshal(data, &previous) == nil && previous.Version == build.Version {
			return false, nil
		}
	}
	now := time.Now
	if r.now != nil {
		now = r.now
	}
	result := selftestReport{Version: build.Version, Commit: build.Commit, At: now().Unix()}
	add := func(name string, passed bool, detail string) {
		state := "failed"
		if passed {
			state = "passed"
		}
		if len(detail) > 120 {
			detail = detail[:120]
		}
		result.Checks = append(result.Checks, selftestCheck{Name: name, State: state, Detail: detail})
	}

	versionOK := build.Version == r.expectedVersion
	versionDetail := "build version mismatch"
	if versionOK {
		versionDetail = "matched"
	}
	add("version", versionOK, versionDetail)

	serverOK := r.waitServer(ctx, 120*time.Second)
	serverDetail := "server not connected"
	if serverOK {
		serverDetail = "connected"
	}
	add("server", serverOK, serverDetail)

	offset, known := r.clock()
	clockDetail := "no server time"
	if known {
		clockDetail = fmt.Sprintf("%+d ms", offset.Milliseconds())
	}
	add("clock", known, clockDetail)

	shellOK := r.waitShell(ctx, build.Version, 180*time.Second)
	shellDetail := "shell not connected (session closed?)"
	if shellOK {
		shellDetail = "connected"
	}
	add("shell", shellOK, shellDetail)

	start := now()
	tmp, tempErr := os.MkdirTemp("", "tahtapilot-selftest-*")
	officePages := 0
	var officeErr error
	if tempErr != nil {
		officeErr = tempErr
	} else {
		officePages, officeErr = r.convert(ctx, filepath.Join(r.fixturesDir, "ornek.docx"), tmp)
		_ = os.RemoveAll(tmp)
	}
	officeOK := officeErr == nil && officePages > 0
	officeDetail := "office conversion failed"
	if officeOK {
		officeDetail = fmt.Sprintf("%d ms, %d pages", max(0, now().Sub(start).Milliseconds()), officePages)
	}
	add("office", officeOK, officeDetail)

	var successful []string
	mediaOK := true
	for _, name := range []string{"ornek-h264.mp4", "ornek.mp3"} {
		if err := r.media(ctx, filepath.Join(r.fixturesDir, name)); err != nil {
			mediaOK = false
		} else {
			successful = append(successful, name)
		}
	}
	mediaDetail := strings.Join(successful, ", ")
	if mediaDetail == "" {
		mediaDetail = "none"
	}
	add("media", mediaOK, mediaDetail)

	vaultOK := os.MkdirAll(r.vaultDir, 0o755) == nil
	if vaultOK {
		real, err := filepath.EvalSymlinks(r.stateDir)
		vaultOK = err == nil
		if vaultOK {
			for _, part := range strings.Split(filepath.Clean(real), string(filepath.Separator)) {
				if part == "private" {
					vaultOK = false
					break
				}
			}
		}
	}
	if vaultOK {
		for _, path := range []string{r.stateDir, r.vaultDir} {
			info, err := os.Stat(path)
			if err != nil || info.Mode().Perm()&0o005 != 0o005 {
				vaultOK = false
				break
			}
		}
	}
	vaultDetail := "state directory not readable by the session"
	if vaultOK {
		vaultDetail = "readable by the session"
	}
	add("vault", vaultOK, vaultDetail)

	for attempt := 0; ; attempt++ {
		if ctx.Err() != nil {
			return true, ctx.Err()
		}
		if err := r.report(ctx, result); err == nil {
			state, err := json.Marshal(struct {
				Version string `json:"version"`
				At      int64  `json:"at"`
			}{Version: build.Version, At: now().Unix()})
			if err != nil {
				return true, err
			}
			if err := identity.WriteFileAtomic(marker, append(state, '\n'), 0o600); err != nil {
				return true, err
			}
			return true, nil
		}
		if !r.sleep(ctx, PollRetryDelay(min(attempt, 5), rand.Float64())) && ctx.Err() != nil {
			return true, ctx.Err()
		}
	}
}
