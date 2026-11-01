package update

import (
	"context"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const (
	ReleaseKeyPath   = "/usr/share/tahtapilot/release-key.pub"
	CachePath        = "/var/cache/tahtapilot-update"
	StatePath        = "/var/lib/tahtapilot-update/state.json"
	SystemStatusPath = "/var/lib/tahtapilot-update/system.json"
	BoardKeyPath     = "/var/lib/tahtapilot/server_key.json"
	StatusPath       = "/run/tahtapilot/status.json"
	SignalPath       = "/run/tahtapilot/update-now"
	RoundTimeout     = 30 * time.Minute
	SignalWindow     = 3 * time.Minute
	HealthTimeout    = 90 * time.Second
)

var aptConfOptions = []string{"-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"}

// Runner permits verifying fixed commands without executing them on a test host.
type Runner interface {
	Run(context.Context, string, ...string) (string, error)
}

// ExecRunner invokes only the named commands, never a shell.
type ExecRunner struct{}

func (ExecRunner) Run(ctx context.Context, name string, args ...string) (string, error) {
	if name == "dpkg" {
		if len(args) != 2 || args[0] != "--configure" || args[1] != "-a" {
			return "", errors.New("unsupported update command")
		}
	} else if name != "dpkg-query" && name != "apt-get" && name != "systemctl" {
		return "", errors.New("unsupported update command")
	}
	cmd := exec.CommandContext(ctx, name, args...)
	cmd.Env = []string{"DEBIAN_FRONTEND=noninteractive", "PATH=/usr/sbin:/usr/bin:/sbin:/bin"}
	// A nil Stdin makes Go connect the child process to the null device.
	out, err := cmd.CombinedOutput()
	if err != nil {
		if len(out) > 4096 {
			out = out[:4096]
		}
		return "", fmt.Errorf("%s: %w (%s)", name, err, strings.TrimSpace(string(out)))
	}
	return strings.TrimSpace(string(out)), nil
}

// State records the most recent round and any release that must never be retried.
type State struct {
	LastCheck         string `json:"lastCheck"`
	LastResult        string `json:"lastResult"`
	InstalledVersion  string `json:"installedVersion"`
	FailedVersion     string `json:"failedVersion"`
	LastDepsUpgrade   string `json:"lastDepsUpgrade"`
	LastSystemAttempt string `json:"lastSystemAttempt,omitempty"`
	LastSystemUpgrade string `json:"lastSystemUpgrade,omitempty"`
}

// Updater has one bounded round and no background process.
type Updater struct {
	Client           *http.Client
	Runner           Runner
	Sources          []Source
	KeyPath          string
	CacheDir         string
	StatePath        string
	BoardKeyPath     string
	StatusPath       string
	SystemStatusPath string
	SignalPath       string
	Now              func() time.Time
	FreeBytes        func(path string) (uint64, error)
	Sleep            func(context.Context, time.Duration) error
}

func (u *Updater) now() time.Time {
	if u.Now != nil {
		return u.Now()
	}
	return time.Now()
}

func (u *Updater) sleep(ctx context.Context, d time.Duration) error {
	if u.Sleep != nil {
		return u.Sleep(ctx, d)
	}
	t := time.NewTimer(d)
	defer t.Stop()
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-t.C:
		return nil
	}
}

func (u *Updater) readState() (State, error) {
	var state State
	b, err := os.ReadFile(u.StatePath)
	if errors.Is(err, os.ErrNotExist) {
		return state, nil
	}
	if err != nil {
		return state, err
	}
	if err := json.Unmarshal(b, &state); err != nil {
		return state, fmt.Errorf("update state: %w", err)
	}
	return state, nil
}

func (u *Updater) saveState(state State) error {
	b, err := json.Marshal(state)
	if err != nil {
		return err
	}
	return identity.WriteFileAtomic(u.StatePath, append(b, '\n'), 0600)
}

