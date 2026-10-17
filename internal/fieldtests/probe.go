// Package fieldtests implements read-only, bounded Phase 0 diagnostics.
package fieldtests

import (
	"context"
	"crypto/rand"
	"crypto/sha1" // RFC 6455 handshake only, not a security primitive.
	"crypto/tls"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"time"
)

type Targets struct {
	URLs          []string `json:"urls"`
	Source        string   `json:"source"`
	CandidateOnly bool     `json:"candidateOnly"`
}

type Check struct {
	Name       string  `json:"name"`
	State      string  `json:"state"`
	Code       string  `json:"code"`
	ElapsedMS  float64 `json:"elapsedMs"`
	Detail     string  `json:"detail,omitempty"`
	HTTPStatus int     `json:"httpStatus,omitempty"`
}
type Endpoint struct {
	URL    string  `json:"url"`
	Checks []Check `json:"checks"`
}
type Network struct {
	State     string     `json:"state"`
	Targets   Targets    `json:"targets"`
	Endpoints []Endpoint `json:"endpoints"`
}

func ParseTargets(raw []byte) (Targets, error) {
	var t Targets
	if err := json.Unmarshal(raw, &t); err != nil {
		return t, err
	}
	if len(t.URLs) > 2 {
		return t, errors.New("at most two targets")
	}
	for _, value := range t.URLs {
		u, err := url.Parse(value)
		if err != nil || u.Scheme != "https" || u.User != nil || u.Hostname() == "" || net.ParseIP(u.Hostname()) != nil || u.RawQuery != "" || u.Fragment != "" || (u.Path != "" && u.Path != "/") || u.Port() != "" {
			return t, errors.New("target must be a plain HTTPS hostname")
		}
	}
	return t, nil
}

func row(name, state, code string, start time.Time) Check {
	return Check{Name: name, State: state, Code: code, ElapsedMS: float64(time.Since(start).Microseconds()) / 1000}
}

func MeasureNetwork(ctx context.Context, targets Targets) Network {
	out := Network{State: "blocked", Targets: targets, Endpoints: []Endpoint{}}
	transport := http1Transport(http.DefaultTransport.(*http.Transport))
	defer transport.CloseIdleConnections()
	client := &http.Client{Transport: transport, CheckRedirect: func(_ *http.Request, _ []*http.Request) error { return http.ErrUseLastResponse }}
	for _, address := range targets.URLs {
		u, _ := url.Parse(address)
		endpoint := Endpoint{URL: address, Checks: []Check{}}
		start := time.Now()
		dnsCtx, cancel := context.WithTimeout(ctx, 5*time.Second)
		_, err := net.DefaultResolver.LookupHost(dnsCtx, u.Hostname())
		cancel()
		check := row("dns", "passed", "ok", start)
		if err != nil {
			check.State, check.Code = "failed", "dns_failed"
		}
		endpoint.Checks = append(endpoint.Checks, check)
		start = time.Now()
		dialer := &net.Dialer{Timeout: 5 * time.Second}
		conn, err := dialer.DialContext(ctx, "tcp", net.JoinHostPort(u.Hostname(), "443"))
		check = row("tcp", "passed", "ok", start)
		if err != nil {
			check.State, check.Code = "failed", "tcp_failed"
		}
		endpoint.Checks = append(endpoint.Checks, check)
		if conn != nil {
			start = time.Now()
			tc := tls.Client(conn, &tls.Config{ServerName: u.Hostname(), MinVersion: tls.VersionTLS12})
			tlsCtx, stop := context.WithTimeout(ctx, 5*time.Second)
			err := tc.HandshakeContext(tlsCtx)
			stop()
			check = row("tls", "passed", "ok", start)
			if err != nil {
				check.State, check.Code = "failed", "tls_failed"
			} else {
				chains := tc.ConnectionState().VerifiedChains
				if len(chains) > 0 && len(chains[0]) > 0 {
					check.Detail = chains[0][len(chains[0])-1].Subject.String()
				}
			}
			_ = tc.Close()
			endpoint.Checks = append(endpoint.Checks, check)
		}
		httpChecks := MeasureHTTP(ctx, client, strings.TrimSuffix(address, "/"), []int{10, 25, 55, 90})
		endpoint.Checks = append(endpoint.Checks, httpChecks...)
		health := false
		for _, c := range httpChecks {
			if c.Name == "health" && c.State == "passed" {
				health = true
			}
			if health && c.Name == "hold25" && c.State == "passed" {
				out.State = "passed"
			}
		}
		if health {
			endpoint.Checks = append(endpoint.Checks, measureWebSocket(ctx, client, address))
		}
		out.Endpoints = append(out.Endpoints, endpoint)
	}
	return out
}

