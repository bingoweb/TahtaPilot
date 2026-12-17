package update

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os/exec"
	"strings"
	"time"
)

// ServerRoundTimeout bounds one server update round.
const ServerRoundTimeout = 30 * time.Minute

// Runner permits verifying fixed commands without executing them on a test host.
type Runner interface {
	Run(context.Context, string, ...string) (string, error)
}

// ExecRunner invokes only systemctl, never a shell: the server updater only
// restarts the Go and Rust server services.
type ExecRunner struct{}

func (ExecRunner) Run(ctx context.Context, name string, args ...string) (string, error) {
	if name != "systemctl" {
		return "", errors.New("unsupported update command")
	}
	cmd := exec.CommandContext(ctx, name, args...)
	cmd.Env = []string{"PATH=/usr/sbin:/usr/bin:/sbin:/bin"}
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

// fetchBytes reads one release file, refusing anything but 200 and anything
// over maxSize.
func fetchBytes(ctx context.Context, client *http.Client, target string, maxSize int64) ([]byte, error) {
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
