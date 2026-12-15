package server

import (
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"
)

const wantHTMLPolicy = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"

func checkSecurityHeaders(t *testing.T, header http.Header, csp string) {
	t.Helper()
	for name, want := range map[string]string{
		"X-Content-Type-Options":     "nosniff",
		"Referrer-Policy":            "no-referrer",
		"Cross-Origin-Opener-Policy": "same-origin",
		"Permissions-Policy":         "camera=(self), microphone=(), geolocation=(), payment=(), usb=()",
		"Content-Security-Policy":    csp,
	} {
		values := header.Values(name)
		if want == "" {
			if len(values) != 0 {
				t.Errorf("%s = %q, want absent", name, values)
			}
		} else if len(values) != 1 || values[0] != want {
			t.Errorf("%s = %q, want %q", name, values, want)
		}
	}
	if header.Get("Strict-Transport-Security") != "" {
		t.Error("HSTS belongs to the edge")
	}
}

func TestSecurityHeaders(t *testing.T) {
	s, _, _, _ := authFixture(t)
	dir := t.TempDir()
	s.cfg.WebDir = dir
	if err := os.MkdirAll(filepath.Join(dir, "assets"), 0700); err != nil {
		t.Fatal(err)
	}
	for name, content := range map[string]string{
		"index.html":  "<!doctype html><title>Phone</title>",
		"lab.html":    "<!doctype html><title>Lab</title>",
		"extra.html":  "<!doctype html><title>Extra</title>",
		"assets/a.js": "export {}",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0600); err != nil {
			t.Fatal(err)
		}
	}
	handler := s.Handler()
	for _, tc := range []struct {
		method string
		path   string
		status int
		csp    string
		cache  string
	}{
		{http.MethodGet, "/", http.StatusOK, wantHTMLPolicy, "no-cache"},
		{http.MethodGet, "/lab", http.StatusOK, wantHTMLPolicy, "no-cache"},
		{http.MethodGet, "/lab/", http.StatusOK, wantHTMLPolicy, "no-cache"},
		{http.MethodGet, "/e/unknown", http.StatusOK, wantHTMLPolicy, "no-cache"},
		{http.MethodGet, "/extra.html", http.StatusOK, wantHTMLPolicy, "public, max-age=3600"},
		{http.MethodGet, "/assets/a.js", http.StatusOK, "", "public, max-age=31536000, immutable"},
		{http.MethodGet, "/healthz", http.StatusOK, "", "no-store"},
		{http.MethodPost, "/v1/board/invite", http.StatusUnauthorized, "", "no-store"},
	} {
		t.Run(tc.method+" "+tc.path, func(t *testing.T) {
			rec := httptest.NewRecorder()
			handler.ServeHTTP(rec, httptest.NewRequest(tc.method, tc.path, nil))
			if rec.Code != tc.status {
				t.Fatalf("status = %d, want %d", rec.Code, tc.status)
			}
			checkSecurityHeaders(t, rec.Header(), tc.csp)
			if got := rec.Header().Get("Cache-Control"); got != tc.cache {
				t.Errorf("Cache-Control = %q, want %q", got, tc.cache)
			}
		})
	}
}

func TestSecurityHeadersOnPanic(t *testing.T) {
	s, _, _, _ := authFixture(t)
	panicking := http.HandlerFunc(func(http.ResponseWriter, *http.Request) {
		panic("test panic")
	})
	rec := httptest.NewRecorder()
	s.withRecover(withSecurityHeaders(panicking)).ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/", nil))
	if rec.Code != http.StatusInternalServerError {
		t.Fatalf("status = %d, want 500", rec.Code)
	}
	checkSecurityHeaders(t, rec.Header(), "")
}
