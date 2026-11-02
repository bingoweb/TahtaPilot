// Package update verifies signed releases and installs approved Debian packages.
package update

import (
	"bytes"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"hash/fnv"
	"io"
	"net/url"
	"regexp"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

const (
	MaxManifestBytes       = 4096
	MaxSignatureBytes      = 256
	MaxPackageBytes        = 300 << 20
	DefaultRepo            = "bingoweb/tahtapilot-releases"
	DefaultServerAssetRepo = "bingoweb/tahtapilot-sunucu"
)

var (
	versionPattern   = regexp.MustCompile(`^\d+\.\d{3}$`)
	hexCommitPattern = regexp.MustCompile(`^[0-9a-f]{40}$`)
	hexSHAPattern    = regexp.MustCompile(`^[0-9a-f]{64}$`)
	repoPattern      = regexp.MustCompile(`^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`)
)

// Manifest is the signed release descriptor, including optional server assets.
type Manifest struct {
	Version     string          `json:"version"`
	Codename    string          `json:"codename"`
	Tag         string          `json:"tag"`
	Commit      string          `json:"commit"`
	Deb         string          `json:"deb"`
	SHA256      string          `json:"sha256"`
	Size        int64           `json:"size"`
	Rollout     int             `json:"rollout"`
	PublishedAt string          `json:"publishedAt"`
	Server      json.RawMessage `json:"server,omitempty"`
	Web         json.RawMessage `json:"web,omitempty"`
}

func releaseLine(raw []byte) ([]byte, error) {
	if len(raw) == 0 || bytes.ContainsAny(raw, "\r\n") && (raw[len(raw)-1] != '\n' || bytes.ContainsAny(raw[:len(raw)-1], "\r\n")) {
		return nil, errors.New("invalid release key/signature line")
	}
	if raw[len(raw)-1] == '\n' {
		raw = raw[:len(raw)-1]
	}
	return raw, nil
}

// ParseReleaseKey accepts exactly one unpadded base64url Ed25519 public key.
func ParseReleaseKey(raw []byte) (ed25519.PublicKey, error) {
	line, err := releaseLine(raw)
	if err != nil {
		return nil, errors.New("release key missing")
	}
	key, err := base64.RawURLEncoding.Strict().DecodeString(string(line))
	if err != nil || len(key) != ed25519.PublicKeySize || base64.RawURLEncoding.EncodeToString(key) != string(line) {
		return nil, errors.New("release key missing")
	}
	return ed25519.PublicKey(key), nil
}

// VerifyManifest authenticates exact raw JSON bytes before decoding its schema.
func VerifyManifest(raw, sig []byte, key ed25519.PublicKey) (Manifest, error) {
	var m Manifest
	if len(key) != ed25519.PublicKeySize || len(raw) == 0 || len(raw) > MaxManifestBytes || len(sig) == 0 || len(sig) > MaxSignatureBytes {
		return m, errors.New("invalid release signature or manifest size")
	}
	line, err := releaseLine(sig)
	if err != nil {
		return m, fmt.Errorf("signature line: %w", err)
	}
	decoded, err := base64.RawURLEncoding.Strict().DecodeString(string(line))
	if err != nil || len(decoded) != ed25519.SignatureSize || base64.RawURLEncoding.EncodeToString(decoded) != string(line) ||
		!ed25519.Verify(key, raw, decoded) {
		return m, errors.New("invalid release signature")
	}
	dec := json.NewDecoder(bytes.NewReader(raw))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&m); err != nil {
		return m, fmt.Errorf("invalid release manifest: %w", err)
	}
	var extra any
	if err := dec.Decode(&extra); err != io.EOF {
		return m, errors.New("multiple manifest JSON values")
	}
	if !versionPattern.MatchString(m.Version) || m.Codename != version.Codename(m.Version) ||
		m.Tag != "v"+m.Version || m.Deb != "tahtapilot_"+m.Version+"_amd64.deb" ||
		!hexCommitPattern.MatchString(m.Commit) || !hexSHAPattern.MatchString(m.SHA256) ||
		m.Size <= 0 || m.Size > MaxPackageBytes || m.Rollout < 0 || m.Rollout > 100 {
		return m, errors.New("invalid release manifest fields")
	}
	if _, err := time.Parse(time.RFC3339, m.PublishedAt); err != nil {
		return m, fmt.Errorf("invalid publishedAt: %w", err)
	}
	return m, nil
}

func normalizedMajor(s string) string {
	s = strings.TrimLeft(s, "0")
	if s == "" {
		return "0"
	}
	return s
}

// CompareVersion compares A.BBB numerically; any development version is older.
func CompareVersion(a, b string) int {
	va, vb := versionPattern.MatchString(a), versionPattern.MatchString(b)
	if !va && !vb {
		return 0
	}
	if !va {
		return -1
	}
	if !vb {
		return 1
	}
	pa, pb := strings.SplitN(a, ".", 2), strings.SplitN(b, ".", 2)
	ma, mb := normalizedMajor(pa[0]), normalizedMajor(pb[0])
	if len(ma) > len(mb) {
		return 1
	}
	if len(ma) < len(mb) {
		return -1
	}
	if ma > mb {
		return 1
	}
	if ma < mb {
		return -1
	}
	if pa[1] > pb[1] {
		return 1
	}
	if pa[1] < pb[1] {
		return -1
	}
	return 0
}

// RolloutBucket keeps staged delivery stable across reboots.
func RolloutBucket(fingerprint string) int {
	h := fnv.New32a()
	_, _ = h.Write([]byte(fingerprint))
	return int(h.Sum32() % 100)
}

// Source identifies one complete manifest, signature and package download origin.
type Source struct {
	Manifest    string
	Signature   string
	PackageBase string
	TagDir      bool
}

func (s Source) Package(m Manifest) string {
	if s.TagDir {
		return s.PackageBase + "/" + m.Tag + "/" + m.Deb
	}
	return s.PackageBase + "/" + m.Deb
}

func (s Source) ReleaseManifest(tag string) (manifest, signature string, ok bool) {
	if s.TagDir {
		return s.PackageBase + "/" + tag + "/manifest.json", s.PackageBase + "/" + tag + "/manifest.json.sig", true
	}
	return "", "", false
}

// ServerAssetBase validates the repository for server and web release assets.
func ServerAssetBase(repo string) (string, error) {
	if !repoPattern.MatchString(repo) {
		return "", errors.New("invalid TP_SERVER_ASSET_REPO")
	}
	return "https://github.com/" + repo + "/releases/download", nil
}

// SourceURLs orders GitHub Releases before every configured server mirror.
func SourceURLs(repo string, endpoints []*url.URL) ([]Source, error) {
	if !repoPattern.MatchString(repo) {
		return nil, errors.New("invalid TP_UPDATE_REPO")
	}
	base := "https://github.com/" + repo + "/releases"
	result := []Source{{
		Manifest:    base + "/latest/download/manifest.json",
		Signature:   base + "/latest/download/manifest.json.sig",
		PackageBase: base + "/download", TagDir: true,
	}}
	for _, endpoint := range endpoints {
		if endpoint == nil {
			return nil, errors.New("nil update mirror")
		}
		if _, err := config.ParseServerURLs(endpoint.String()); err != nil {
			return nil, err
		}
		mirror := strings.TrimRight(endpoint.String(), "/") + "/v1/update"
		result = append(result, Source{Manifest: mirror + "/manifest.json", Signature: mirror + "/manifest.json.sig", PackageBase: mirror})
	}
	return result, nil
}
