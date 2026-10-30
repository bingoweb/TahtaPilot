package server

import (
	"bytes"
	"context"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

type mirrorRoundTrip func(*http.Request) (*http.Response, error)

func (fn mirrorRoundTrip) RoundTrip(req *http.Request) (*http.Response, error) { return fn(req) }

type updateMirrorFixture struct {
	server        *Server
	manifestGets  atomic.Int32
	signatureGets atomic.Int32
	packageGets   atomic.Int32
	now           time.Time
}

func newUpdateMirrorFixture(t *testing.T) *updateMirrorFixture {
	t.Helper()
	f := &updateMirrorFixture{now: time.Now().Truncate(time.Second)}
	cfg, err := config.LoadServer(nil)
	if err != nil {
		t.Fatal(err)
	}
	cfg.DBPath = filepath.Join(t.TempDir(), "server.db")
	s, err := New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), func() time.Time { return f.now })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = s.Close() })
	f.server = s

	upstream := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasPrefix(r.URL.Path, "/bingoweb/tahtapilot-releases/releases/") {
			t.Errorf("wrong upstream path %q", r.URL.Path)
			http.NotFound(w, r)
			return
		}
		switch {
		case strings.HasSuffix(r.URL.Path, "/latest/download/manifest.json"):
			f.manifestGets.Add(1)
			_, _ = w.Write([]byte("raw unverified manifest"))
		case strings.HasSuffix(r.URL.Path, "/latest/download/manifest.json.sig"):
			f.signatureGets.Add(1)
			_, _ = w.Write([]byte("raw unverified signature"))
		case strings.Contains(r.URL.Path, "/download/v") && strings.HasSuffix(r.URL.Path, "_amd64.deb"):
			f.packageGets.Add(1)
			_, _ = w.Write([]byte("0123456789"))
		default:
			http.NotFound(w, r)
		}
	}))
	t.Cleanup(upstream.Close)
	base, err := url.Parse(upstream.URL)
	if err != nil {
		t.Fatal(err)
	}
	s.mirrorHTTPClient = &http.Client{Transport: mirrorRoundTrip(func(req *http.Request) (*http.Response, error) {
		clone := req.Clone(req.Context())
		u := *clone.URL
		u.Scheme, u.Host = base.Scheme, base.Host
		clone.URL = &u
		return http.DefaultTransport.RoundTrip(clone)
	})}
	return f
}

func mirrorRequest(t *testing.T, s *Server, name, requestedRange, ip string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(http.MethodGet, "/v1/update/"+name, nil)
	if ip != "" {
		req.Header.Set("CF-Connecting-IP", ip)
	}
	if requestedRange != "" {
		req.Header.Set("Range", requestedRange)
	}
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, req)
	return w
}

func TestMirrorServesAndCaches(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	for i := 0; i < 2; i++ {
		for _, tc := range []struct{ name, body string }{
			{"manifest.json", "raw unverified manifest"},
			{"manifest.json.sig", "raw unverified signature"},
		} {
			got := mirrorRequest(t, f.server, tc.name, "", "192.0.2.1")
			if got.Code != http.StatusOK || got.Body.String() != tc.body {
				t.Fatalf("%s: %d %q", tc.name, got.Code, got.Body.String())
			}
		}
	}
	if f.manifestGets.Load() != 1 || f.signatureGets.Load() != 1 {
		t.Fatalf("unnecessary latest fetches %d, %d", f.manifestGets.Load(), f.signatureGets.Load())
	}
	f.server.cfg.UpdateHookSecret = hookTestSecret
	hook := signedHook(t, f.server, "release",
		[]byte(`{"action":"published","release":{"tag_name":"v0.023"}}`), "valid", "192.0.2.4")
	if hook.Code != http.StatusNoContent {
		t.Fatalf("release hook = %d", hook.Code)
	}
	got := mirrorRequest(t, f.server, "manifest.json", "", "192.0.2.1")
	if got.Code != http.StatusOK || f.manifestGets.Load() != 2 || f.signatureGets.Load() != 2 {
		t.Fatalf("hook did not clear latest cache: %d, %d", f.manifestGets.Load(), f.signatureGets.Load())
	}
	f.now = f.now.Add(31 * time.Second)
	_ = mirrorRequest(t, f.server, "manifest.json.sig", "", "192.0.2.1")
	if f.manifestGets.Load() != 3 || f.signatureGets.Load() != 3 {
		t.Fatal("30-second manifest cache did not expire")
	}
}

