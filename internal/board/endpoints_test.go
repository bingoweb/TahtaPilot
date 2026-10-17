package board

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"net/url"
	"testing"
)

func mustURL(t *testing.T, raw string) *url.URL {
	t.Helper()
	u, err := url.Parse(raw)
	if err != nil {
		t.Fatal(err)
	}
	return u
}

func TestSelectorFallsBackInOrder(t *testing.T) {
	down := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusForbidden) // e.g. blocked by the MEB filter
	}))
	defer down.Close()
	up := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write([]byte(`{"ok":true,"product":"tahtapilot"}`))
	}))
	defer up.Close()

	sel := NewEndpointSelector([]*url.URL{mustURL(t, down.URL), mustURL(t, up.URL)}, nil)
	got, err := sel.Select(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if got.String() != up.URL {
		t.Fatalf("selected %s, want %s", got, up.URL)
	}
	if sel.IsPreferred() {
		t.Fatal("fallback endpoint must not be reported as preferred")
	}
}

func TestSelectorReportsNoEndpoint(t *testing.T) {
	down := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusBadGateway)
	}))
	defer down.Close()

	sel := NewEndpointSelector([]*url.URL{mustURL(t, down.URL)}, nil)
	if _, err := sel.Select(context.Background()); !errors.Is(err, ErrNoEndpoint) {
		t.Fatalf("err = %v, want ErrNoEndpoint", err)
	}
	if sel.Current() != nil {
		t.Fatal("Current must be nil when nothing is healthy")
	}
}
