// Package config reads the address list that the signed manifest carries.
package config

import (
	"errors"
	"fmt"
	"net"
	"net/url"
	"strings"
)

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
