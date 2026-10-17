package board

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"sync"
	"time"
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
	if client == nil {
		client = &http.Client{Timeout: 10 * time.Second}
	}
	return &EndpointSelector{urls: urls, client: client, current: -1}
}

// ErrNoEndpoint means no configured endpoint answered /healthz.
var ErrNoEndpoint = errors.New("no healthy server endpoint")

// Select probes endpoints in priority order and remembers the first healthy one.
func (s *EndpointSelector) Select(ctx context.Context) (*url.URL, error) {
	var errs []error
	for i, u := range s.urls {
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
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, u.String()+"/healthz", nil)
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
	return nil
}
