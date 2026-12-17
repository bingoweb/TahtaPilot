package update

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
)

const (
	ServerRootDir        = "/opt/tahtapilot-server"
	ServerReleaseKeyPath = "/etc/tahtapilot-server/release-key.pub"
	ServerHealthURL      = "http://127.0.0.1:8080/healthz"
	ServerHealthTimeout  = 30 * time.Second
	// The Rust server in front of Go (ADR 0023). It lives outside the
	// release links: the previous binary waits next to it as .prev until
	// the new one is healthy.
	RustServerPath      = "/opt/tahtapilot-sunucu/tahtapilot-sunucu"
	RustServerHealthURL = "http://127.0.0.1:8090/v2/front/health"
	rustServerUnit      = "tahtapilot-sunucu"
	goServerProduct     = "tahtapilot"
	rustServerProduct   = "tahtapilot-sunucu"
)

// ReleaseAsset names one content-addressed file inside a signed release.
type ReleaseAsset struct {
	File   string `json:"file"`
	SHA256 string `json:"sha256"`
	Size   int64  `json:"size"`
}

func (a ReleaseAsset) validate(want string) error {
	if a.File != want || !hexSHAPattern.MatchString(a.SHA256) ||
		a.Size < 1 || a.Size > MaxPackageBytes {
		return errors.New("invalid signed release asset")
	}
	return nil
}

// ServerUpdater installs the server and web assets from the same signed release,
// and the Rust server when the release carries one.
// Current and Switch are test seams; production uses an atomic symlink rename.
type ServerUpdater struct {
	Client        *http.Client
	Runner        Runner
	RootDir       string
	StatePath     string
	KeyPath       string
	Source        Source
	HealthURL     string
	HealthTimeout time.Duration
	// RustPath and RustHealthURL are where the Rust server runs and answers;
	// a release with a Rust server is refused while RustPath is empty.
	RustPath      string
	RustHealthURL string
	Sleep         func(context.Context, time.Duration) error
	Current       func() (string, error)
	Switch        func(string) error
}

func (u *ServerUpdater) releaseRoot() string {
	return filepath.Join(u.RootDir, "releases")
}

func (u *ServerUpdater) stateFile() string {
	if u.StatePath != "" {
		return u.StatePath
	}
	return filepath.Join(u.RootDir, "state.json")
}

func (u *ServerUpdater) failedVersion() (string, error) {
	raw, err := os.ReadFile(u.stateFile())
	if errors.Is(err, os.ErrNotExist) {
		return "", nil
	}
	if err != nil {
		return "", fmt.Errorf("read server update state: %w", err)
	}
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(raw, &fields); err != nil || len(fields) != 1 {
		return "", errors.New("invalid server update state")
	}
	var version string
	if err := json.Unmarshal(fields["failedVersion"], &version); err != nil ||
		!versionPattern.MatchString(version) {
		return "", errors.New("invalid server update state")
	}
	return version, nil
}

func (u *ServerUpdater) saveFailedVersion(version string) error {
	raw, err := json.Marshal(struct {
		FailedVersion string `json:"failedVersion"`
	}{FailedVersion: version})
	if err != nil {
		return err
	}
	return identity.WriteFileAtomic(u.stateFile(), append(raw, '\n'), 0600)
}

func (u *ServerUpdater) currentVersion() (string, error) {
	if u.Current != nil {
		return u.Current()
	}
	target, err := os.Readlink(filepath.Join(u.RootDir, "current"))
	if errors.Is(err, os.ErrNotExist) {
		return "", nil
	}
	if err != nil {
		return "", err
	}
	v := filepath.Base(target)
	if !versionPattern.MatchString(v) {
		return "", errors.New("unexpected current release link")
	}
	return v, nil
}

func (u *ServerUpdater) switchVersion(v string) error {
	if u.Switch != nil {
		return u.Switch(v)
	}
	if !versionPattern.MatchString(v) {
		return errors.New("invalid server release version")
	}
	temp := filepath.Join(u.RootDir, ".current-next")
	_ = os.Remove(temp)
	if err := os.Symlink(filepath.Join(u.releaseRoot(), v), temp); err != nil {
		return err
	}
	defer os.Remove(temp)
	return os.Rename(temp, filepath.Join(u.RootDir, "current"))
}

func (u *ServerUpdater) fetch(ctx context.Context, target string, maxSize int64) ([]byte, error) {
	return fetchBytes(ctx, u.Client, target, maxSize)
}

