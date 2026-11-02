package server

import (
	"bufio"
	"encoding/json"
	"io"
	"log/slog"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

func newTestServer(t *testing.T) *httptest.Server {
	t.Helper()
	cfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	cfg.DBPath = filepath.Join(t.TempDir(), "server.db")
	srv, err := New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = srv.Close() })
	ts := httptest.NewServer(srv.Handler())
	t.Cleanup(ts.Close)
	return ts
}

func TestHealthz(t *testing.T) {
	ts := newTestServer(t)
	res, err := http.Get(ts.URL + "/healthz")
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	var body map[string]any
	if err := json.NewDecoder(res.Body).Decode(&body); err != nil {
		t.Fatal(err)
	}
	if res.StatusCode != 200 || body["ok"] != true {
		t.Fatalf("unexpected health response %d %v", res.StatusCode, body)
	}
}

func TestSPACacheHeaders(t *testing.T) {
	f := newControllerTestFixture(t)
	dir := t.TempDir()
	f.server.cfg.WebDir = dir
	if err := os.MkdirAll(filepath.Join(dir, "assets"), 0700); err != nil {
		t.Fatal(err)
	}
	for name, content := range map[string]string{
		"index.html":           "TP_SPA_INDEX",
		"assets/x-1a2b.js":     "TP_ASSET",
		"icon-192.png":         "TP_ICON",
		"manifest.webmanifest": "{}",
		"sw.js":                "TP_SW",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0600); err != nil {
			t.Fatal(err)
		}
	}
	web := httptest.NewServer(f.server.Handler())
	defer web.Close()

	for _, tc := range []struct {
		path  string
		cache string
	}{
		{"/", "no-cache"},
		{"/e/abc", "no-cache"},
		{"/index.html", "no-cache"},
		{"/assets/x-1a2b.js", "public, max-age=31536000, immutable"},
		{"/icon-192.png", "public, max-age=3600"},
		{"/manifest.webmanifest", "no-cache"},
		{"/sw.js", "no-cache"},
	} {
		t.Run(tc.path, func(t *testing.T) {
			resp, err := http.Get(web.URL + tc.path)
			if err != nil {
				t.Fatal(err)
			}
			defer resp.Body.Close()
			if resp.StatusCode != http.StatusOK {
				t.Fatalf("%s returned %d, want 200", tc.path, resp.StatusCode)
			}
			if got := resp.Header.Get("Cache-Control"); got != tc.cache {
				t.Fatalf("%s Cache-Control = %q, want %q", tc.path, got, tc.cache)
			}
		})
	}
}

func TestLabPageServedWithoutSpaFallback(t *testing.T) {
	f := newControllerTestFixture(t)
	dir := t.TempDir()
	f.server.cfg.WebDir = dir
	for name, content := range map[string]string{
		"index.html": "PHONE_SPA", "lab.html": "LAB_ONLY",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0600); err != nil {
			t.Fatal(err)
		}
	}
	for _, page := range []string{"/lab", "/lab/"} {
		rec := httptest.NewRecorder()
		f.server.Handler().ServeHTTP(rec, httptest.NewRequest(http.MethodGet, page, nil))
		if rec.Code != http.StatusOK || rec.Body.String() != "LAB_ONLY" || rec.Header().Get("Cache-Control") != "no-cache" {
			t.Fatalf("%s returned %d %q cache %q", page, rec.Code, rec.Body.String(), rec.Header().Get("Cache-Control"))
		}
	}
	for _, page := range []string{"/lab/unknown", "/lab.html/unknown"} {
		rec := httptest.NewRecorder()
		f.server.Handler().ServeHTTP(rec, httptest.NewRequest(http.MethodGet, page, nil))
		if rec.Code != http.StatusNotFound || strings.Contains(rec.Body.String(), "PHONE_SPA") {
			t.Fatalf("%s unexpectedly used the phone SPA: %d %q", page, rec.Code, rec.Body.String())
		}
	}
	if err := os.Remove(filepath.Join(dir, "lab.html")); err != nil {
		t.Fatal(err)
	}
	rec := httptest.NewRecorder()
	f.server.Handler().ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/lab", nil))
	if rec.Code != http.StatusNotFound || strings.Contains(rec.Body.String(), "PHONE_SPA") {
		t.Fatalf("missing lab page fell back to phone: %d %q", rec.Code, rec.Body.String())
	}
}

