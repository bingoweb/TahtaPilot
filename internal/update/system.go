package update

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"os"
	"regexp"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

type systemState struct {
	LastAttempt string `json:"lastAttempt"`
	LastUpgrade string `json:"lastUpgrade"`
}

var systemPlanPackage = regexp.MustCompile(`^Inst ([a-z0-9][a-z0-9+.-]*)[ :]`)

func (u *Updater) systemStateFile() string {
	if u.SystemStatePath != "" {
		return u.SystemStatePath
	}
	return SystemStatePath
}

func (u *Updater) systemStatusFile() string {
	if u.SystemStatusPath != "" {
		return u.SystemStatusPath
	}
	return SystemStatusPath
}

func (u *Updater) readSystemState() systemState {
	var state systemState
	raw, err := os.ReadFile(u.systemStateFile())
	if errors.Is(err, os.ErrNotExist) {
		return state
	}
	if err == nil {
		err = json.Unmarshal(raw, &state)
	}
	if err != nil {
		slog.Warn("system update state unreadable, starting fresh", "err", err)
		return systemState{}
	}
	return state
}

func (u *Updater) saveSystemState(state systemState) error {
	raw, err := json.Marshal(state)
	if err != nil {
		return err
	}
	return identity.WriteFileAtomic(u.systemStateFile(), append(raw, '\n'), 0o600)
}

func (u *Updater) writeSystemStatus(at, result string, remaining int) error {
	_, rebootErr := os.Stat("/run/reboot-required")
	raw, err := json.Marshal(struct {
		At             string `json:"at"`
		Result         string `json:"result"`
		RebootRequired bool   `json:"rebootRequired"`
		Remaining      int    `json:"remaining"`
	}{
		At: at, Result: result, RebootRequired: rebootErr == nil, Remaining: remaining,
	})
	if err != nil {
		return err
	}
	return identity.WriteFileAtomic(u.systemStatusFile(), append(raw, '\n'), 0o644)
}

func systemPlanNames(plan string) ([]string, error) {
	var names []string
	for _, line := range strings.Split(plan, "\n") {
		if !strings.HasPrefix(line, "Inst ") {
			continue
		}
		match := systemPlanPackage.FindStringSubmatch(line)
		if match == nil {
			return nil, fmt.Errorf("invalid system package plan: %q", line)
		}
		names = append(names, match[1])
	}
	return names, nil
}

// SystemRound installs downloaded Pardus upgrades one package at a time.
func (u *Updater) SystemRound(parent context.Context) error {
	if u.Runner == nil {
		return errors.New("update runner missing")
	}
	if u.inUse() {
		return nil
	}
	now := u.now().UTC()
	state := u.readSystemState()
	lastUpgrade, upgradeErr := time.Parse(time.RFC3339, state.LastUpgrade)
	if upgradeErr == nil && now.Sub(lastUpgrade) < 24*time.Hour {
		return nil
	}
	lastAttempt, attemptErr := time.Parse(time.RFC3339, state.LastAttempt)
	if attemptErr == nil && now.Sub(lastAttempt) < 6*time.Hour &&
		(upgradeErr != nil || lastAttempt.After(lastUpgrade)) {
		return nil
	}
	at := now.Format(time.RFC3339)
	state.LastAttempt = at
	if err := u.saveSystemState(state); err != nil {
		return errors.Join(err, u.writeSystemStatus(at, "failed", 0))
	}

	freeBytes := u.FreeBytes
	if freeBytes == nil {
		freeBytes = systemFreeBytes
	}
	available, err := freeBytes("/")
	if err != nil {
		return errors.Join(err, u.writeSystemStatus(at, "failed", 0))
	}
	if available < 2<<30 {
		return u.writeSystemStatus(at, "low-disk", 0)
	}

	fail := func(err error, remaining int) error {
		return errors.Join(err, u.writeSystemStatus(at, "failed", remaining))
	}
	if _, err := u.Runner.Run(parent, "dpkg", "--configure", "-a"); err != nil {
		return fail(err, 0)
	}
	if _, err := u.Runner.Run(parent, "apt-get", "-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "update"); err != nil {
		return fail(err, 0)
	}
	if _, err := u.Runner.Run(parent, "apt-get", "-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "-o", "Acquire::http::Dl-Limit=2048", "-y", "--download-only", "upgrade", "--with-new-pkgs"); err != nil {
		return fail(err, 0)
	}
	plan, err := u.Runner.Run(parent, "apt-get", "-s", "upgrade", "--with-new-pkgs")
	if err != nil {
		return fail(err, 0)
	}
	names, err := systemPlanNames(plan)
	if err != nil {
		return fail(err, 0)
	}
	for i, name := range names {
		if u.inUse() {
			state.LastAttempt = ""
			if err := u.saveSystemState(state); err != nil {
				return fail(err, len(names)-i)
			}
			return u.writeSystemStatus(at, "paused-in-use", len(names)-i)
		}
		args := append([]string{"-o", "DPkg::Lock::Timeout=600"}, aptConfOptions...)
		args = append(args, "-y", "install", "--only-upgrade", "--no-remove", name)
		if _, err := u.Runner.Run(parent, "apt-get", args...); err != nil {
			return fail(err, len(names)-i)
		}
	}
	if _, err := u.Runner.Run(parent, "apt-get", "clean"); err != nil {
		return fail(err, 0)
	}
	state.LastUpgrade = at
	if err := u.saveSystemState(state); err != nil {
		return fail(err, 0)
	}
	return u.writeSystemStatus(at, "upgraded", 0)
}
