package main

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"sync/atomic"
	"testing"
)

func contentFixtureServer(t *testing.T, failures int, mismatch bool) (*httptest.Server, *atomic.Int32) {
	t.Helper()
	calls := &atomic.Int32{}
	sizes := map[string]int{"1m.pdf": 1 << 20, "3m.jpg": 3 << 20, "10m.pdf": 10 << 20, "50m.pdf": 50 << 20}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		name := strings.TrimPrefix(r.URL.Path, "/v1/probe/blob/")
		size, ok := sizes[name]
		if !ok {
			http.NotFound(w, r)
			return
		}
		if name == "1m.pdf" && int(calls.Add(1)) <= failures {
			w.Header().Set("Content-Type", "text/html")
			w.WriteHeader(http.StatusServiceUnavailable)
			_, _ = io.WriteString(w, "<title>MEB Erişim Engeli</title>")
			return
		}
		data := bytes.Repeat([]byte{'A'}, size)
		sum := sha256.Sum256(data)
		digest := hex.EncodeToString(sum[:])
		if mismatch && name == "1m.pdf" {
			digest = strings.Repeat("0", 64)
		}
		w.Header().Set("X-TP-SHA256", digest)
		if name == "10m.pdf" && r.Header.Get("Range") == "bytes=5242880-" {
			w.Header().Set("Content-Range", fmt.Sprintf("bytes 5242880-%d/%d", size-1, size))
			w.Header().Set("Content-Length", strconv.Itoa(size-(5<<20)))
			w.WriteHeader(http.StatusPartialContent)
			_, _ = w.Write(data[5<<20:])
			return
		}
		w.Header().Set("Content-Length", strconv.Itoa(size))
		_, _ = w.Write(data)
	}))
	t.Cleanup(server.Close)
	return server, calls
}

func TestContentChecksPass(t *testing.T) {
	ts, _ := contentFixtureServer(t, 0, false)
	checks := measureContentChecks(context.Background(), ts.Client(), ts.URL)
	if len(checks) != 5 {
		t.Fatalf("checks=%d want 5", len(checks))
	}
	for i, name := range []string{"blob1m", "jpg3m", "blob10m", "blob50m", "range"} {
		if checks[i].Name != name || checks[i].State != "passed" || checks[i].Code != "ok" || checks[i].Detail == "" {
			t.Fatalf("%s: %+v", name, checks[i])
		}
	}
}

func TestContentChecksRetry503(t *testing.T) {
	ts, calls := contentFixtureServer(t, 2, false)
	checks := measureContentChecks(context.Background(), ts.Client(), ts.URL)
	if checks[0].Code != "ok" || checks[0].Attempt != 3 || calls.Load() != 3 {
		t.Fatalf("retry=%+v attempts=%d", checks[0], calls.Load())
	}
}

func TestContentChecksShaMismatch(t *testing.T) {
	ts, _ := contentFixtureServer(t, 0, true)
	checks := measureContentChecks(context.Background(), ts.Client(), ts.URL)
	if checks[0].Code != "sha_mismatch" || checks[0].State != "failed" {
		t.Fatalf("check=%+v", checks[0])
	}
}