func TestSharePostRedirects(t *testing.T) {
	f := newControllerTestFixture(t)
	req := httptest.NewRequest(http.MethodPost, "/paylas", strings.NewReader("shared"))
	rec := httptest.NewRecorder()
	f.server.Handler().ServeHTTP(rec, req)
	if rec.Code != http.StatusSeeOther || rec.Header().Get("Location") != "/" {
		t.Fatalf("share redirect = %d %q, want 303 /", rec.Code, rec.Header().Get("Location"))
	}
}

func TestServiceWorkerNoCache(t *testing.T) {
	f := newControllerTestFixture(t)
	dir := t.TempDir()
	f.server.cfg.WebDir = dir
	for name, contents := range map[string]string{
		"index.html": "index", "sw.js": "worker", "manifest.webmanifest": "{}",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(contents), 0600); err != nil {
			t.Fatal(err)
		}
	}
	for _, pathname := range []string{"/sw.js", "/manifest.webmanifest"} {
		req := httptest.NewRequest(http.MethodGet, pathname, nil)
		rec := httptest.NewRecorder()
		f.server.Handler().ServeHTTP(rec, req)
		if rec.Code != http.StatusOK || rec.Header().Get("Cache-Control") != "no-cache" {
			t.Fatalf("%s returned %d with cache %q", pathname, rec.Code, rec.Header().Get("Cache-Control"))
		}
	}
}

func TestControllerRequiresUpgrade(t *testing.T) {
	ts := newTestServer(t)
	res, err := http.Get(ts.URL + "/v1/controller/ws")
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	var body map[string]string
	if err := json.NewDecoder(res.Body).Decode(&body); err != nil {
		t.Fatal(err)
	}
	if res.StatusCode != http.StatusUpgradeRequired || body["error"] != "websocket upgrade required" {
		t.Fatalf("status = %d, response = %v", res.StatusCode, body)
	}
}

func TestProbeHold(t *testing.T) {
	ts := newTestServer(t)
	start := time.Now()
	res, err := http.Get(ts.URL + "/v1/probe/hold?s=1")
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	if res.StatusCode != 200 {
		t.Fatalf("status = %d", res.StatusCode)
	}
	if time.Since(start) < 900*time.Millisecond {
		t.Fatal("hold returned too early")
	}

	bad, err := http.Get(ts.URL + "/v1/probe/hold?s=x")
	if err != nil {
		t.Fatal(err)
	}
	bad.Body.Close()
	if bad.StatusCode != http.StatusBadRequest {
		t.Fatalf("status = %d, want 400", bad.StatusCode)
	}
}

func TestProbeWebSocketHandshake(t *testing.T) {
	ts := newTestServer(t)
	conn, err := net.Dial("tcp", strings.TrimPrefix(ts.URL, "http://"))
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(3 * time.Second))
	_, _ = io.WriteString(conn, "GET /v1/probe/ws HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n"+
		"Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")

	r := bufio.NewReader(conn)
	res, err := http.ReadResponse(r, nil)
	if err != nil {
		t.Fatal(err)
	}
	if res.StatusCode != http.StatusSwitchingProtocols {
		t.Fatalf("status = %d", res.StatusCode)
	}
	// RFC 6455 §1.3 example key/accept pair.
	if got := res.Header.Get("Sec-WebSocket-Accept"); got != "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=" {
		t.Fatalf("accept = %q", got)
	}
	frame := make([]byte, 4)
	if _, err := io.ReadFull(r, frame); err != nil {
		t.Fatal(err)
	}
	if string(frame[2:]) != "ok" {
		t.Fatalf("frame payload = %q", frame[2:])
	}
}
