package main

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func scenarioFixture(t *testing.T, scenario string, stateCode int) (runtimeConfig, func(), *int) {
	t.Helper()
	var pressCalls int
	s := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == "POST" && strings.HasSuffix(r.URL.Path, "/commands"):
			var req struct{ Kind string }
			_ = json.NewDecoder(r.Body).Decode(&req)
			if req.Kind == "press" {
				pressCalls++
			}
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case r.URL.Path == "/v1/lab/commands/"+testCommandID:
			labStatus(w, "info", "done", "")
		case r.URL.Path == "/v1/lab/shots/"+testCommandID:
			_, _ = w.Write([]byte{0xff, 0xd8, 0xff, 0xe0, 9})
		case strings.HasSuffix(r.URL.Path, "/state"):
			if stateCode == 404 {
				w.WriteHeader(http.StatusNotFound)
				_, _ = w.Write([]byte(`{"error":"no_state"}`))
			} else {
				_, _ = w.Write([]byte(`{"scene":{"kind":"idle"},"rev":2}`))
			}
		default:
			http.NotFound(w, r)
		}
	})
	cfg := testConfig(t, s)
	filename := filepath.Join(cfg.Root, "scenario.json")
	if err := os.WriteFile(filename, []byte(scenario), 0600); err != nil {
		t.Fatal(err)
	}
	return cfg, s.Close, &pressCalls
}

func TestScenarioPassWritesReport(t *testing.T) {
	cfg, closeServer, _ := scenarioFixture(t, `{
		"name":"passing",
		"steps":[
			{"do":"info"},
			{"do":"shot","name":"goruntu"},
			{"do":"until","path":"scene.kind","equals":"idle","timeoutMs":2000},
			{"do":"expect","path":"scene.kind","equals":"idle"}
		]
	}`, 200)
	defer closeServer()
	dir := filepath.Join(cfg.Root, "outputs")
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"run", "scenario.json", "-o", dir}, &out, cfg)
	if code != 0 || err != nil {
		t.Fatalf("code=%d err=%v", code, err)
	}
	report, err := os.ReadFile(filepath.Join(dir, "report.md"))
	if err != nil {
		t.Fatal(err)
	}
	body := string(report)
	for _, required := range []string{"# Laboratuvar: passing", testBoardA[:8], "0.025", "| # | Adım | Sonuç | Süre |", "geçti", "02-goruntu.jpg"} {
		if !strings.Contains(body, required) {
			t.Fatalf("missing %q from %s", required, body)
		}
	}
	if jpg, err := os.ReadFile(filepath.Join(dir, "02-goruntu.jpg")); err != nil || !bytes.HasPrefix(jpg, []byte{0xff, 0xd8, 0xff}) {
		t.Fatalf("image = %x, %v", jpg, err)
	}
}

func TestScenarioStopsAtFirstFailure(t *testing.T) {
	cfg, closeServer, pressCalls := scenarioFixture(t, `{
		"name":"stops",
		"steps":[
			{"do":"info"},
			{"do":"expect","path":"scene.kind","equals":"attention"},
			{"do":"press","target":"handle.open"}
		]
	}`, 200)
	defer closeServer()
	dir := filepath.Join(cfg.Root, "failure")
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"run", "scenario.json", "-o", dir}, &out, cfg)
	if code != 1 || err == nil {
		t.Fatalf("code=%d err=%v", code, err)
	}
	if *pressCalls != 0 {
		t.Fatalf("scenario continued after failure (%d presses)", *pressCalls)
	}
	report, err := os.ReadFile(filepath.Join(dir, "report.md"))
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(report), "kaldı") || strings.Contains(string(report), "| 3 |") {
		t.Fatalf("bad failure report: %s", report)
	}
}

func TestUntilTimesOut(t *testing.T) {
	cfg, closeServer, _ := scenarioFixture(t, `{
		"name":"timeout",
		"steps":[{"do":"until","path":"scene.kind","equals":"attention","timeoutMs":60}]
	}`, 404)
	defer closeServer()
	var out bytes.Buffer
	start := time.Now()
	dir := filepath.Join(cfg.Root, "timeout")
	code, err := execute(context.Background(), []string{"run", "scenario.json", "-o", dir}, &out, cfg)
	if code != 1 || err == nil || !strings.Contains(err.Error(), "timeout") {
		t.Fatalf("code=%d err=%v", code, err)
	}
	if time.Since(start) > 2*time.Second {
		t.Fatal("timeout overran its bound")
	}
	if _, err := os.Stat(filepath.Join(dir, "report.md")); err != nil {
		t.Fatalf("missing report: %v", err)
	}
}

func TestReportTableTurkish(t *testing.T) {
	start := time.Date(2026, 11, 2, 15, 0, 0, 0, time.FixedZone("TRT", 3*3600))
	got := renderReport(reportData{
		Name: "smoke", Board: testBoardA, Version: "0.031", Started: start,
		Steps: []stepResult{
			{Index: 1, Action: "info", OK: true, Duration: 75 * time.Millisecond},
			{Index: 2, Action: "press", OK: false, Error: "not_found", Duration: 12 * time.Millisecond},
		},
		Shots: []string{"02-onay.jpg"},
		Logs:  []string{"last log line"},
	})
	for _, s := range []string{
		"# Laboratuvar: smoke", "| # | Adım | Sonuç | Süre |",
		"| 1 | info | geçti |", "| 2 | press | kaldı: not_found |",
		"02-onay.jpg", "last log line", "02.11.2026", "0.031",
	} {
		if !strings.Contains(got, s) {
			t.Fatalf("report missing %q: %s", s, got)
		}
	}
}