func http1Transport(base *http.Transport) *http.Transport {
	transport := base.Clone()
	transport.ForceAttemptHTTP2 = false
	transport.TLSNextProto = map[string]func(string, *tls.Conn) http.RoundTripper{}
	if transport.TLSClientConfig == nil {
		transport.TLSClientConfig = &tls.Config{MinVersion: tls.VersionTLS12}
	} else {
		transport.TLSClientConfig = transport.TLSClientConfig.Clone()
	}
	// Clone may initialize HTTP/2 and leave h2 in ALPN even after TLSNextProto is cleared.
	transport.TLSClientConfig.NextProtos = []string{"http/1.1"}
	return transport
}

// Success requires this product, complete response bodies and elapsed wall time.
func MeasureHTTP(ctx context.Context, client *http.Client, address string, holds []int) []Check {
	start := time.Now()
	body, status, err := get(ctx, client, address+"/healthz", 10*time.Second)
	check := row("health", "failed", "http_failed", start)
	check.HTTPStatus = status
	if err != nil {
		check.Detail = fmt.Sprintf("%T", err)
	}
	if err != nil || status != http.StatusOK {
		return []Check{check}
	}
	var health struct {
		OK      bool   `json:"ok"`
		Product string `json:"product"`
		Service string `json:"service"`
		Time    string `json:"time"`
	}
	if json.Unmarshal(body, &health) != nil || !health.OK {
		check.Code = "invalid_health"
		return []Check{check}
	}
	if health.Product != "tahtapilot" {
		check.Code = "wrong_product"
		check.Detail = safeProduct(health.Product + health.Service)
		return []Check{check}
	}
	check.State, check.Code = "passed", "ok"
	checks := []Check{check}
	if serverTime, err := time.Parse(time.RFC3339Nano, health.Time); err == nil {
		skew := time.Since(serverTime)
		clock := row("clock", "passed", "ok", start)
		clock.Detail = fmt.Sprintf("%d ms", skew.Milliseconds())
		if skew > 180*time.Second || skew < -180*time.Second {
			clock.State, clock.Code = "warning", "clock_skew"
		}
		checks = append(checks, clock)
	}
	for _, seconds := range holds {
		start = time.Now()
		body, status, err = get(ctx, client, fmt.Sprintf("%s/v1/probe/hold?s=%d", address, seconds), time.Duration(seconds+10)*time.Second)
		c := row(fmt.Sprintf("hold%d", seconds), "failed", "http_failed", start)
		c.HTTPStatus = status
		if err != nil {
			c.Detail = fmt.Sprintf("%T", err)
		}
		minimum := float64(seconds*1000 - 100)
		var held struct {
			MS float64 `json:"heldMs"`
		}
		switch {
		case err != nil || status != http.StatusOK:
		case c.ElapsedMS < minimum:
			c.Code = "ended_early"
		case json.Unmarshal(body, &held) != nil || held.MS < minimum:
			c.Code = "invalid_hold"
		default:
			c.State, c.Code = "passed", "ok"
		}
		checks = append(checks, c)
	}
	return checks
}

func get(ctx context.Context, client *http.Client, address string, timeout time.Duration) ([]byte, int, error) {
	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, address, nil)
	if err != nil {
		return nil, 0, err
	}
	res, err := client.Do(req)
	if err != nil {
		return nil, 0, err
	}
	defer res.Body.Close()
	body, err := io.ReadAll(io.LimitReader(res.Body, 16*1024))
	return body, res.StatusCode, err
}

func safeProduct(s string) string {
	if len(s) > 80 {
		s = s[:80]
	}
	return strings.Map(func(r rune) rune {
		if r >= 'a' && r <= 'z' || r >= '0' && r <= '9' || r == '-' || r == '_' {
			return r
		}
		return -1
	}, s)
}

func measureWebSocket(ctx context.Context, client *http.Client, address string) Check {
	start := time.Now()
	c := row("websocket", "warning", "ws_failed", start)
	ctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	keyBytes := make([]byte, 16)
	if _, err := rand.Read(keyBytes); err != nil {
		return c
	}
	key := base64.StdEncoding.EncodeToString(keyBytes)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, strings.TrimSuffix(address, "/")+"/v1/probe/ws", nil)
	if err != nil {
		return c
	}
	req.Header.Set("Connection", "Upgrade")
	req.Header.Set("Upgrade", "websocket")
	req.Header.Set("Sec-WebSocket-Version", "13")
	req.Header.Set("Sec-WebSocket-Key", key)
	res, err := client.Do(req)
	if err != nil {
		return row("websocket", "warning", "ws_failed", start)
	}
	defer res.Body.Close()
	sum := sha1.Sum([]byte(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"))
	if res.StatusCode == 101 && res.Header.Get("Sec-WebSocket-Accept") == base64.StdEncoding.EncodeToString(sum[:]) {
		frame := make([]byte, 4)
		if _, err := io.ReadFull(res.Body, frame); err == nil && string(frame) == "\x81\x02ok" {
			return row("websocket", "passed", "ok", start)
		}
	}
	return row("websocket", "warning", "ws_failed", start)
}
