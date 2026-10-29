package fieldtests

import (
	"context"
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func TestRejectWrongProductAndEarlyHold(t *testing.T) {
	for _, tc := range []struct{ product, want string }{{"other", "wrong_product"}, {"tahtapilot", "ended_early"}} {
		t.Run(tc.product, func(t *testing.T) {
			srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Path == "/healthz" {
					fmt.Fprintf(w, `{"ok":true,"product":%q}`, tc.product)
					return
				}
				fmt.Fprint(w, `{"ok":true}`)
			}))
			defer srv.Close()
			rows := MeasureHTTP(context.Background(), srv.Client(), srv.URL, []int{1})
			if rows[len(rows)-1].Code != tc.want {
				t.Fatalf("got %+v, want %s", rows, tc.want)
			}
		})
	}
}

func TestHoldConsumesBodyAndMeasuresElapsedTime(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/healthz" {
			fmt.Fprint(w, `{"ok":true,"product":"tahtapilot"}`)
			return
		}
		w.WriteHeader(http.StatusOK)
		w.(http.Flusher).Flush()
		time.Sleep(time.Second)
		fmt.Fprint(w, `{"heldMs":1000}`)
	}))
	defer srv.Close()
	rows := MeasureHTTP(context.Background(), srv.Client(), srv.URL, []int{1})
	if rows[1].State != "passed" || rows[1].ElapsedMS < 900 {
		t.Fatalf("early success: %+v", rows)
	}
}

func TestTargetValidation(t *testing.T) {
	for _, raw := range []string{`{"urls":["http://example.org"]}`, `{"urls":["https://u:p@example.org"]}`, `{"urls":["https://example.org/?key=secret"]}`, `{"urls":["https://127.0.0.1"]}`} {
		if _, err := ParseTargets([]byte(raw)); err == nil {
			t.Fatalf("accepted invalid target: %s", raw)
		}
	}
	if _, err := ParseTargets([]byte(`{"urls":["https://tahta.taylansoylu.tech"],"source":"Talvora"}`)); err != nil {
		t.Fatal(err)
	}
}

func TestHealthFailureRecordsResponseSource(t *testing.T) {
	for _, tc := range []struct {
		name, source, colo string
		headers            map[string]string
		body               string
	}{
		{"intermediary", "intermediary", "", map[string]string{"Server": "FortiGate", "Content-Type": "text/html"}, `<html><head><TITLE> Erişim
 Engellendi 10.20.30.40 </TITLE></head></html>`},
		{"cloudflare", "cloudflare", "IST", map[string]string{"Server": "cloudflare", "CF-RAY": "a50969f95a0b3d66-IST"}, `error code: 1033`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				for k, v := range tc.headers {
					w.Header().Set(k, v)
				}
				w.WriteHeader(http.StatusServiceUnavailable)
				fmt.Fprint(w, tc.body)
			}))
			defer srv.Close()
			rows := MeasureHTTP(context.Background(), srv.Client(), srv.URL, []int{1})
			if len(rows) != 1 || rows[0].HTTPStatus != 503 || rows[0].Response == nil {
				t.Fatalf("missing response diagnostics: %+v", rows)
			}
			got := rows[0].Response
			if got.Source != tc.source || got.CFColo != tc.colo {
				t.Fatalf("got %+v", got)
			}
			raw, _ := json.Marshal(rows)
			if strings.Contains(string(raw), "10.20.30.40") {
				t.Fatalf("IP address leaked into report: %s", raw)
			}
			if tc.name == "intermediary" && (got.Server != "FortiGate" || got.Title != "Erişim Engellendi [ip]") {
				t.Fatalf("got %+v", got)
			}
		})
	}
}

func TestCompareTraceKeepsColoButNeverClientIP(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Server", "cloudflare")
		fmt.Fprint(w, "fl=1\nh=x\nip=88.77.66.55\nts=1\ncolo=IST\nhttp=http/1.1\nloc=TR\n")
	}))
	defer srv.Close()
	check := measureCompareHTTP(context.Background(), srv.Client(), srv.URL+"/cdn-cgi/trace")
	if check.State != "passed" || check.Response == nil || check.Response.CFColo != "IST" || check.Response.Source != "cloudflare" {
		t.Fatalf("got %+v", check)
	}
	raw, _ := json.Marshal(check)
	if strings.Contains(string(raw), "88.77.66.55") {
		t.Fatalf("client IP leaked: %s", raw)
	}
}