func (u *ServerUpdater) readManifest(ctx context.Context) (Manifest, error) {
	var m Manifest
	rawKey, err := os.ReadFile(u.KeyPath)
	if err != nil {
		return m, errors.New("release key missing")
	}
	key, err := ParseReleaseKey(rawKey)
	if err != nil {
		return m, err
	}
	raw, err := u.fetch(ctx, u.Source.Manifest, MaxManifestBytes)
	if err != nil {
		return m, err
	}
	sig, err := u.fetch(ctx, u.Source.Signature, MaxSignatureBytes)
	if err != nil {
		return m, err
	}
	return VerifyManifest(raw, sig, key)
}

func (u *ServerUpdater) downloadAsset(ctx context.Context, m Manifest, asset ReleaseAsset) ([]byte, error) {
	base := strings.TrimRight(u.Source.PackageBase, "/")
	if u.Source.TagDir {
		base += "/" + m.Tag
	}
	raw, err := u.fetch(ctx, base+"/"+asset.File, asset.Size)
	if err != nil {
		return nil, err
	}
	sum := sha256.Sum256(raw)
	if int64(len(raw)) != asset.Size || hex.EncodeToString(sum[:]) != asset.SHA256 {
		return nil, errors.New("release asset size or SHA-256 mismatch")
	}
	return raw, nil
}

// Round verifies both artifacts, swaps the current symlink and checks health.
func (u *ServerUpdater) Round(parent context.Context) error {
	ctx, cancel := context.WithTimeout(parent, ServerRoundTimeout)
	defer cancel()
	if u.Runner == nil || u.RootDir == "" || u.KeyPath == "" ||
		u.Source.Manifest == "" || u.Source.Signature == "" || u.Source.PackageBase == "" {
		return errors.New("server updater configuration missing")
	}
	m, err := u.readManifest(ctx)
	if err != nil {
		return err
	}
	var binaryAsset, webAsset ReleaseAsset
	if err := json.Unmarshal(m.Server, &binaryAsset); err != nil {
		return errors.New("signed server asset missing")
	}
	if err := json.Unmarshal(m.Web, &webAsset); err != nil {
		return errors.New("signed web asset missing")
	}
	if err := binaryAsset.validate("tahtapilot-server_" + m.Version + "_linux_amd64"); err != nil {
		return err
	}
	if err := webAsset.validate("tahtapilot-web_" + m.Version + ".tar.gz"); err != nil {
		return err
	}
	var rustAsset *ReleaseAsset
	if len(m.RustServer) != 0 {
		rustAsset = &ReleaseAsset{}
		if err := json.Unmarshal(m.RustServer, rustAsset); err != nil {
			return errors.New("signed Rust server asset invalid")
		}
		if err := rustAsset.validate("tahtapilot-sunucu_" + m.Version + "_linux_amd64"); err != nil {
			return err
		}
		if u.RustPath == "" || u.RustHealthURL == "" {
			return errors.New("Rust server path missing")
		}
	}
	failedVersion, err := u.failedVersion()
	if err != nil {
		return err
	}
	if m.Version == failedVersion {
		return nil
	}
	previous, err := u.currentVersion()
	if err != nil {
		return err
	}
	if CompareVersion(m.Version, previous) < 0 {
		return nil
	}
	if m.Version == previous {
		// An interrupted round can leave this release's Go server in place
		// without its Rust server, or a Rust binary that was never checked.
		// A confirmed binary that merely does not answer is left alone: the
		// cause is elsewhere (its unit, its settings, a deliberate stop).
		if rustAsset == nil || u.rustConfirmed(rustAsset.SHA256) {
			return nil
		}
		if u.waitHealthy(ctx, u.RustHealthURL, rustServerProduct, m.Version) == nil {
			if err := os.Remove(u.RustPath + ".unchecked"); err != nil && !errors.Is(err, fs.ErrNotExist) {
				return err
			}
			return nil
		}
		rustBinary, err := u.downloadAsset(ctx, m, *rustAsset)
		if err != nil {
			return err
		}
		if err := u.installRust(ctx, rustBinary, rustAsset.SHA256, m.Version); err != nil {
			return errors.Join(err, u.saveFailedVersion(m.Version))
		}
		return nil
	}
	binary, err := u.downloadAsset(ctx, m, binaryAsset)
	if err != nil {
		return err
	}
	bundle, err := u.downloadAsset(ctx, m, webAsset)
	if err != nil {
		return err
	}
	var rustBinary []byte
	if rustAsset != nil {
		if rustBinary, err = u.downloadAsset(ctx, m, *rustAsset); err != nil {
			return err
		}
	}
	if err := os.MkdirAll(u.releaseRoot(), 0755); err != nil {
		return err
	}
	staging := filepath.Join(u.releaseRoot(), "."+m.Version+".tmp")
	_ = os.RemoveAll(staging)
	defer os.RemoveAll(staging)
	if err := os.MkdirAll(staging, 0755); err != nil {
		return err
	}
	if err := os.WriteFile(filepath.Join(staging, "tahtapilot-server"), binary, 0755); err != nil {
		return err
	}
	if err := extractWebBundle(bytes.NewReader(bundle), filepath.Join(staging, "web")); err != nil {
		return err
	}
	releaseDir := filepath.Join(u.releaseRoot(), m.Version)
	if err := os.RemoveAll(releaseDir); err != nil {
		return err
	}
	if err := os.Rename(staging, releaseDir); err != nil {
		return err
	}
	if err := u.switchVersion(m.Version); err != nil {
		return err
	}
	_, restartErr := u.Runner.Run(ctx, "systemctl", "restart", "tahtapilot-server")
	healthErr := restartErr
	if healthErr == nil {
		healthErr = u.waitHealthy(ctx, u.HealthURL, goServerProduct, m.Version)
	}
	if healthErr == nil && rustBinary != nil {
		healthErr = u.installRust(ctx, rustBinary, rustAsset.SHA256, m.Version)
	}
	if healthErr != nil {
		stateErr := u.saveFailedVersion(m.Version)
		if previous != "" {
			if err := u.switchVersion(previous); err != nil {
				return errors.Join(healthErr, stateErr, err)
			}
			_, rollbackErr := u.Runner.Run(ctx, "systemctl", "restart", "tahtapilot-server")
			if rollbackErr == nil {
				rollbackErr = u.waitHealthy(ctx, u.HealthURL, goServerProduct, previous)
			}
			if rollbackErr != nil {
				if err := u.switchVersion(m.Version); err != nil {
					return errors.Join(healthErr, stateErr, rollbackErr, err)
				}
				_, restoreErr := u.Runner.Run(ctx, "systemctl", "restart", "tahtapilot-server")
				return errors.Join(healthErr, stateErr, fmt.Errorf("previous server version cannot start after forward database migrations: %w", rollbackErr), restoreErr)
			}
		}
		return errors.Join(fmt.Errorf("server health check failed; rollback attempted: %w", healthErr), stateErr)
	}
	return u.pruneThree()
}

