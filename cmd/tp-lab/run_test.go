package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

func scenarioFixture(t *testing.T, scenario string, stateCode int) (runtimeConfig, func(), *int) {
	t.Helper()
	var intentCalls int
	s := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == "POST" && strings.HasSuffix(r.URL.Path, "/commands"):
			var req struct{ Kind string }
			_ = json.NewDecoder(r.Body).Decode(&req)
			if req.Kind == "intent" {
				intentCalls++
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
	return cfg, s.Close, &intentCalls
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
	cfg, closeServer, intentCalls := scenarioFixture(t, `{
		"name":"stops",
		"steps":[
			{"do":"info"},
			{"do":"expect","path":"scene.kind","equals":"attention"},
			{"do":"intent","type":"program.act","args":{"action":"next"}}
		]
	}`, 200)
	defer closeServer()
	dir := filepath.Join(cfg.Root, "failure")
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"run", "scenario.json", "-o", dir}, &out, cfg)
	if code != 1 || err == nil {
		t.Fatalf("code=%d err=%v", code, err)
	}
	if *intentCalls != 0 {
		t.Fatalf("scenario continued after failure (%d intents)", *intentCalls)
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
			{Index: 2, Action: "intent", OK: false, Error: "not_found", Duration: 12 * time.Millisecond},
		},
		Shots: []string{"02-onay.jpg"},
		Logs:  []string{"last log line"},
	})
	for _, s := range []string{
		"# Laboratuvar: smoke", "| # | Adım | Sonuç | Süre |",
		"| 1 | info | geçti |", "| 2 | intent | kaldı: not_found |",
		"02-onay.jpg", "last log line", "02.11.2026", "0.031",
	} {
		if !strings.Contains(got, s) {
			t.Fatalf("report missing %q: %s", s, got)
		}
	}
}

func TestRepeatJudgesAttemptsAndContinues(t *testing.T) {
	for _, failures := range []int{1, 2} {
		t.Run(fmt.Sprint(failures), func(t *testing.T) {
			var polls atomic.Int32
			server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
				switch {
				case r.URL.Path == "/v1/lab/boards":
					labBoardList(w, testBoardA)
				case strings.HasSuffix(r.URL.Path, "/commands") && r.Method == "POST":
					w.WriteHeader(http.StatusAccepted)
					_, _ = fmt.Fprintf(w, "{\"id\":%q}", testCommandID)
				case strings.Contains(r.URL.Path, "/commands/"):
					labStatus(w, "info", "done", "")
				case strings.HasSuffix(r.URL.Path, "/state"):
					if int(polls.Add(1)) <= failures {
						w.WriteHeader(http.StatusInternalServerError)
						_, _ = w.Write([]byte("{\"error\":\"test_failure\"}"))
					} else {
						_, _ = w.Write([]byte("{\"scene\":{\"kind\":\"idle\"}}"))
					}
				default:
					http.NotFound(w, r)
				}
			})
			defer server.Close()
			cfg := testConfig(t, server)
			path := filepath.Join(cfg.Root, "scenario.json")
			scenario := `{"name":"repeat-test","steps":[{"do":"repeat","name":"trial","times":3,"minPass":2,"steps":[{"do":"until","path":"scene.kind","equals":"idle","maxMs":5000}]},{"do":"repeat","name":"later","times":1,"minPass":1,"steps":[{"do":"until","path":"scene.kind","equals":"idle","maxMs":5000}]}]}`
			if err := os.WriteFile(path, []byte(scenario), 0600); err != nil {
				t.Fatal(err)
			}
			dir := filepath.Join(cfg.Root, "output")
			var out bytes.Buffer
			code, err := execute(t.Context(), []string{"run", path, "-o", dir}, &out, cfg)
			if (code == 0 && err == nil) != (failures == 1) || polls.Load() != 4 {
				t.Fatalf("code=%d err=%v attempts=%d", code, err, polls.Load())
			}
			raw, err := os.ReadFile(filepath.Join(dir, "report.md"))
			if err != nil {
				t.Fatal(err)
			}
			want := fmt.Sprintf("| trial | %d/3 | 2 |", 3-failures)
			if !strings.Contains(string(raw), want) || !strings.Contains(string(raw), "| later | 1/1 | 1 |") ||
				!strings.Contains(string(raw), "p50") || !strings.Contains(string(raw), "p95") {
				t.Fatalf("missing summary rows: %s", raw)
			}
		})
	}
}

func TestUntilMaxMsRejectsSlowMatch(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		time.Sleep(50 * time.Millisecond)
		_, _ = w.Write([]byte("{\"scene\":{\"kind\":\"idle\"}}"))
	})
	defer server.Close()
	c, err := newLabClient(testConfig(t, server))
	if err != nil {
		t.Fatal(err)
	}
	step := scenarioStep{Do: "until", Path: "scene.kind", Equals: json.RawMessage("\"idle\""), TimeoutMs: 1000, MaxMs: 10}
	_, _, err = c.scenarioStep(t.Context(), boardItem{Board: testBoardA}, step, 1, t.TempDir(), &runState{})
	if err == nil {
		t.Fatal("slow until passed maxMs")
	}
}

func TestUntilMatchesSentMaterial(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/material") {
			w.WriteHeader(http.StatusCreated)
			_, _ = fmt.Fprintf(w, "{\"materialId\":%q}", testCommandID)
			return
		}
		_, _ = fmt.Fprintf(w, "{\"scene\":{\"materialId\":%q}}", testCommandID)
	})
	defer server.Close()
	c, err := newLabClient(testConfig(t, server))
	if err != nil {
		t.Fatal(err)
	}
	board, state := boardItem{Board: testBoardA}, &runState{}
	if _, _, err := c.scenarioStep(t.Context(), board, scenarioStep{Do: "send", Generate: "pdf", Unique: true}, 1, t.TempDir(), state); err != nil {
		t.Fatal(err)
	}
	step := scenarioStep{Do: "until", Path: "scene.materialId", Equals: json.RawMessage("\"$sent\""), TimeoutMs: 1000}
	if _, _, err := c.scenarioStep(t.Context(), board, step, 2, t.TempDir(), state); err != nil || state.sent != testCommandID {
		t.Fatalf("sent material = %q, err=%v", state.sent, err)
	}
}