func TestCompareTargetValidation(t *testing.T) {
	ok := `{"urls":["https://a.example.org"],"compare":["https://a.example.org/cdn-cgi/trace","https://b.example.org/healthz"]}`
	if _, err := ParseTargets([]byte(ok)); err != nil {
		t.Fatal(err)
	}
	for _, raw := range []string{
		`{"urls":[],"compare":["https://a.example.org/other"]}`,
		`{"urls":[],"compare":["http://a.example.org/healthz"]}`,
		`{"urls":[],"compare":["https://127.0.0.1/healthz"]}`,
		`{"urls":[],"compare":["https://a.example.org/healthz?x=1"]}`,
		`{"urls":[],"compare":["https://a.org/healthz","https://b.org/healthz","https://c.org/healthz","https://d.org/healthz","https://e.org/healthz"]}`,
	} {
		if _, err := ParseTargets([]byte(raw)); err == nil {
			t.Fatalf("accepted invalid compare target: %s", raw)
		}
	}
}

func TestProductFallsBackToBrowserUserAgentAndRunsHolds(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.Contains(r.UserAgent(), "AppleWebKit") {
			w.Header().Set("Server", "FortiGate")
			w.WriteHeader(http.StatusServiceUnavailable)
			return
		}
		if r.URL.Path == "/healthz" {
			fmt.Fprint(w, `{"ok":true,"product":"tahtapilot"}`)
			return
		}
		time.Sleep(time.Second)
		fmt.Fprint(w, `{"heldMs":1000}`)
	}))
	defer srv.Close()
	variants := []variant{
		{name: "go_http1", client: srv.Client()},
		{name: "browser_http1", client: withUserAgent(srv.Client(), browserUA)},
	}
	checks, chosen := measureProduct(context.Background(), variants, srv.URL, []int{1}, 0)
	if chosen == nil || chosen.name != "browser_http1" {
		t.Fatalf("chosen %+v, checks %+v", chosen, checks)
	}
	if checks[0].Variant != "go_http1" || checks[0].Response == nil || checks[0].Response.Server != "FortiGate" {
		t.Fatalf("first attempt not recorded: %+v", checks[0])
	}
	last := checks[len(checks)-1]
	if last.Name != "hold1" || last.State != "passed" || last.Variant != "browser_http1" {
		t.Fatalf("holds not measured with chosen variant: %+v", checks)
	}
}

func TestProductRetriesOnceThenGivesUp(t *testing.T) {
	calls := 0
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls++
		w.WriteHeader(http.StatusServiceUnavailable)
	}))
	defer srv.Close()
	checks, chosen := measureProduct(context.Background(), []variant{{name: "go_http1", client: srv.Client()}}, srv.URL, []int{1}, time.Millisecond)
	if chosen != nil || calls != 2 || len(checks) != 2 || checks[1].Attempt != 2 {
		t.Fatalf("chosen=%v calls=%d checks=%+v", chosen, calls, checks)
	}
}

func TestCloudflareRange(t *testing.T) {
	for ip, want := range map[string]bool{"104.21.28.24": true, "172.67.170.49": true, "2606:4700::1": true, "10.0.0.1": false, "195.175.39.39": false} {
		if got := cloudflareIP(net.ParseIP(ip)); got != want {
			t.Fatalf("%s: got %v", ip, got)
		}
	}
}

