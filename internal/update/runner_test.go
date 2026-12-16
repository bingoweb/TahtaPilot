package update

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestExecRunnerRunsOnlySystemctl(t *testing.T) {
	for _, name := range []string{"apt-get", "dpkg", "sh", "/usr/bin/systemctl"} {
		_, err := ExecRunner{}.Run(context.Background(), name, "update")
		if err == nil || err.Error() != "unsupported update command" {
			t.Fatalf("%s: err = %v", name, err)
		}
	}
}

func TestFetchBytesRefusesNon200AndOversize(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/missing" {
			http.NotFound(w, r)
			return
		}
		_, _ = w.Write([]byte(strings.Repeat("x", 11)))
	}))
	defer srv.Close()
	if _, err := fetchBytes(context.Background(), srv.Client(), srv.URL+"/missing", 64); err == nil || err.Error() != "HTTP 404" {
		t.Fatalf("404: err = %v", err)
	}
	if _, err := fetchBytes(context.Background(), srv.Client(), srv.URL+"/big", 10); err == nil || !strings.Contains(err.Error(), "size limit") {
		t.Fatalf("oversize: err = %v", err)
	}
	got, err := fetchBytes(context.Background(), srv.Client(), srv.URL+"/ok", 11)
	if err != nil || string(got) != strings.Repeat("x", 11) {
		t.Fatalf("exact size: %q, %v", got, err)
	}
}
