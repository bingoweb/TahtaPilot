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
	"unicode/utf8"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const (
	selftestBuildPath        = "/usr/share/tahtapilot/build.json"
	selftestFixturesPath     = "/usr/share/tahtapilot/selftest"
	selftestSystemStatusPath = "/var/lib/tahtapilot-update/system.json"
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
	stateDir         string
	vaultDir         string
	buildPath        string
	fixturesDir      string
	expectedVersion  string
	now              func() time.Time
	clock            func() (time.Duration, bool)
	waitServer       func(context.Context, time.Duration) bool
	waitShell        func(context.Context, string, time.Duration) bool
	convert          func(context.Context, string, string) (int, error)
	media            func(context.Context, string) error
	sendStage        func(Frame) error
	stageResult      <-chan Frame
	stageTimeout     time.Duration
	systemStatusPath string
	report           func(context.Context, selftestReport) error
	sleep            func(context.Context, time.Duration) bool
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
	out, err := cmd.CombinedOutput()
	if err == nil {
		return nil
	}
	return fmt.Errorf("%s: %s", filepath.Base(file), selftestMediaDetail(file, out, err))
}

// selftestMediaDetail picks the line that names the cause (D96); GStreamer prints it before its summary line.
func selftestMediaDetail(file string, out []byte, runErr error) string {
	lines := strings.Split(strings.TrimSpace(string(out)), "\n")
	detail := ""
	for _, line := range lines {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "Missing decoder:") || strings.HasPrefix(line, "Missing element:") {
			detail = line
			break
		}
	}
	if detail == "" {
		for _, line := range lines {
			line = strings.TrimSpace(line)
			if rest, ok := strings.CutPrefix(line, "ERROR: from element "); ok {
				if i := strings.Index(rest, ": "); i >= 0 {
					detail = strings.TrimSpace(rest[i+2:])
					break
				}
			}
		}
	}
	if detail == "" {
		detail = strings.TrimSpace(lines[len(lines)-1])
	}
	if detail == "" && runErr != nil {
		detail = runErr.Error()
	}
	return strings.ReplaceAll(detail, file, filepath.Base(file))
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
			for len(detail) > 120 {
				_, size := utf8.DecodeLastRuneInString(detail)
				detail = detail[:len(detail)-size]
			}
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
	var pdfData []byte
	if tempErr != nil {
		officeErr = tempErr
	} else {
		officePages, officeErr = r.convert(ctx, filepath.Join(r.fixturesDir, "ornek.docx"), tmp)
		if officeErr == nil {
			pdfData, _ = os.ReadFile(filepath.Join(tmp, "ornek.pdf"))
		}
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
	var mediaErr error
	for _, name := range []string{"ornek-h264.mp4", "ornek.mp3"} {
		if err := r.media(ctx, filepath.Join(r.fixturesDir, name)); err != nil {
			mediaOK = false
			if mediaErr == nil {
				mediaErr = err
			}
		} else {
			successful = append(successful, name)
		}
	}
	mediaDetail := strings.Join(successful, ", ")
	if mediaDetail == "" {
		mediaDetail = "none"
	}
	if mediaErr != nil {
		mediaDetail = mediaErr.Error()
	}
	add("media", mediaOK, mediaDetail)

	vaultOK := os.MkdirAll(r.vaultDir, 0o755) == nil
	if vaultOK {
		// D94: the daemon's UMask=0007 turns 0755 into 0750; the session must read the vault (same as material.go).
		vaultOK = os.Chmod(r.vaultDir, 0o755) == nil
	}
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

	stageDetail := "no answer from the stage"
	stageOK := false
	stageFiles := []struct {
		name string
		data []byte
	}{
		{"selftestpdf00000000000.pdf", pdfData},
		{"selftestvideo000000000.mp4", nil},
		{"selftestaudio000000000.mp3", nil},
	}
	stageFiles[1].data, _ = os.ReadFile(filepath.Join(r.fixturesDir, "ornek-h264.mp4"))
	stageFiles[2].data, _ = os.ReadFile(filepath.Join(r.fixturesDir, "ornek.mp3"))
	prepared := vaultOK
	for _, file := range stageFiles {
		if !prepared || len(file.data) == 0 {
			prepared = false
			break
		}
		if err := identity.WriteFileAtomic(filepath.Join(r.vaultDir, file.name), file.data, 0o644); err != nil {
			prepared = false
			break
		}
	}
	if !prepared {
		stageDetail = "test files not prepared"
	}
	if prepared && r.sendStage != nil && r.stageResult != nil {
		// Discard any response to a prior timed-out self-test before sending a new request.
		select {
		case <-r.stageResult:
		default:
		}
		if err := r.sendStage(Frame{T: "selftest-stage"}); err == nil {
			limit := r.stageTimeout
			if limit <= 0 || limit > 60*time.Second {
				limit = 60 * time.Second
			}
			timer := time.NewTimer(limit)
			select {
			case frame := <-r.stageResult:
				if frame.T == "selftest-stage-result" && frame.PdfPages != nil &&
					frame.Video != nil && frame.Audio != nil {
					stageOK = *frame.PdfPages > 0 && *frame.Video && *frame.Audio
					video, audio := "failed", "failed"
					if *frame.Video {
						video = "ok"
					}
					if *frame.Audio {
						audio = "ok"
					}
					stageDetail = fmt.Sprintf("pdf %d pages, video %s, audio %s", *frame.PdfPages, video, audio)
				}
			case <-ctx.Done():
			case <-timer.C:
			}
			timer.Stop()
		} else {
			stageDetail = "stage not connected"
		}
	}
	for _, file := range stageFiles {
		_ = os.Remove(filepath.Join(r.vaultDir, file.name))
	}
	add("stage", stageOK, stageDetail)

	systemPath := r.systemStatusPath
	if systemPath == "" {
		systemPath = selftestSystemStatusPath
	}
	systemDetail := "no system update yet"
	systemOK := true
	if raw, err := os.ReadFile(systemPath); err == nil {
		systemOK = false
		var status struct {
			At             string `json:"at"`
			Result         string `json:"result"`
			RebootRequired bool   `json:"rebootRequired"`
			Remaining      int    `json:"remaining"`
		}
		if json.Unmarshal(raw, &status) == nil && status.Result != "" {
			systemOK = status.Result == "upgraded" || status.Result == "paused-in-use"
			systemDetail = fmt.Sprintf("%s %s remaining=%d", status.Result, status.At, status.Remaining)
			if status.RebootRequired {
				systemDetail += " · restart pending"
			}
		}
	}
	add("system", systemOK, systemDetail)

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