func TestDiagnose(t *testing.T) {
	health := func(state string, status int, source string) Check {
		c := Check{Name: "health", State: state, HTTPStatus: status, Variant: "go_http1"}
		if source != "" {
			c.Response = &ResponseInfo{Source: source}
		}
		return c
	}
	cmp := func(url, state, source string) Endpoint {
		c := Check{Name: "http", State: state}
		if source != "" {
			c.Response = &ResponseInfo{Source: source}
		}
		return Endpoint{URL: url, Checks: []Check{c}}
	}
	product := "https://tp.example.org"
	self := cmp(product+"/cdn-cgi/trace", "passed", "cloudflare")
	selfBlocked := cmp(product+"/cdn-cgi/trace", "failed", "intermediary")
	ref := cmp("https://old.example.org/healthz", "passed", "cloudflare")
	refBlocked := cmp("https://old.example.org/healthz", "failed", "intermediary")
	cf := cmp("https://www.cloudflare.com/cdn-cgi/trace", "passed", "cloudflare")
	cfBlocked := cmp("https://www.cloudflare.com/cdn-cgi/trace", "failed", "")
	browserOK := health("passed", 200, "")
	browserOK.Variant = "browser_http1"
	for _, tc := range []struct {
		name string
		n    Network
		want string
	}{
		{"ok", Network{State: "passed", Endpoints: []Endpoint{{URL: product, Checks: []Check{health("passed", 200, "")}}}}, "ok"},
		{"ua", Network{State: "passed", Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 503, "intermediary"), browserOK}}}}, "ok_browser_ua_only"},
		{"dns", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{{Name: "dns", State: "passed", Detail: "not_cloudflare"}, health("failed", 503, "intermediary")}}}}, "dns_not_cloudflare"},
		{"cloudflare", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 0, "")}}}, Compare: []Endpoint{selfBlocked, refBlocked, cfBlocked}}, "cloudflare_blocked"},
		{"hostname", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 503, "intermediary")}}}, Compare: []Endpoint{selfBlocked, ref, cf}}, "hostname_blocked"},
		{"zone", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 503, "intermediary")}}}, Compare: []Endpoint{selfBlocked, refBlocked, cf}}, "domain_blocked"},
		{"path", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 503, "intermediary")}}}, Compare: []Endpoint{self, ref, cf}}, "path_or_client_blocked"},
		{"origin", Network{Endpoints: []Endpoint{{URL: product, Checks: []Check{health("failed", 502, "cloudflare")}}}, Compare: []Endpoint{self, ref, cf}}, "origin_unreachable"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if got := diagnose(tc.n).Code; got != tc.want {
				t.Fatalf("got %s want %s", got, tc.want)
			}
		})
	}
}

func TestDiagnoseFallbackEndpoint(t *testing.T) {
	blocked := Endpoint{URL: "https://tp.example.org", Checks: []Check{{Name: "health", State: "failed", HTTPStatus: 503, Variant: "go_http1", Response: &ResponseInfo{Source: "intermediary"}}}}
	fallbackOK := Endpoint{URL: "https://tp-edge.example.workers.dev", Checks: []Check{{Name: "health", State: "passed", Variant: "browser_http1"}}}
	fallbackBad := Endpoint{URL: "https://tp-edge.example.workers.dev", Checks: []Check{{Name: "health", State: "failed", HTTPStatus: 503, Response: &ResponseInfo{Source: "intermediary"}}}}
	ref := Endpoint{URL: "https://old.example.org/healthz", Checks: []Check{{Name: "http", State: "passed"}}}
	selfBlocked := Endpoint{URL: "https://tp.example.org/cdn-cgi/trace", Checks: []Check{{Name: "http", State: "failed"}}}

	got := diagnose(Network{State: "passed", Endpoints: []Endpoint{blocked, fallbackOK}, Compare: []Endpoint{selfBlocked, ref}})
	if got.Code != "ok_via_fallback" || got.Primary != "hostname_blocked" || got.Variant != "browser_http1" {
		t.Fatalf("got %+v", got)
	}
	got = diagnose(Network{Endpoints: []Endpoint{blocked, fallbackBad}, Compare: []Endpoint{selfBlocked, ref}})
	if got.Code != "hostname_blocked" || got.Fallback != "failed" {
		t.Fatalf("got %+v", got)
	}
}

func TestHTTP1TransportDoesNotAdvertiseHTTP2ALPN(t *testing.T) {
	srv := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.ProtoMajor != 1 {
			t.Errorf("negotiated %s", r.Proto)
		}
		fmt.Fprint(w, `{"ok":true,"product":"tahtapilot"}`)
	}))
	srv.EnableHTTP2 = true
	srv.StartTLS()
	defer srv.Close()
	base := srv.Client().Transport.(*http.Transport)
	transport := http1Transport(base)
	defer transport.CloseIdleConnections()
	rows := MeasureHTTP(context.Background(), &http.Client{Transport: transport}, srv.URL, nil)
	if len(rows) != 1 || rows[0].State != "passed" {
		t.Fatalf("HTTP/1 probe failed: %+v", rows)
	}
}

// The field package embeds this file; a target the validator rejects makes the
// whole network test fail on the board (audit 2026-10-29-09, P-7).
func TestShippedTargetsParse(t *testing.T) {
	raw, err := os.ReadFile(filepath.Join("..", "..", "tools", "etap-spike", "saha", "targets.json"))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := ParseTargets(raw); err != nil {
		t.Fatalf("shipped targets.json rejected: %v", err)
	}
}
