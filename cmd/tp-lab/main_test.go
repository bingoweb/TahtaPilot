package main

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

const testBoardA = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
const testBoardB = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
const testCommandID = "ABCDEFGHIJKLMNOPQRSTUV"

func labServer(t *testing.T, handler func(http.ResponseWriter, *http.Request)) *httptest.Server {
	t.Helper()
	return httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "Bearer test-token" {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		handler(w, r)
	}))
}

func testConfig(t *testing.T, server *httptest.Server) runtimeConfig {
	t.Helper()
	return runtimeConfig{URL: server.URL, Token: "test-token", Home: t.TempDir(),
		Root: t.TempDir(), HTTP: server.Client(), Now: func() time.Time {
			return time.Date(2026, 11, 2, 12, 0, 0, 0, time.FixedZone("TRT", 3*3600))
		}}
}

func labBoardList(w http.ResponseWriter, board string) {
	_ = json.NewEncoder(w).Encode([]map[string]any{
		{"board": board, "short": board[:8], "name": "Room", "version": "0.025",
			"online": true, "lastSeenAt": 123, "controlled": false},
	})
}

func labStatus(w http.ResponseWriter, kind, status, errorCode string) {
	_ = json.NewEncoder(w).Encode(map[string]any{
		"id": testCommandID, "board": testBoardA, "kind": kind, "status": status,
		"ok": status == "done", "error": errorCode, "data": map[string]any{"version": "0.025"},
		"shot": "/v1/lab/shots/" + testCommandID,
	})
}

func TestTokenFromFile(t *testing.T) {
	home := t.TempDir()
	dir := filepath.Join(home, ".tahtapilot")
	if err := os.MkdirAll(dir, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "lab-token.txt"), []byte("\n secret-from-file \r\n"), 0600); err != nil {
		t.Fatal(err)
	}
	token, err := readToken("", home)
	if err != nil || token != "secret-from-file" {
		t.Fatalf("file token lookup failed: %v", err)
	}
	token, err = readToken(" env-secret ", home)
	if err != nil || token != "env-secret" {
		t.Fatalf("environment token override failed: %v", err)
	}
}

func TestTokenMissingExit2(t *testing.T) {
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"boards"}, &out, runtimeConfig{
		Home: t.TempDir(), URL: "http://127.0.0.1:1",
	})
	if code != 2 || err == nil || err.Error() != "lab token not found" {
		t.Fatalf("code=%d err=%v", code, err)
	}
	if out.Len() != 0 {
		t.Fatalf("missing token wrote output: %q", out.String())
	}
}

func TestPicksNewestOnlineBoard(t *testing.T) {
	var chosen string
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			_ = json.NewEncoder(w).Encode([]map[string]any{
				{"board": strings.Repeat("c", 64), "online": false, "lastSeenAt": 400},
				{"board": testBoardA, "online": true, "lastSeenAt": 100},
				{"board": testBoardB, "online": true, "lastSeenAt": 200},
			})
		case r.Method == "POST" && strings.HasSuffix(r.URL.Path, "/commands"):
			chosen = strings.TrimSuffix(strings.TrimPrefix(r.URL.Path, "/v1/lab/boards/"), "/commands")
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case strings.HasPrefix(r.URL.Path, "/v1/lab/commands/"):
			labStatus(w, "info", "done", "")
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"info"}, &out, testConfig(t, server))
	if code != 0 || err != nil || chosen != testBoardB {
		t.Fatalf("code=%d err=%v board=%q", code, err, chosen)
	}
	if !strings.Contains(out.String(), "0.025") {
		t.Fatalf("info output = %q", out.String())
	}
}

func TestRootPrintsOutputAndExitStatus(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == http.MethodPost && r.URL.Path == "/v1/lab/boards/"+testBoardA+"/commands":
			var body struct {
				Kind string
				Args map[string]any
			}
			if err := json.NewDecoder(r.Body).Decode(&body); err != nil || body.Kind != "root" ||
				body.Args["cmd"] != "ps -ef | grep -c x" || body.Args["timeoutS"] != float64(120) {
				t.Errorf("unexpected root command: %+v, %v", body, err)
			}
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case r.URL.Path == "/v1/lab/commands/"+testCommandID:
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `","kind":"root","status":"done","ok":true,"data":{"exit":3,"timedOut":false,"stdout":"out\n","stderr":"err\n","truncated":false,"ms":5}}`))
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"--board", testBoardA, "root", "--timeout", "120", "--", "ps", "-ef", "|", "grep", "-c", "x"}, &out, testConfig(t, server))
	if code != 3 || err != nil || out.String() != "out\nerr\n" {
		t.Fatalf("code=%d err=%v out=%q", code, err, out.String())
	}
	if code, err := execute(context.Background(), []string{"--board", testBoardA, "root", "--timeout", "301", "id"}, &out, testConfig(t, server)); code != 1 || err == nil {
		t.Fatalf("timeout 301: code=%d err=%v", code, err)
	}
}

