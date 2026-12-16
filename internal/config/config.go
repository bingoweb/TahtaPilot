// Package config loads component configuration from TP_* environment
// variables (docs/ARCHITECTURE.md §6). No config files, no flags in daemons.
package config

import (
	"errors"
	"fmt"
	"net"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

// Getenv abstracts os.Getenv for tests.
type Getenv func(string) string

var updateRepositoryPattern = regexp.MustCompile(`^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`)

// Server is the cloud control server configuration.
type Server struct {
	Listen            string        // TP_LISTEN
	PublicURL         string        // TP_PUBLIC_URL
	DBPath            string        // TP_DB
	SpoolDir          string        // TP_SPOOL_DIR: empty uses TP_DB's sibling spool directory
	PollHold          time.Duration // TP_POLL_HOLD
	WebDir            string        // TP_WEB_DIR: built apps/kumanda (optional)
	ActivationCode    string        // TP_ACTIVATION_CODE: used in code enrollment mode
	EnrollmentMode    string        // TP_ENROLLMENT_MODE: code (default) or open
	MaxBoards         int           // TP_MAX_BOARDS: maximum total enrolled boards
	UpdateHookSecret  string        // TP_UPDATE_HOOK_SECRET: optional GitHub release HMAC secret
	UpdateRepo        string        // TP_UPDATE_REPO: public release-artifact repository
	GitHubStatusToken string        // TP_GITHUB_STATUS_TOKEN: server-only commit status authorization
	GitHubStatusRepo  string        // TP_GITHUB_STATUS_REPO: source repository
	LabToken          string        // TP_LAB_TOKEN: developer lab bearer token; empty disables the lab (ADR 0014)
}

func valueOr(get Getenv, key, def string) string {
	if v := strings.TrimSpace(get(key)); v != "" {
		return v
	}
	return def
}

// LoadServer reads server configuration.
func LoadServer(get Getenv) (Server, error) {
	if get == nil {
		get = os.Getenv
	}
	hold, err := time.ParseDuration(valueOr(get, "TP_POLL_HOLD", "25s"))
	if err != nil || hold < 5*time.Second || hold > 110*time.Second {
		return Server{}, fmt.Errorf("TP_POLL_HOLD must be a duration between 5s and 110s")
	}
	mode := valueOr(get, "TP_ENROLLMENT_MODE", "code")
	if mode != "code" && mode != "open" {
		return Server{}, fmt.Errorf("TP_ENROLLMENT_MODE must be code or open")
	}
	maxBoards, err := strconv.Atoi(valueOr(get, "TP_MAX_BOARDS", "200"))
	if err != nil || maxBoards < 1 || maxBoards > 100000 {
		return Server{}, fmt.Errorf("TP_MAX_BOARDS must be between 1 and 100000")
	}
	hookSecret := get("TP_UPDATE_HOOK_SECRET")
	if hookSecret != "" && utf8.RuneCountInString(hookSecret) < 32 {
		return Server{}, errors.New("TP_UPDATE_HOOK_SECRET must have at least 32 characters")
	}
	repo := valueOr(get, "TP_UPDATE_REPO", "bingoweb/tahtapilot-releases")
	parts := strings.Split(repo, "/")
	if !updateRepositoryPattern.MatchString(repo) || parts[0] == "." || parts[0] == ".." ||
		parts[1] == "." || parts[1] == ".." {
		return Server{}, errors.New("TP_UPDATE_REPO must be owner/repository")
	}
	labToken := get("TP_LAB_TOKEN")
	if labToken != "" && len(labToken) < 43 {
		return Server{}, errors.New("lab token too short")
	}
	statusRepo := valueOr(get, "TP_GITHUB_STATUS_REPO", "bingoweb/TahtaPilot")
	statusParts := strings.Split(statusRepo, "/")
	if !updateRepositoryPattern.MatchString(statusRepo) || statusParts[0] == "." || statusParts[0] == ".." ||
		statusParts[1] == "." || statusParts[1] == ".." {
		return Server{}, errors.New("TP_GITHUB_STATUS_REPO must be owner/repository")
	}
	cfg := Server{
		Listen:            valueOr(get, "TP_LISTEN", "127.0.0.1:8080"),
		PublicURL:         valueOr(get, "TP_PUBLIC_URL", "http://127.0.0.1:8080"),
		DBPath:            valueOr(get, "TP_DB", filepath.Join("var", "server.db")),
		SpoolDir:          valueOr(get, "TP_SPOOL_DIR", ""),
		PollHold:          hold,
		WebDir:            valueOr(get, "TP_WEB_DIR", ""),
		ActivationCode:    valueOr(get, "TP_ACTIVATION_CODE", ""),
		EnrollmentMode:    mode,
		MaxBoards:         maxBoards,
		UpdateHookSecret:  hookSecret,
		UpdateRepo:        repo,
		GitHubStatusToken: get("TP_GITHUB_STATUS_TOKEN"),
		GitHubStatusRepo:  statusRepo,
		LabToken:          labToken,
	}
	host, _, err := net.SplitHostPort(cfg.Listen)
	if err != nil {
		return Server{}, fmt.Errorf("TP_LISTEN: %w", err)
	}
	// ADR 0006: the server is only reachable through the Cloudflare Tunnel.
	if ip := net.ParseIP(host); host != "localhost" && (ip == nil || !ip.IsLoopback()) {
		return Server{}, errors.New("TP_LISTEN must be a loopback address; expose the server via Cloudflare Tunnel (ADR 0006)")
	}
	return cfg, nil
}

// ParseServerURLs parses a comma-separated, priority-ordered endpoint list.
// Only https is allowed, except loopback hosts used in development.
func ParseServerURLs(raw string) ([]*url.URL, error) {
	var out []*url.URL
	for part := range strings.SplitSeq(raw, ",") {
		part = strings.TrimSpace(part)
		if part == "" {
			continue
		}
		u, err := url.Parse(strings.TrimRight(part, "/"))
		if err != nil || u.Host == "" {
			return nil, fmt.Errorf("TP_SERVER_URLS: invalid url %q", part)
		}
		if u.Path != "" || u.RawQuery != "" {
			return nil, fmt.Errorf("TP_SERVER_URLS: %q must not contain a path or query", part)
		}
		switch u.Scheme {
		case "https":
		case "http":
			if !isLoopbackHost(u.Hostname()) {
				return nil, fmt.Errorf("TP_SERVER_URLS: %q must use https", part)
			}
		default:
			return nil, fmt.Errorf("TP_SERVER_URLS: unsupported scheme in %q", part)
		}
		out = append(out, u)
	}
	if len(out) == 0 {
		return nil, errors.New("TP_SERVER_URLS: at least one url required")
	}
	return out, nil
}

func isLoopbackHost(h string) bool {
	if h == "localhost" {
		return true
	}
	ip := net.ParseIP(h)
	return ip != nil && ip.IsLoopback()
}