func TestMirrorRangeOnDeb(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	name := "tahtapilot_0.023_amd64.deb"
	got := mirrorRequest(t, f.server, name, "bytes=2-5", "192.0.2.2")
	if got.Code != http.StatusPartialContent || !bytes.Equal(got.Body.Bytes(), []byte("2345")) ||
		got.Header().Get("Content-Range") != "bytes 2-5/10" {
		t.Fatalf("range response: status=%d body=%q range=%q", got.Code, got.Body.String(), got.Header().Get("Content-Range"))
	}
	again := mirrorRequest(t, f.server, name, "", "192.0.2.2")
	if again.Code != http.StatusOK || again.Body.String() != "0123456789" || f.packageGets.Load() != 1 {
		t.Fatal("package not reused from the disk cache")
	}
	cached := filepath.Join(filepath.Dir(f.server.cfg.DBPath), "update-cache", name)
	if body, err := os.ReadFile(cached); err != nil || string(body) != "0123456789" {
		t.Fatalf("unexpected disk package: %s, %v", body, err)
	}
	for _, extra := range []string{"tahtapilot_0.020_amd64.deb", "tahtapilot_0.010_amd64.deb", "tahtapilot_0.001_amd64.deb"} {
		if w := mirrorRequest(t, f.server, extra, "", "192.0.2.2"); w.Code != http.StatusOK {
			t.Fatalf("package %s status %d", extra, w.Code)
		}
	}
	entries, err := os.ReadDir(filepath.Dir(cached))
	if err != nil || len(entries) > 3 {
		t.Fatalf("disk package cache contains %d entries, err %v", len(entries), err)
	}
}

func TestMirrorRejectsOtherNames(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	for _, name := range []string{"index.html", "manifest.json.bak", "tahtapilot_0.23_amd64.deb", "tahtapilot_0.023_arm64.deb"} {
		got := mirrorRequest(t, f.server, name, "", "192.0.2.3")
		if got.Code != http.StatusNotFound {
			t.Fatalf("%q returned %d, want 404", name, got.Code)
		}
	}
	if f.manifestGets.Load() != 0 || f.signatureGets.Load() != 0 || f.packageGets.Load() != 0 {
		t.Fatal("invalid filename triggered a fetch")
	}
}

func TestMirrorRateLimit(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	for i := 0; i < 600; i++ {
		got := mirrorRequest(t, f.server, "manifest.json", "", "192.0.2.5")
		if got.Code != http.StatusOK {
			t.Fatalf("request %d returned %d", i+1, got.Code)
		}
	}
	got := mirrorRequest(t, f.server, "manifest.json", "", "192.0.2.5")
	if got.Code != http.StatusTooManyRequests || got.Header().Get("Retry-After") != "60" {
		t.Fatalf("601st request = %d, Retry-After %q", got.Code, got.Header().Get("Retry-After"))
	}
}

func redirectedMirrorClient(t *testing.T, upstream *httptest.Server) *http.Client {
	t.Helper()
	base, err := url.Parse(upstream.URL)
	if err != nil {
		t.Fatal(err)
	}
	return &http.Client{Transport: mirrorRoundTrip(func(req *http.Request) (*http.Response, error) {
		clone := req.Clone(req.Context())
		u := *clone.URL
		u.Scheme, u.Host = base.Scheme, base.Host
		clone.URL = &u
		return http.DefaultTransport.RoundTrip(clone)
	})}
}