func (u *Updater) boardFingerprint() string {
	b, err := os.ReadFile(u.BoardKeyPath)
	if err != nil {
		return "0"
	}
	var row struct {
		BoardID string `json:"boardId"`
	}
	if json.Unmarshal(b, &row) != nil || row.BoardID == "" {
		return "0"
	}
	if len(row.BoardID) > 16 {
		return row.BoardID[:16]
	}
	return row.BoardID
}

func (u *Updater) inUse() bool {
	if raw, err := os.ReadFile(u.StatusPath); err == nil {
		var status struct {
			At    int64 `json:"at"`
			InUse bool  `json:"inUse"`
		}
		if json.Unmarshal(raw, &status) == nil && status.InUse && u.now().Sub(time.Unix(status.At, 0)) <= 120*time.Second {
			return true
		}
	}
	return false
}

// Round checks the signed manifest on every invocation, with a single 30m cap.
func (u *Updater) Round(parent context.Context) error {
	ctx, cancel := context.WithTimeout(parent, RoundTimeout)
	defer cancel()
	if u.Runner == nil || len(u.Sources) == 0 {
		return errors.New("update runner or sources missing")
	}
	rawKey, err := os.ReadFile(u.KeyPath)
	if err != nil {
		return errors.New("release key missing")
	}
	key, err := ParseReleaseKey(rawKey)
	if err != nil {
		return errors.New("release key missing")
	}
	if err := os.MkdirAll(u.CacheDir, 0700); err != nil {
		return err
	}
	state, err := u.readState()
	if err != nil {
		return err
	}
	state.LastCheck = u.now().UTC().Format(time.RFC3339)
	installed, err := u.Runner.Run(ctx, "dpkg-query", "-W", "-f=${Version}", "tahtapilot")
	if err != nil {
		state.LastResult = "query-failed"
		_ = u.saveState(state)
		return err
	}
	installed = strings.TrimSpace(installed)
	state.InstalledVersion = installed
	workErr := u.checkRelease(ctx, key, installed, &state)
	if systemErr := u.upgradeSystem(parent, &state); systemErr != nil {
		workErr = errors.Join(workErr, systemErr)
	}
	if err := u.saveState(state); err != nil {
		return errors.Join(workErr, err)
	}
	return workErr
}

func (u *Updater) fetchBytes(ctx context.Context, target string, maxSize int64) ([]byte, error) {
	client := u.Client
	if client == nil {
		client = &http.Client{}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return nil, err
	}
	resp, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("HTTP %d", resp.StatusCode)
	}
	data, err := io.ReadAll(io.LimitReader(resp.Body, maxSize+1))
	if err != nil {
		return nil, err
	}
	if int64(len(data)) > maxSize {
		return nil, errors.New("release response exceeds size limit")
	}
	return data, nil
}

func (u *Updater) fetchManifest(ctx context.Context, key ed25519.PublicKey) (Manifest, int, error) {
	var all []error
	for i, source := range u.Sources {
		raw, err := u.fetchBytes(ctx, source.Manifest, MaxManifestBytes)
		if err != nil {
			all = append(all, err)
			continue
		}
		sig, err := u.fetchBytes(ctx, source.Signature, MaxSignatureBytes)
		if err != nil {
			all = append(all, err)
			continue
		}
		m, err := VerifyManifest(raw, sig, key)
		if err != nil {
			all = append(all, err)
			continue
		}
		return m, i, nil
	}
	return Manifest{}, -1, fmt.Errorf("all signed manifest sources failed: %w", errors.Join(all...))
}

func (u *Updater) signalDeadline() time.Time {
	fi, err := os.Stat(u.SignalPath)
	if err != nil {
		return time.Time{}
	}
	now := u.now()
	age := now.Sub(fi.ModTime())
	if age < 0 || age >= SignalWindow {
		return time.Time{}
	}
	return fi.ModTime().Add(SignalWindow)
}

