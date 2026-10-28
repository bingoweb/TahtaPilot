package board

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

// EndpointSelector picks the first healthy server URL from a priority-ordered
// list (ADR 0006: Tunnel domain first, workers.dev forwarder second).
type EndpointSelector struct {
	urls   []*url.URL
	client *http.Client

	mu      sync.Mutex
	current int // index into urls, -1 when none healthy
}

// NewEndpointSelector panics on an empty list (config validates it).
func NewEndpointSelector(urls []*url.URL, client *http.Client) *EndpointSelector {
	if len(urls) == 0 {
		panic("board: empty endpoint list")
	}
	safe := http.Client{Timeout: 10 * time.Second}
	if client != nil {
		safe = *client
	}
	if safe.Timeout <= 0 {
		safe.Timeout = 10 * time.Second
	}
	// Neither a probe nor a credential-bearing POST may leave the configured origin.
	safe.CheckRedirect = func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }
	return &EndpointSelector{urls: urls, client: &safe, current: -1}
}

// ErrNoEndpoint means no configured endpoint answered /healthz.
var ErrNoEndpoint = errors.New("no healthy server endpoint")

// Select probes endpoints in priority order and remembers the first healthy one.
func (s *EndpointSelector) Select(ctx context.Context) (*url.URL, error) {
	var errs []error
	for i, u := range s.urls {
		if u == nil {
			errs = append(errs, fmt.Errorf("nil server endpoint"))
			continue
		}
		if err := s.healthy(ctx, u); err != nil {
			errs = append(errs, fmt.Errorf("%s: %w", u.Host, err))
			continue
		}
		s.mu.Lock()
		s.current = i
		s.mu.Unlock()
		return u, nil
	}
	s.mu.Lock()
	s.current = -1
	s.mu.Unlock()
	return nil, errors.Join(append([]error{ErrNoEndpoint}, errs...)...)
}

// Skip probes the alternatives after a failed endpoint, wrapping in priority order.
// Health checks run outside the selector lock.
func (s *EndpointSelector) Skip(ctx context.Context, failed *url.URL) (*url.URL, error) {
	index := -1
	for i, u := range s.urls {
		if u == failed || (u != nil && failed != nil && u.String() == failed.String()) {
			index = i
			break
		}
	}
	if index < 0 {
		return nil, ErrNoEndpoint
	}
	var errs []error
	for offset := 1; offset < len(s.urls); offset++ {
		i := (index + offset) % len(s.urls)
		u := s.urls[i]
		if u == nil {
			errs = append(errs, fmt.Errorf("nil server endpoint"))
			continue
		}
		if err := s.healthy(ctx, u); err != nil {
			errs = append(errs, fmt.Errorf("%s: %w", u.Host, err))
			continue
		}
		s.mu.Lock()
		s.current = i
		s.mu.Unlock()
		return u, nil
	}
	return nil, errors.Join(append([]error{ErrNoEndpoint}, errs...)...)
}

// Current returns the last selected endpoint, or nil.
func (s *EndpointSelector) Current() *url.URL {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.current < 0 {
		return nil
	}
	return s.urls[s.current]
}

// IsPreferred reports whether the current endpoint is the top-priority one.
func (s *EndpointSelector) IsPreferred() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.current == 0
}

func (s *EndpointSelector) healthy(ctx context.Context, u *url.URL) error {
	target, err := endpointRequestURL(u, "/healthz")
	if err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return err
	}
	res, err := s.client.Do(req)
	if err != nil {
		return err
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusOK {
		return fmt.Errorf("status %d", res.StatusCode)
	}
	data, err := io.ReadAll(io.LimitReader(res.Body, 4097))
	if err != nil {
		return fmt.Errorf("read server health: %w", err)
	}
	if len(data) > 4096 {
		return fmt.Errorf("server health response too large")
	}
	var health struct {
		OK      bool   `json:"ok"`
		Product string `json:"product"`
	}
	if err := json.Unmarshal(data, &health); err != nil || !health.OK || health.Product != "tahtapilot" {
		return fmt.Errorf("server health is not TahtaPilot")
	}
	return nil
}

func endpointRequestURL(u *url.URL, route string) (string, error) {
	if u == nil || u.User != nil || u.RawQuery != "" || u.Fragment != "" || u.Path != "" || u.RawPath != "" || u.Opaque != "" {
		return "", fmt.Errorf("invalid server endpoint")
	}
	if _, err := config.ParseServerURLs(u.String()); err != nil {
		return "", fmt.Errorf("invalid server endpoint")
	}
	target := *u
	target.Path = route
	return target.String(), nil
}