// installRust puts the Rust server binary in place and restarts it. The
// previous binary is kept as .prev and comes back when the new one does not
// report this release. When this release's binary is already in place (an
// interrupted round), .prev still holds the older one and is left as it is.
func (u *ServerUpdater) installRust(ctx context.Context, binary []byte, sha, version string) error {
	if err := os.MkdirAll(filepath.Dir(u.RustPath), 0o755); err != nil {
		return err
	}
	prev, unchecked := u.RustPath+".prev", u.RustPath+".unchecked"
	// A copy left by an atomic write the updater did not live to finish,
	// of the binary or of the marker.
	for _, pattern := range []string{"-*", ".unchecked-*"} {
		leftovers, _ := filepath.Glob(filepath.Join(filepath.Dir(u.RustPath), ".tmp-"+filepath.Base(u.RustPath)+pattern))
		for _, name := range leftovers {
			_ = os.Remove(name)
		}
	}
	// Until the new binary reports this release, it may still be rolled back.
	if err := identity.WriteFileAtomic(unchecked, []byte(version+"\n"), 0o644); err != nil {
		return err
	}
	var hadPrevious bool
	if inPlace, err := fileSHA256(u.RustPath); err == nil && inPlace == sha {
		_, statErr := os.Stat(prev)
		hadPrevious = statErr == nil
	} else {
		if err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		if err := os.Remove(prev); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		switch err := os.Link(u.RustPath, prev); {
		case err == nil:
			hadPrevious = true
		case !errors.Is(err, fs.ErrNotExist):
			return err
		}
		if err := identity.WriteFileAtomic(u.RustPath, binary, 0o755); err != nil {
			return err
		}
	}
	_, err := u.Runner.Run(ctx, "systemctl", "restart", rustServerUnit)
	if err == nil {
		err = u.waitHealthy(ctx, u.RustHealthURL, rustServerProduct, version)
	}
	if err == nil {
		return os.Remove(unchecked)
	}
	if !hadPrevious {
		return fmt.Errorf("Rust server health check failed: %w", err)
	}
	if restoreErr := os.Rename(prev, u.RustPath); restoreErr != nil {
		return errors.Join(err, restoreErr)
	}
	_ = os.Remove(unchecked)
	_, restartErr := u.Runner.Run(ctx, "systemctl", "restart", rustServerUnit)
	return errors.Join(fmt.Errorf("Rust server health check failed; previous binary restored: %w", err), restartErr)
}