func (u *Updater) checkRelease(ctx context.Context, key ed25519.PublicKey, installed string, state *State) error {
	deadline := u.signalDeadline()
	for {
		m, source, err := u.fetchManifest(ctx, key)
		if err != nil {
			state.LastResult = "manifest-failed"
			return err
		}
		switch {
		case m.Version == state.FailedVersion:
			state.LastResult = "failed-version-skipped"
			return nil
		case CompareVersion(m.Version, installed) <= 0:
			if !deadline.IsZero() && !u.now().Add(20*time.Second).After(deadline) {
				if err := u.sleep(ctx, 20*time.Second); err != nil {
					return err
				}
				continue
			}
			state.LastResult = "up-to-date"
			return nil
		case RolloutBucket(u.boardFingerprint()) >= m.Rollout:
			state.LastResult = "rollout-skipped"
			return nil
		}

		u.cachePrevious(ctx, key, installed)
		pkg, err := u.downloadWithFallback(ctx, m, source, key)
		if err != nil {
			state.LastResult = "download-failed"
			return err
		}
		if _, err := u.Runner.Run(ctx, "apt-get", "-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "update"); err != nil {
			state.LastResult = "apt-update-failed"
			return err
		}
		installStart := u.now()
		installArgs := append([]string{"-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3"}, aptConfOptions...)
		installArgs = append(installArgs, "-y", "install", pkg)
		if _, err := u.Runner.Run(ctx, "apt-get", installArgs...); err != nil {
			status, qerr := u.Runner.Run(ctx, "dpkg-query", "-W", "-f=${db:Status-Abbrev}|${Version}", "tahtapilot")
			if qerr == nil && status == "ii |"+installed {
				state.LastResult = "install-failed"
				return err
			}
			state.FailedVersion = m.Version
			state.LastResult = "install-rollback"
			_, cfgErr := u.Runner.Run(ctx, "dpkg", "--configure", "-a")
			rbErr := u.rollback(ctx, installed)
			return errors.Join(err, cfgErr, rbErr)
		}
		if err := u.checkHealth(ctx, m.Version, installStart, u.now()); err != nil {
			state.FailedVersion = m.Version
			state.LastResult = "rollback"
			_ = os.Remove(pkg)
			rollbackErr := u.rollback(ctx, installed)
			return errors.Join(fmt.Errorf("health check: %w", err), rollbackErr)
		}
		state.InstalledVersion = m.Version
		state.LastResult = "installed"
		u.prunePackages()
		return nil
	}
}

func (u *Updater) rollback(ctx context.Context, installed string) error {
	previous := filepath.Join(u.CacheDir, "tahtapilot_"+installed+"_amd64.deb")
	if _, statErr := os.Stat(previous); statErr != nil {
		return fmt.Errorf("previous package unavailable: %w", statErr)
	}
	rollbackArgs := append([]string{"-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3"}, aptConfOptions...)
	rollbackArgs = append(rollbackArgs, "-y", "--allow-downgrades", "install", previous)
	_, rollbackErr := u.Runner.Run(ctx, "apt-get", rollbackArgs...)
	return rollbackErr
}

func (u *Updater) cachePrevious(ctx context.Context, key ed25519.PublicKey, installed string) {
	if !versionPattern.MatchString(installed) {
		return
	}
	previous := filepath.Join(u.CacheDir, "tahtapilot_"+installed+"_amd64.deb")
	if _, err := os.Stat(previous); err == nil {
		return
	}
	for _, source := range u.Sources {
		manifest, signature, ok := source.ReleaseManifest("v" + installed)
		if !ok {
			continue
		}
		raw, err := u.fetchBytes(ctx, manifest, MaxManifestBytes)
		if err != nil {
			continue
		}
		sig, err := u.fetchBytes(ctx, signature, MaxSignatureBytes)
		if err != nil {
			continue
		}
		m, err := VerifyManifest(raw, sig, key)
		if err != nil || m.Version != installed {
			continue
		}
		if _, err := u.downloadPackage(ctx, source.Package(m), m); err == nil {
			return
		}
	}
}