func TestMirrorManifestNotBlockedByPackageDownload(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	packageStarted := make(chan struct{})
	releasePackage := make(chan struct{})
	released := false
	upstream := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch {
		case strings.HasSuffix(r.URL.Path, "_amd64.deb"):
			close(packageStarted)
			<-releasePackage
			_, _ = w.Write([]byte("0123456789"))
		case strings.HasSuffix(r.URL.Path, "/manifest.json"):
			_, _ = w.Write([]byte("raw unverified manifest"))
		case strings.HasSuffix(r.URL.Path, "/manifest.json.sig"):
			_, _ = w.Write([]byte("raw unverified signature"))
		default:
			http.NotFound(w, r)
		}
	}))
	defer upstream.Close()
	defer func() {
		if !released {
			close(releasePackage)
		}
	}()
	f.server.mirrorHTTPClient = redirectedMirrorClient(t, upstream)

	packageDone := make(chan int, 1)
	go func() {
		packageDone <- mirrorRequest(t, f.server, "tahtapilot_0.023_amd64.deb", "", "192.0.2.6").Code
	}()
	select {
	case <-packageStarted:
	case <-time.After(time.Second):
		t.Fatal("upstream package request did not start")
	}

	manifestDone := make(chan int, 1)
	go func() {
		manifestDone <- mirrorRequest(t, f.server, "manifest.json", "", "192.0.2.7").Code
	}()
	select {
	case status := <-manifestDone:
		if status != http.StatusOK {
			t.Errorf("manifest during package download returned %d", status)
		}
	case <-time.After(time.Second):
		t.Error("manifest was blocked by the package download for over 1 second")
	}
	close(releasePackage)
	released = true
	select {
	case status := <-packageDone:
		if status != http.StatusOK {
			t.Errorf("package download returned %d", status)
		}
	case <-time.After(2 * time.Second):
		t.Error("package download did not finish")
	}
}

func TestMirrorDownloadSurvivesClientCancel(t *testing.T) {
	f := newUpdateMirrorFixture(t)
	firstPartSent := make(chan struct{})
	continueDownload := make(chan struct{})
	released := false
	upstream := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasSuffix(r.URL.Path, "_amd64.deb") {
			http.NotFound(w, r)
			return
		}
		f.packageGets.Add(1)
		_, _ = w.Write([]byte("01234"))
		w.(http.Flusher).Flush()
		close(firstPartSent)
		<-continueDownload
		_, _ = w.Write([]byte("56789"))
	}))
	defer upstream.Close()
	defer func() {
		if !released {
			close(continueDownload)
		}
	}()
	f.server.mirrorHTTPClient = redirectedMirrorClient(t, upstream)

	name := "tahtapilot_0.023_amd64.deb"
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	req := httptest.NewRequest(http.MethodGet, "/v1/update/"+name, nil).WithContext(ctx)
	req.Header.Set("CF-Connecting-IP", "192.0.2.8")
	firstDone := make(chan int, 1)
	go func() {
		w := httptest.NewRecorder()
		f.server.Handler().ServeHTTP(w, req)
		firstDone <- w.Code
	}()
	select {
	case <-firstPartSent:
	case <-time.After(time.Second):
		t.Fatal("package did not start streaming")
	}
	cancel()
	time.Sleep(40 * time.Millisecond)
	close(continueDownload)
	released = true
	select {
	case <-firstDone:
	case <-time.After(2 * time.Second):
		t.Fatal("cancelled client request did not complete")
	}
	target := filepath.Join(filepath.Dir(f.server.cfg.DBPath), "update-cache", name)
	if contents, err := os.ReadFile(target); err != nil || string(contents) != "0123456789" {
		t.Fatalf("cancelled client prevented cache fill: contents=%q err=%v", contents, err)
	}
	got := mirrorRequest(t, f.server, name, "", "192.0.2.9")
	if got.Code != http.StatusOK || got.Body.String() != "0123456789" || f.packageGets.Load() != 1 {
		t.Fatalf("cached second request: status=%d body=%q upstream=%d", got.Code, got.Body.String(), f.packageGets.Load())
	}
}