// rustConfirmed reports whether the binary in place is this release's and
// once answered with it (no .unchecked marker).
func (u *ServerUpdater) rustConfirmed(sha string) bool {
	if _, err := os.Stat(u.RustPath + ".unchecked"); !errors.Is(err, fs.ErrNotExist) {
		return false
	}
	inPlace, err := fileSHA256(u.RustPath)
	return err == nil && inPlace == sha
}

func fileSHA256(name string) (string, error) {
	f, err := os.Open(name)
	if err != nil {
		return "", err
	}
	defer f.Close()
	hash := sha256.New()
	if _, err := io.Copy(hash, f); err != nil {
		return "", err
	}
	return hex.EncodeToString(hash.Sum(nil)), nil
}

func (u *ServerUpdater) waitHealthy(ctx context.Context, url, product, version string) error {
	timeout := u.HealthTimeout
	if timeout <= 0 {
		timeout = ServerHealthTimeout
	}
	deadline := time.Now().Add(timeout)
	if url == "" {
		url = ServerHealthURL
	}
	client := u.Client
	if client == nil {
		client = &http.Client{Timeout: 2 * time.Second}
	}
	for {
		remaining := time.Until(deadline)
		if remaining <= 0 {
			return errors.New("server did not report healthy release within 30 seconds")
		}
		requestCtx, stop := context.WithTimeout(ctx, min(remaining, 2*time.Second))
		req, err := http.NewRequestWithContext(requestCtx, http.MethodGet, url, nil)
		if err != nil {
			stop()
			return err
		}
		resp, err := client.Do(req)
		if err == nil {
			var health struct {
				Product string `json:"product"`
				Version string `json:"version"`
			}
			readErr := json.NewDecoder(io.LimitReader(resp.Body, 4096)).Decode(&health)
			_ = resp.Body.Close()
			stop()
			if resp.StatusCode == http.StatusOK && readErr == nil &&
				health.Product == product && health.Version == version {
				return nil
			}
		} else {
			stop()
		}
		if time.Now().After(deadline) {
			return errors.New("server did not report healthy release within 30 seconds")
		}
		if u.Sleep != nil {
			if err := u.Sleep(ctx, 500*time.Millisecond); err != nil {
				return err
			}
		} else {
			timer := time.NewTimer(500 * time.Millisecond)
			select {
			case <-ctx.Done():
				timer.Stop()
				return ctx.Err()
			case <-timer.C:
			}
		}
	}
}

func (u *ServerUpdater) pruneThree() error {
	entries, err := os.ReadDir(u.releaseRoot())
	if err != nil {
		return err
	}
	var versions []string
	for _, entry := range entries {
		if entry.IsDir() && versionPattern.MatchString(entry.Name()) {
			versions = append(versions, entry.Name())
		}
	}
	sort.Slice(versions, func(i, j int) bool { return CompareVersion(versions[i], versions[j]) > 0 })
	for _, old := range versions[min(3, len(versions)):] {
		if err := os.RemoveAll(filepath.Join(u.releaseRoot(), old)); err != nil {
			return err
		}
	}
	return nil
}

// extractWebBundle rejects absolute, parent, link and special entries.
func extractWebBundle(source io.Reader, directory string) error {
	gz, err := gzip.NewReader(source)
	if err != nil {
		return err
	}
	defer gz.Close()
	reader := tar.NewReader(gz)
	var total int64
	for {
		hdr, err := reader.Next()
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		clean := path.Clean(hdr.Name)
		if path.IsAbs(hdr.Name) || filepath.IsAbs(hdr.Name) ||
			strings.Contains(hdr.Name, "\\") || clean == ".." ||
			strings.HasPrefix(clean, "../") || strings.Contains("/"+hdr.Name+"/", "/../") {
			return errors.New("web archive path traversal")
		}
		if clean == "." && hdr.Typeflag != tar.TypeDir {
			return errors.New("web archive path traversal")
		}
		target := filepath.Join(directory, filepath.FromSlash(clean))
		switch hdr.Typeflag {
		case tar.TypeDir:
			if err := os.MkdirAll(target, 0755); err != nil {
				return err
			}
		case tar.TypeReg, tar.TypeRegA:
			total += hdr.Size
			if hdr.Size < 0 || total > MaxPackageBytes {
				return errors.New("web archive exceeds size limit")
			}
			if err := os.MkdirAll(filepath.Dir(target), 0755); err != nil {
				return err
			}
			file, err := os.OpenFile(target, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0644)
			if err != nil {
				return err
			}
			_, writeErr := io.CopyN(file, reader, hdr.Size)
			closeErr := file.Close()
			if writeErr != nil {
				return writeErr
			}
			if closeErr != nil {
				return closeErr
			}
		default:
			return errors.New("unsupported web archive entry")
		}
	}
}
