package fieldtests

import (
	"context"
	"fmt"
	"net/http"
	"net/http/httptest"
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