func TestProbePrintsData(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == http.MethodPost && r.URL.Path == "/v1/lab/boards/"+testBoardA+"/commands":
			var body struct {
				Kind string
				Args map[string]any
			}
			if err := json.NewDecoder(r.Body).Decode(&body); err != nil || body.Kind != "probe" || body.Args == nil || len(body.Args) != 0 {
				t.Errorf("unexpected probe command: %+v, %v", body, err)
			}
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case r.URL.Path == "/v1/lab/commands/"+testCommandID:
			labStatus(w, "probe", "done", "")
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	for _, asJSON := range []bool{false, true} {
		args := []string{"probe", "--board", testBoardA}
		if asJSON {
			args = append(args, "--json")
		}
		var out bytes.Buffer
		code, err := execute(context.Background(), args, &out, testConfig(t, server))
		if code != 0 || err != nil {
			t.Fatalf("code=%d err=%v", code, err)
		}
		var data map[string]any
		if json.Unmarshal(out.Bytes(), &data) != nil {
			t.Fatalf("invalid JSON output: %s", out.String())
		}
		if asJSON {
			data, _ = data["data"].(map[string]any)
		}
		if data["version"] != "0.025" || (!asJSON && !strings.Contains(out.String(), "\n  ")) {
			t.Fatalf("unexpected probe output: %s", out.String())
		}
	}
}

func TestShotSavesJpeg(t *testing.T) {
	jpg := []byte{0xff, 0xd8, 0xff, 0xe0, 1, 2, 3}
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == "POST" && strings.HasSuffix(r.URL.Path, "/commands"):
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case strings.HasPrefix(r.URL.Path, "/v1/lab/commands/"):
			labStatus(w, "shot", "done", "")
		case strings.HasPrefix(r.URL.Path, "/v1/lab/shots/"):
			w.Header().Set("Content-Type", "image/jpeg")
			_, _ = w.Write(jpg)
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	path := filepath.Join(t.TempDir(), "capture.jpg")
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"--board", testBoardA[:8], "shot", "-o", path}, &out, testConfig(t, server))
	if code != 0 || err != nil {
		t.Fatalf("code=%d err=%v", code, err)
	}
	got, err := os.ReadFile(path)
	if err != nil || !bytes.Equal(got, jpg) {
		t.Fatalf("shot = %x err=%v", got, err)
	}
	if !strings.Contains(out.String(), path) {
		t.Fatalf("shot output = %q", out.String())
	}
}

func TestExpiredExit1(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case r.Method == "POST" && strings.HasSuffix(r.URL.Path, "/commands"):
			w.WriteHeader(http.StatusAccepted)
			_, _ = w.Write([]byte(`{"id":"` + testCommandID + `"}`))
		case strings.HasPrefix(r.URL.Path, "/v1/lab/commands/"):
			labStatus(w, "selftest", "expired", "timeout")
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"selftest"}, &out, testConfig(t, server))
	if code != 1 || err == nil || !strings.Contains(err.Error(), "timeout") {
		t.Fatalf("code=%d err=%v", code, err)
	}
}

func TestAwaitCommandNamesUnansweredBoard(t *testing.T) {
	server := labServer(t, func(_ http.ResponseWriter, r *http.Request) {
		<-r.Context().Done()
	})
	defer server.Close()
	client, err := newLabClient(testConfig(t, server))
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithTimeout(t.Context(), 50*time.Millisecond)
	defer cancel()
	_, _, err = client.awaitCommand(ctx, testCommandID)
	if err == nil || err.Error() != "board did not answer within 90 s" {
		t.Fatalf("unanswered board: %v", err)
	}
}

func TestNoOnlineBoardExit3(t *testing.T) {
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte(`[{"board":"` + testBoardA + `","online":false,"lastSeenAt":100}]`))
	})
	defer server.Close()
	var out bytes.Buffer
	code, err := execute(context.Background(), []string{"info"}, &out, testConfig(t, server))
	if code != 3 || err == nil || err.Error() != "no board online" {
		t.Fatalf("code=%d err=%v", code, err)
	}
}

func TestFieldPrintsSummary(t *testing.T) {
	body := `{"board":"` + testBoardA + `","from":0,"to":1760000000000,"acks":{"count":20,"p50":100,"p95":190,"max":200,"byType":{}},"boardGaps":{"count":1,"longestS":42,"last":[{"at":1760000000000,"s":42}]},"phoneReady":{"count":20,"p50":200,"p95":380,"max":400},"phoneGaps":{"count":0,"p95":0,"max":0},"selftests":[{"at":1760000000000,"ok":false,"failed":["office","media"]}]}`
	server := labServer(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/v1/lab/boards":
			labBoardList(w, testBoardA)
		case "/v1/lab/boards/" + testBoardA + "/field":
			if r.URL.Query().Get("hours") != "48" {
				t.Errorf("hours = %q", r.URL.Query().Get("hours"))
			}
			_, _ = w.Write([]byte(body))
		default:
			http.NotFound(w, r)
		}
	})
	defer server.Close()
	var out bytes.Buffer
	code, err := execute(t.Context(), []string{"field", "--hours", "48"}, &out, testConfig(t, server))
	want := "Onay: 20 adet, p50 100 ms, p95 190 ms, en çok 200 ms\nKopma: 1 kez, en uzun 42 sn\nTelefon hazır: p95 380 ms\nÖz sınama: 1 kez, son: kaldı (office,media)\n" + localTime(time.UnixMilli(1760000000000)).Format("2006-01-02 15:04") + " TRT  42 sn\n"
	if code != 0 || err != nil || out.String() != want {
		t.Fatalf("field output = %q, code=%d err=%v", out.String(), code, err)
	}
	out.Reset()
	code, err = execute(t.Context(), []string{"field", "--hours", "48", "--json"}, &out, testConfig(t, server))
	if code != 0 || err != nil || strings.TrimSpace(out.String()) != body {
		t.Fatalf("field JSON = %q, code=%d err=%v", out.String(), code, err)
	}
}
