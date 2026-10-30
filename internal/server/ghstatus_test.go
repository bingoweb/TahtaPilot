package server

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestStatusSuccessAndFailure(t *testing.T) {
	type captured struct {
		path    string
		auth    string
		accept  string
		version string
		value   githubStatus
	}
	requests := make(chan captured, 2)
	mock := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer r.Body.Close()
		var payload githubStatus
		if err := json.NewDecoder(r.Body).Decode(&payload); err != nil {
			t.Error(err)
		}
		requests <- captured{r.URL.Path, r.Header.Get("Authorization"), r.Header.Get("Accept"),
			r.Header.Get("X-GitHub-Api-Version"), payload}
		w.WriteHeader(http.StatusCreated)
	}))
	defer mock.Close()
	s, _, _, _ := authFixture(t)
	s.cfg.GitHubStatusToken = "test-only-token"
	s.cfg.GitHubStatusRepo = "bingoweb/TahtaPilot"
	s.githubStatusURL = mock.URL
	s.githubHTTPClient = mock.Client()

	success := validReport()
	if err := s.postGitHubStatus(context.Background(), "Board", success); err != nil {
		t.Fatal(err)
	}
	got := <-requests
	if got.path != "/repos/bingoweb/TahtaPilot/statuses/"+reportTestCommit ||
		got.auth != "Bearer test-only-token" || got.accept != "application/vnd.github+json" ||
		got.version != "2022-11-28" || got.value.State != "success" ||
		got.value.Context != "tahta/Board" || got.value.Description != "0.023 · 5/5 geçti" {
		t.Fatalf("unexpected success status: %+v", got)
	}

	failure := validReport()
	failure.Checks[2].State = "failed"
	failure.Checks[3].State = "failed"
	if err := s.postGitHubStatus(context.Background(), "Board", failure); err != nil {
		t.Fatal(err)
	}
	got = <-requests
	if got.value.State != "failure" || got.value.Description != "0.023 · shell, office başarısız" {
		t.Fatalf("unexpected failure status: %+v", got.value)
	}
}

func TestStatusSkippedWithoutToken(t *testing.T) {
	s, _, _, _ := authFixture(t)
	s.cfg.GitHubStatusToken = ""
	if err := s.postGitHubStatus(context.Background(), "Board", validReport()); err != nil {
		t.Fatalf("no token must skip without error: %v", err)
	}
}

func TestStatusTokenNeverLogged(t *testing.T) {
	const token = "token-never-in-logs"
	var output bytes.Buffer
	fake := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(503)
		_, _ = io.WriteString(w, token)
	}))
	defer fake.Close()
	s, _, _, _ := authFixture(t)
	s.log = slog.New(slog.NewTextHandler(&output, nil))
	s.cfg.GitHubStatusToken = token
	s.cfg.GitHubStatusRepo = "bingoweb/TahtaPilot"
	s.githubStatusURL = fake.URL
	s.githubHTTPClient = fake.Client()
	if err := s.postGitHubStatus(context.Background(), "Board", validReport()); err == nil {
		t.Fatal("GitHub failure must return an error")
	}
	if strings.Contains(output.String(), token) {
		t.Fatal("GitHub status token was logged")
	}
}
