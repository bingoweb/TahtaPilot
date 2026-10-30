package server

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"strings"
	"time"
)

type githubStatus struct {
	State       string `json:"state"`
	Context     string `json:"context"`
	Description string `json:"description"`
}

// postGitHubStatus uses only the server's credential. The board cannot submit
// a GitHub token, and response bodies are never logged.
func (s *Server) postGitHubStatus(ctx context.Context, boardName string, report boardReport) error {
	if s.cfg.GitHubStatusToken == "" {
		return nil
	}
	state := "success"
	passed := 0
	var failed []string
	for _, check := range report.Checks {
		if check.State == "passed" {
			passed++
		} else {
			state = "failure"
			failed = append(failed, check.Name)
		}
	}
	description := fmt.Sprintf("%s · %d/%d geçti", report.Version, passed, len(report.Checks))
	if len(failed) > 0 {
		description = fmt.Sprintf("%s · %s başarısız", report.Version, strings.Join(failed, ", "))
	}
	runes := []rune(description)
	if len(runes) > 140 {
		description = string(runes[:140])
	}
	payload, err := json.Marshal(githubStatus{
		State: state, Context: "tahta/" + boardName, Description: description,
	})
	if err != nil {
		return err
	}
	base := s.githubStatusURL
	if base == "" {
		base = "https://api.github.com"
	}
	repo := s.cfg.GitHubStatusRepo
	if repo == "" {
		repo = "bingoweb/TahtaPilot"
	}
	target := strings.TrimRight(base, "/") + "/repos/" + repo + "/statuses/" + report.Commit
	requestCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(requestCtx, "POST", target, bytes.NewReader(payload))
	if err != nil {
		return fmt.Errorf("create GitHub status request")
	}
	req.Header.Set("Authorization", "Bearer "+s.cfg.GitHubStatusToken)
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	req.Header.Set("Content-Type", "application/json")
	client := s.githubHTTPClient
	if client == nil {
		client = http.DefaultClient
	}
	res, err := client.Do(req)
	if err != nil {
		return fmt.Errorf("send GitHub status request")
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusCreated {
		return fmt.Errorf("GitHub status HTTP %d", res.StatusCode)
	}
	return nil
}
