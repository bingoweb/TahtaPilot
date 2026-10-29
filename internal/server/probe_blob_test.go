package server

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"io"
	"net/http"
	"testing"
)

func TestProbeBlobFullBody(t *testing.T) {
	ts := newTestServer(t)
	res, err := http.Get(ts.URL + "/v1/probe/blob/1m.pdf")
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	body, err := io.ReadAll(res.Body)
	if err != nil {
		t.Fatal(err)
	}
	digest := sha256.Sum256(body)
	if res.StatusCode != http.StatusOK || len(body) != 1<<20 || !bytes.HasPrefix(body, []byte("%PDF-")) {
		t.Fatalf("status=%d bytes=%d", res.StatusCode, len(body))
	}
	if res.Header.Get("X-TP-SHA256") != hex.EncodeToString(digest[:]) || res.Header.Get("Content-Type") != "application/pdf" || res.Header.Get("Cache-Control") != "no-store" {
		t.Fatalf("headers=%v", res.Header)
	}
}

func TestProbeBlobRange(t *testing.T) {
	ts := newTestServer(t)
	full, err := http.Get(ts.URL + "/v1/probe/blob/1m.pdf")
	if err != nil {
		t.Fatal(err)
	}
	want, err := io.ReadAll(full.Body)
	full.Body.Close()
	if err != nil || len(want) != 1<<20 {
		t.Fatalf("full body: %v bytes=%d", err, len(want))
	}
	req, _ := http.NewRequest(http.MethodGet, ts.URL+"/v1/probe/blob/1m.pdf", nil)
	req.Header.Set("Range", "bytes=100-199")
	res, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	got, err := io.ReadAll(res.Body)
	if err != nil {
		t.Fatal(err)
	}
	if res.StatusCode != http.StatusPartialContent || !bytes.Equal(got, want[100:200]) || res.Header.Get("Content-Range") != "bytes 100-199/1048576" {
		t.Fatalf("status=%d range=%s bytes=%d", res.StatusCode, res.Header.Get("Content-Range"), len(got))
	}
}

func TestProbeBlobUnknown(t *testing.T) {
	ts := newTestServer(t)
	res, err := http.Get(ts.URL + "/v1/probe/blob/unknown.pdf")
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	body, _ := io.ReadAll(res.Body)
	if res.StatusCode != http.StatusNotFound || !bytes.Contains(body, []byte(`"error":"not_found"`)) {
		t.Fatalf("status=%d body=%s", res.StatusCode, body)
	}
}

func TestProbeBlobRateLimited(t *testing.T) {
	ts := newTestServer(t)
	for n := 1; n <= 31; n++ {
		req, _ := http.NewRequest(http.MethodGet, ts.URL+"/v1/probe/blob/1m.pdf", nil)
		req.Header.Set("CF-Connecting-IP", "203.0.113.99")
		res, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		_, _ = io.Copy(io.Discard, res.Body)
		res.Body.Close()
		if n == 31 {
			if res.StatusCode != http.StatusTooManyRequests || res.Header.Get("Retry-After") != "60" {
				t.Fatalf("request %d status=%d retry=%q", n, res.StatusCode, res.Header.Get("Retry-After"))
			}
		} else if res.StatusCode != http.StatusOK {
			t.Fatalf("request %d status=%d", n, res.StatusCode)
		}
	}
}