func (u *Updater) checkHealth(ctx context.Context, want string, installStart, installedAt time.Time) error {
	deadline := installedAt.Add(HealthTimeout)
	for {
		active, err := u.Runner.Run(ctx, "systemctl", "is-active", "tahtapilotd")
		if err == nil && strings.TrimSpace(active) == "active" {
			b, readErr := os.ReadFile(u.StatusPath)
			if readErr == nil {
				var status struct {
					Version string `json:"version"`
					At      int64  `json:"at"`
				}
				if json.Unmarshal(b, &status) == nil && status.Version == want && status.At >= installStart.Unix() {
					return nil
				}
			}
		}
		if !u.now().Add(3 * time.Second).Before(deadline) {
			return errors.New("updated daemon did not report healthy version within 90s")
		}
		if err := u.sleep(ctx, 3*time.Second); err != nil {
			return err
		}
	}
}

func (u *Updater) upgradeSystem(parent context.Context, state *State) error {
	if u.inUse() {
		return nil
	}
	now := u.now().UTC()
	lastUpgrade, upgradeErr := time.Parse(time.RFC3339, state.LastSystemUpgrade)
	if upgradeErr == nil && now.Sub(lastUpgrade) < 24*time.Hour {
		return nil
	}
	lastAttempt, attemptErr := time.Parse(time.RFC3339, state.LastSystemAttempt)
	if attemptErr == nil && now.Sub(lastAttempt) < 6*time.Hour &&
		(upgradeErr != nil || lastAttempt.After(lastUpgrade)) {
		return nil
	}
	at := now.Format(time.RFC3339)
	state.LastSystemAttempt = at
	statusPath := u.SystemStatusPath
	if statusPath == "" {
		statusPath = SystemStatusPath
	}
	writeStatus := func(result string) error {
		_, rebootErr := os.Stat("/run/reboot-required")
		raw, err := json.Marshal(struct {
			At             string `json:"at"`
			Result         string `json:"result"`
			RebootRequired bool   `json:"rebootRequired"`
		}{At: at, Result: result, RebootRequired: rebootErr == nil})
		if err != nil {
			return err
		}
		return identity.WriteFileAtomic(statusPath, append(raw, '\n'), 0o644)
	}
	freeBytes := u.FreeBytes
	if freeBytes == nil {
		freeBytes = systemFreeBytes
	}
	available, err := freeBytes("/")
	if err != nil {
		return errors.Join(err, writeStatus("failed"))
	}
	if available < 2<<30 {
		return writeStatus("low-disk")
	}
	ctx, cancel := context.WithTimeout(context.WithoutCancel(parent), 3*time.Hour)
	defer cancel()
	steps := []struct {
		name string
		args []string
	}{
		{"dpkg", []string{"--configure", "-a"}},
		{"apt-get", []string{"-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "update"}},
		{"apt-get", append(append([]string{"-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "-o", "Acquire::http::Dl-Limit=2048"}, aptConfOptions...), "-y", "upgrade", "--with-new-pkgs")},
		{"apt-get", []string{"clean"}},
	}
	for _, step := range steps {
		if _, err := u.Runner.Run(ctx, step.name, step.args...); err != nil {
			return errors.Join(err, writeStatus("failed"))
		}
	}
	state.LastSystemUpgrade = at
	return writeStatus("upgraded")
}

func (u *Updater) prunePackages() {
	entries, err := os.ReadDir(u.CacheDir)
	if err != nil {
		return
	}
	type cached struct {
		path string
		at   time.Time
	}
	var packages []cached
	for _, entry := range entries {
		if strings.HasSuffix(entry.Name(), ".deb.part") {
			if info, err := entry.Info(); err == nil && info.Mode().IsRegular() {
				_ = os.Remove(filepath.Join(u.CacheDir, entry.Name()))
			}
			continue
		}
		if entry.IsDir() || !strings.HasPrefix(entry.Name(), "tahtapilot_") || !strings.HasSuffix(entry.Name(), "_amd64.deb") {
			continue
		}
		info, err := entry.Info()
		if err == nil {
			packages = append(packages, cached{path: filepath.Join(u.CacheDir, entry.Name()), at: info.ModTime()})
		}
	}
	sort.Slice(packages, func(i, j int) bool { return packages[i].at.After(packages[j].at) })
	if len(packages) <= 2 {
		return
	}
	for _, entry := range packages[2:] {
		_ = os.Remove(entry.path)
	}
}

func (u *Updater) downloadWithFallback(ctx context.Context, m Manifest, source int, key ed25519.PublicKey) (string, error) {
	var failures []error
	for i := source; i < len(u.Sources); i++ {
		target := m
		if i != source {
			raw, err := u.fetchBytes(ctx, u.Sources[i].Manifest, MaxManifestBytes)
			if err != nil {
				failures = append(failures, err)
				continue
			}
			sig, err := u.fetchBytes(ctx, u.Sources[i].Signature, MaxSignatureBytes)
			if err != nil {
				failures = append(failures, err)
				continue
			}
			target, err = VerifyManifest(raw, sig, key)
			if err != nil || target.Version != m.Version || target.SHA256 != m.SHA256 || target.Size != m.Size {
				failures = append(failures, errors.New("mirror manifest differs"))
				continue
			}
		}
		path, err := u.downloadPackage(ctx, u.Sources[i].Package(target), target)
		if err == nil {
			return path, nil
		}
		failures = append(failures, err)
	}
	return "", fmt.Errorf("all release packages failed: %w", errors.Join(failures...))
}

func (u *Updater) downloadPackage(ctx context.Context, target string, m Manifest) (string, error) {
	final := filepath.Join(u.CacheDir, m.Deb)
	if validPackage(final, m) == nil {
		return final, nil
	}
	_ = os.Remove(final)
	partial := final + ".part"
	var offset int64
	if fi, err := os.Stat(partial); err == nil {
		offset = fi.Size()
		if offset >= m.Size {
			_ = os.Remove(partial)
			offset = 0
		}
	}
	client := u.Client
	if client == nil {
		client = &http.Client{}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return "", err
	}
	if offset > 0 {
		req.Header.Set("Range", fmt.Sprintf("bytes=%d-", offset))
	}
	resp, err := client.Do(req)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusPartialContent {
		return "", fmt.Errorf("package HTTP %d", resp.StatusCode)
	}
	if resp.StatusCode == http.StatusPartialContent {
		want := fmt.Sprintf("bytes %d-", offset)
		if offset == 0 || !strings.HasPrefix(resp.Header.Get("Content-Range"), want) {
			return "", errors.New("unexpected package content range")
		}
	} else {
		offset = 0
	}
	flags := os.O_CREATE | os.O_WRONLY
	if offset > 0 {
		flags |= os.O_APPEND
	} else {
		flags |= os.O_TRUNC
	}
	file, err := os.OpenFile(partial, flags, 0600)
	if err != nil {
		return "", err
	}
	_, copyErr := io.Copy(file, io.LimitReader(resp.Body, m.Size-offset+1))
	closeErr := file.Close()
	if copyErr != nil {
		return "", copyErr
	}
	if closeErr != nil {
		return "", closeErr
	}
	if err := validPackage(partial, m); err != nil {
		_ = os.Remove(partial)
		return "", err
	}
	if err := os.Rename(partial, final); err != nil {
		return "", err
	}
	return final, nil
}

func validPackage(path string, m Manifest) error {
	file, err := os.Open(path)
	if err != nil {
		return err
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil {
		return err
	}
	if info.Size() != m.Size {
		return fmt.Errorf("package size mismatch: %d", info.Size())
	}
	h := sha256.New()
	if _, err := io.Copy(h, io.LimitReader(file, m.Size+1)); err != nil {
		return err
	}
	if hex.EncodeToString(h.Sum(nil)) != m.SHA256 {
		return errors.New("package SHA-256 mismatch")
	}
	return nil
}
