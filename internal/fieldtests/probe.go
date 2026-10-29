// Package fieldtests implements read-only, bounded Phase 0 diagnostics.
package fieldtests

import (
	"context"
	"crypto/rand"
	"crypto/sha1" // RFC 6455 handshake only, not a security primitive.
	"crypto/sha256"
	"crypto/tls"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"regexp"
	"runtime"
	"strings"
	"time"
	"unicode"
)

type Targets struct {
	URLs          []string `json:"urls"`
	Source        string   `json:"source"`
	CandidateOnly bool     `json:"candidateOnly"`
	// Compare lists read-only Cloudflare URLs fetched once to locate where a
	// failure happens (MEB filter vs Cloudflare edge vs origin).
	Compare []string `json:"compare,omitempty"`
}

type Check struct {
	Name       string        `json:"name"`
	State      string        `json:"state"`
	Code       string        `json:"code"`
	ElapsedMS  float64       `json:"elapsedMs"`
	Detail     string        `json:"detail,omitempty"`
	HTTPStatus int           `json:"httpStatus,omitempty"`
	Response   *ResponseInfo `json:"response,omitempty"`
	Variant    string        `json:"variant,omitempty"`
	Attempt    int           `json:"attempt,omitempty"`
}

// ResponseInfo identifies who produced an HTTP response. It holds only an
// allowlist of sanitized headers; IP addresses never reach the report.
type ResponseInfo struct {
	Source      string `json:"source"`
	Server      string `json:"server,omitempty"`
	CFRay       bool   `json:"cfRay"`
	CFColo      string `json:"cfColo,omitempty"`
	Via         string `json:"via,omitempty"`
	ContentType string `json:"contentType,omitempty"`
	Title       string `json:"title,omitempty"`
}

type Endpoint struct {
	URL    string  `json:"url"`
	Checks []Check `json:"checks"`
}
type Network struct {
	State     string     `json:"state"`
	Targets   Targets    `json:"targets"`
	Proxy     Proxy      `json:"proxy"`
	Endpoints []Endpoint `json:"endpoints"`
	Compare   []Endpoint `json:"compare,omitempty"`
	Diagnosis Diagnosis  `json:"diagnosis"`
}

// Proxy records whether the session routes HTTPS through a configured proxy.
// Only presence and the desktop mode are kept, never addresses or credentials.
type Proxy struct {
	Env     bool   `json:"env"`
	Desktop string `json:"desktop,omitempty"`
}

// Diagnosis is the automatic reading of one run, so a single field session
// tells where traffic stops without a second visit.
type Diagnosis struct {
	Code    string `json:"code"`
	Variant string `json:"variant,omitempty"`
	// Primary is the first target's own verdict when the code describes a fallback.
	Primary string `json:"primary,omitempty"`
	// Fallback is "passed" or "failed" when a second target was measured.
	Fallback string `json:"fallback,omitempty"`
}

type variant struct {
	name   string
	client *http.Client
}

// browserUA matches the WebKitGTK shell on the board; some school filters only
// pass traffic that looks like a browser.
const browserUA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"

type uaTransport struct {
	base http.RoundTripper
	ua   string
}

func (t uaTransport) RoundTrip(r *http.Request) (*http.Response, error) {
	r = r.Clone(r.Context())
	r.Header.Set("User-Agent", t.ua)
	return t.base.RoundTrip(r)
}

func withUserAgent(c *http.Client, ua string) *http.Client {
	out := *c
	base := c.Transport
	if base == nil {
		base = http.DefaultTransport
	}
	out.Transport = uaTransport{base: base, ua: ua}
	return &out
}

var comparePaths = map[string]bool{"/healthz": true, "/cdn-cgi/trace": true}

func ParseTargets(raw []byte) (Targets, error) {
	var t Targets
	if err := json.Unmarshal(raw, &t); err != nil {
		return t, err
	}
	if len(t.URLs) > 2 {
		return t, errors.New("at most two targets")
	}
	if len(t.Compare) > 4 {
		return t, errors.New("at most four compare targets")
	}
	for _, value := range t.URLs {
		u, err := url.Parse(value)
		if err != nil || !plainHTTPSHost(u) || (u.Path != "" && u.Path != "/") {
			return t, errors.New("target must be a plain HTTPS hostname")
		}
	}
	for _, value := range t.Compare {
		u, err := url.Parse(value)
		if err != nil || !plainHTTPSHost(u) || !comparePaths[u.Path] {
			return t, errors.New("compare target must be HTTPS /healthz or /cdn-cgi/trace")
		}
	}
	return t, nil
}

func plainHTTPSHost(u *url.URL) bool {
	return u.Scheme == "https" && u.User == nil && u.Hostname() != "" && net.ParseIP(u.Hostname()) == nil && u.RawQuery == "" && u.Fragment == "" && u.Port() == ""
}

func row(name, state, code string, start time.Time) Check {
	return Check{Name: name, State: state, Code: code, ElapsedMS: float64(time.Since(start).Microseconds()) / 1000}
}

func MeasureNetwork(ctx context.Context, targets Targets) Network {
	out := Network{State: "blocked", Targets: targets, Proxy: detectProxy(ctx), Endpoints: []Endpoint{}}
	transport := http1Transport(http.DefaultTransport.(*http.Transport))
	defer transport.CloseIdleConnections()
	h2 := http.DefaultTransport.(*http.Transport).Clone()
	defer h2.CloseIdleConnections()
	noRedirect := func(_ *http.Request, _ []*http.Request) error { return http.ErrUseLastResponse }
	client := &http.Client{Transport: transport, CheckRedirect: noRedirect}
	variants := []variant{
		{name: "go_http1", client: client},
		{name: "browser_http1", client: withUserAgent(client, browserUA)},
		{name: "browser_h2", client: withUserAgent(&http.Client{Transport: h2, CheckRedirect: noRedirect}, browserUA)},
	}
	for _, address := range targets.URLs {
		u, _ := url.Parse(address)
		endpoint := Endpoint{URL: address, Checks: measureTransport(ctx, u.Hostname())}
		httpChecks, chosen := measureProduct(ctx, variants, strings.TrimSuffix(address, "/"), []int{10, 25, 55, 90}, 20*time.Second)
		endpoint.Checks = append(endpoint.Checks, httpChecks...)
		for _, c := range httpChecks {
			if chosen != nil && c.Name == "hold25" && c.State == "passed" {
				out.State = "passed"
			}
		}
		if chosen != nil {
			// WebSocket upgrade needs HTTP/1.1; keep the user agent that passed.
			ws := variants[1]
			if chosen.name == "go_http1" {
				ws = variants[0]
			}
			c := measureWebSocket(ctx, ws.client, address)
			c.Variant = ws.name
			endpoint.Checks = append(endpoint.Checks, c)
		}
		contentTransport := http1Transport(http.DefaultTransport.(*http.Transport))
		contentClient := &http.Client{Transport: contentTransport, CheckRedirect: noRedirect}
		endpoint.Checks = append(endpoint.Checks, MeasureContentChecks(ctx, contentClient, address)...)
		contentTransport.CloseIdleConnections()
		out.Endpoints = append(out.Endpoints, endpoint)
	}
	// Comparison runs even when the product target fails: that is when it matters.
	for _, address := range targets.Compare {
		u, _ := url.Parse(address)
		endpoint := Endpoint{URL: address, Checks: measureTransport(ctx, u.Hostname())}
		endpoint.Checks = append(endpoint.Checks, measureCompareHTTP(ctx, client, address))
		out.Compare = append(out.Compare, endpoint)
	}
	out.Diagnosis = diagnose(out)
	return out
}

// measureProduct tries each client variant for /healthz, retries the whole set
// once after retryAfter, and runs the long-poll ladder with the first variant
// that reaches this product.
func measureProduct(ctx context.Context, variants []variant, address string, holds []int, retryAfter time.Duration) ([]Check, *variant) {
	checks := []Check{}
	for attempt := 1; attempt <= 2; attempt++ {
		if attempt == 2 {
			select {
			case <-ctx.Done():
				return checks, nil
			case <-time.After(retryAfter):
			}
		}
		for i := range variants {
			v := &variants[i]
			rows := measureHealth(ctx, v.client, address)
			for j := range rows {
				rows[j].Variant, rows[j].Attempt = v.name, attempt
			}
			checks = append(checks, rows...)
			switch rows[0].Code {
			case "ok":
				for _, c := range measureHolds(ctx, v.client, address, holds) {
					c.Variant = v.name
					checks = append(checks, c)
				}
				return checks, v
			case "wrong_product", "invalid_health":
				// Reached a different service: other variants cannot help.
				return checks, nil
			}
		}
	}
	return checks, nil
}

var cloudflareNets = func() []*net.IPNet {
	var out []*net.IPNet
	for _, cidr := range []string{
		"173.245.48.0/20", "103.21.244.0/22", "103.22.200.0/22", "103.31.4.0/22", "141.101.64.0/18",
		"108.162.192.0/18", "190.93.240.0/20", "188.114.96.0/20", "197.234.240.0/22", "198.41.128.0/17",
		"162.158.0.0/15", "104.16.0.0/13", "104.24.0.0/14", "172.64.0.0/13", "131.0.72.0/22",
		"2400:cb00::/32", "2606:4700::/32", "2803:f800::/32", "2405:b500::/32", "2405:8100::/32",
		"2a06:98c0::/29", "2c0f:f248::/32",
	} {
		_, n, _ := net.ParseCIDR(cidr)
		out = append(out, n)
	}
	return out
}()

func cloudflareIP(ip net.IP) bool {
	for _, n := range cloudflareNets {
		if n.Contains(ip) {
			return true
		}
	}
	return false
}

func detectProxy(ctx context.Context) Proxy {
	p := Proxy{}
	for _, key := range []string{"HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"} {
		if os.Getenv(key) != "" {
			p.Env = true
		}
	}
	if runtime.GOOS == "linux" {
		ctx, stop := context.WithTimeout(ctx, 3*time.Second)
		defer stop()
		if raw, err := exec.CommandContext(ctx, "gsettings", "get", "org.gnome.system.proxy", "mode").Output(); err == nil {
			p.Desktop = safeProduct(strings.Trim(strings.TrimSpace(string(raw)), "'"))
		}
	}
	return p
}

// diagnose turns one run into a single verdict code; the report renders it in Turkish.
func diagnose(n Network) Diagnosis {
	if len(n.Endpoints) == 0 {
		return Diagnosis{Code: "no_target"}
	}
	primary := diagnoseEndpoint(n, n.Endpoints[0])
	if len(n.Endpoints) < 2 {
		return primary
	}
	fallback := diagnoseEndpoint(n, n.Endpoints[1])
	fallbackOK := fallback.Code == "ok" || fallback.Code == "ok_browser_ua_only"
	primaryOK := primary.Code == "ok" || primary.Code == "ok_browser_ua_only"
	switch {
	case !primaryOK && fallbackOK:
		return Diagnosis{Code: "ok_via_fallback", Variant: fallback.Variant, Primary: primary.Code, Fallback: "passed"}
	case fallbackOK:
		primary.Fallback = "passed"
	default:
		primary.Fallback = "failed"
	}
	return primary
}

func diagnoseEndpoint(n Network, product Endpoint) Diagnosis {
	var health *Check
	dnsRewritten := false
	for i := range product.Checks {
		c := &product.Checks[i]
		if c.Name == "dns" && c.Detail == "not_cloudflare" {
			dnsRewritten = true
		}
		if c.Name == "health" && (health == nil || health.State != "passed") {
			health = c
		}
	}
	if dnsRewritten && (health == nil || health.State != "passed") {
		return Diagnosis{Code: "dns_not_cloudflare"}
	}
	if health != nil && health.State == "passed" {
		code := "ok"
		if health.Variant != "go_http1" {
			code = "ok_browser_ua_only"
		}
		if n.State != "passed" {
			code = "long_poll_cut"
		}
		return Diagnosis{Code: code, Variant: health.Variant}
	}
	if health != nil && health.Code == "wrong_product" {
		return Diagnosis{Code: "wrong_product"}
	}
	u, _ := url.Parse(product.URL)
	self, ref, cf := "", "", ""
	for _, e := range n.Compare {
		cu, _ := url.Parse(e.URL)
		state := "failed"
		if last := e.Checks[len(e.Checks)-1]; last.Name == "http" && last.State == "passed" {
			state = "passed"
		}
		switch {
		case cu.Hostname() == u.Hostname():
			self = state
		case strings.HasSuffix(cu.Hostname(), "cloudflare.com"):
			cf = state
		default:
			ref = state
		}
	}
	switch {
	case cf == "failed":
		return Diagnosis{Code: "cloudflare_blocked"}
	case self == "failed" && ref == "passed":
		return Diagnosis{Code: "hostname_blocked"}
	case self == "failed" && ref == "failed":
		return Diagnosis{Code: "domain_blocked"}
	case health != nil && health.Response != nil && health.Response.Source == "cloudflare":
		return Diagnosis{Code: "origin_unreachable"}
	case self == "passed" && health != nil && health.Response != nil && health.Response.Source == "intermediary":
		return Diagnosis{Code: "path_or_client_blocked"}
	}
	return Diagnosis{Code: "unknown"}
}

func measureTransport(ctx context.Context, host string) []Check {
	checks := []Check{}
	start := time.Now()
	dnsCtx, cancel := context.WithTimeout(ctx, 5*time.Second)
	addrs, err := net.DefaultResolver.LookupIPAddr(dnsCtx, host)
	cancel()
	check := row("dns", "passed", "ok", start)
	if err != nil {
		check.State, check.Code = "failed", "dns_failed"
	} else {
		// Only the classification is kept: a filter that rewrites DNS shows up here.
		check.Detail = "cloudflare"
		for _, a := range addrs {
			if !cloudflareIP(a.IP) {
				check.Detail = "not_cloudflare"
			}
		}
	}
	checks = append(checks, check)
	start = time.Now()
	dialer := &net.Dialer{Timeout: 5 * time.Second}
	conn, err := dialer.DialContext(ctx, "tcp", net.JoinHostPort(host, "443"))
	check = row("tcp", "passed", "ok", start)
	if err != nil {
		check.State, check.Code = "failed", "tcp_failed"
	}
	checks = append(checks, check)
	if conn != nil {
		start = time.Now()
		tc := tls.Client(conn, &tls.Config{ServerName: host, MinVersion: tls.VersionTLS12})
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
		checks = append(checks, check)
	}
	return checks
}

// measureCompareHTTP fetches one comparison URL and records only who answered.
func measureCompareHTTP(ctx context.Context, client *http.Client, address string) Check {
	start := time.Now()
	body, status, header, err := get(ctx, client, address, 10*time.Second)
	check := row("http", "failed", "http_failed", start)
	check.HTTPStatus = status
	if err != nil {
		check.Detail = fmt.Sprintf("%T", err)
		return check
	}
	check.Response = describeResponse(header, body)
	if status == http.StatusOK {
		check.State, check.Code = "passed", "ok"
	}
	return check
}

var (
	titlePattern = regexp.MustCompile(`(?is)<title[^>]*>(.*?)</title>`)
	coloPattern  = regexp.MustCompile(`(?m)^colo=([A-Z]{3})\s*$`)
	ipPattern    = regexp.MustCompile(`\b(?:\d{1,3}\.){3}\d{1,3}\b|\b[0-9A-Fa-f]{0,4}(?::[0-9A-Fa-f]{0,4}){2,7}\b`)
)

func describeResponse(header http.Header, body []byte) *ResponseInfo {
	info := &ResponseInfo{
		Server:      sanitize(header.Get("Server")),
		Via:         sanitize(header.Get("Via")),
		ContentType: sanitize(header.Get("Content-Type")),
	}
	if ray := header.Get("CF-RAY"); ray != "" {
		info.CFRay = true
		if i := strings.LastIndexByte(ray, '-'); i >= 0 {
			info.CFColo = safeColo(ray[i+1:])
		}
	}
	if m := coloPattern.FindSubmatch(body); m != nil && info.CFColo == "" {
		info.CFColo = string(m[1])
	}
	if m := titlePattern.FindSubmatch(body); m != nil {
		info.Title = sanitize(string(m[1]))
	}
	switch {
	case info.CFRay || strings.EqualFold(info.Server, "cloudflare"):
		info.Source = "cloudflare"
	default:
		info.Source = "intermediary"
	}
	return info
}

func safeColo(s string) string {
	if len(s) != 3 || strings.ToUpper(s) != s {
		return ""
	}
	return s
}

// sanitize keeps report text short, single-line and free of IP addresses.
func sanitize(s string) string {
	s = ipPattern.ReplaceAllString(s, "[ip]")
	s = strings.Join(strings.FieldsFunc(s, func(r rune) bool { return unicode.IsSpace(r) || unicode.IsControl(r) }), " ")
	if r := []rune(s); len(r) > 80 {
		s = string(r[:80])
	}
	return s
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
	checks := measureHealth(ctx, client, address)
	if checks[0].State != "passed" {
		return checks
	}
	return append(checks, measureHolds(ctx, client, address, holds)...)
}

func measureHealth(ctx context.Context, client *http.Client, address string) []Check {
	start := time.Now()
	body, status, header, err := get(ctx, client, address+"/healthz", 10*time.Second)
	check := row("health", "failed", "http_failed", start)
	check.HTTPStatus = status
	if err != nil {
		check.Detail = fmt.Sprintf("%T", err)
	}
	if err == nil && status != http.StatusOK {
		check.Response = describeResponse(header, body)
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
	return checks
}

func measureHolds(ctx context.Context, client *http.Client, address string, holds []int) []Check {
	checks := []Check{}
	for _, seconds := range holds {
		start := time.Now()
		body, status, _, err := get(ctx, client, fmt.Sprintf("%s/v1/probe/hold?s=%d", address, seconds), time.Duration(seconds+10)*time.Second)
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

func get(ctx context.Context, client *http.Client, address string, timeout time.Duration) ([]byte, int, http.Header, error) {
	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, address, nil)
	if err != nil {
		return nil, 0, nil, err
	}
	res, err := client.Do(req)
	if err != nil {
		return nil, 0, nil, err
	}
	defer res.Body.Close()
	body, err := io.ReadAll(io.LimitReader(res.Body, 16*1024))
	return body, res.StatusCode, res.Header, err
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

type contentTransfer struct {
	name       string
	file       string
	size       int64
	rangeStart int64
}

var contentTransfers = []contentTransfer{
	{name: "blob1m", file: "1m.pdf", size: 1 << 20},
	{name: "jpg3m", file: "3m.jpg", size: 3 << 20},
	{name: "blob10m", file: "10m.pdf", size: 10 << 20},
	{name: "blob50m", file: "50m.pdf", size: 50 << 20},
	{name: "range", file: "10m.pdf", size: 5 << 20, rangeStart: 5 << 20},
}

// MeasureContentChecks shares a keep-alive client for this endpoint's files.
func MeasureContentChecks(ctx context.Context, client *http.Client, address string) []Check {
	checks := make([]Check, 0, len(contentTransfers))
	var full10Digest string
	for _, transfer := range contentTransfers {
		check, digest := measureContentTransfer(ctx, client, strings.TrimSuffix(address, "/"), transfer, full10Digest)
		checks = append(checks, check)
		if transfer.name == "blob10m" && check.State == "passed" {
			full10Digest = digest
		}
	}
	return checks
}

func measureContentTransfer(ctx context.Context, client *http.Client, address string, transfer contentTransfer, fullDigest string) (Check, string) {
	started := time.Now()
	check := row(transfer.name, "failed", "http_failed", started)
	for attempt := 1; attempt <= 3; attempt++ {
		check.Attempt = attempt
		if attempt > 1 {
			select {
			case <-ctx.Done():
				check.Code = "timeout"
				check.ElapsedMS = float64(time.Since(started).Microseconds()) / 1000
				return check, ""
			case <-time.After(2 * time.Second):
			}
		}
		transferStart := time.Now()
		requestCtx, cancel := context.WithTimeout(ctx, 180*time.Second)
		req, err := http.NewRequestWithContext(requestCtx, http.MethodGet, address+"/v1/probe/blob/"+transfer.file, nil)
		if err == nil && transfer.rangeStart > 0 {
			req.Header.Set("Range", fmt.Sprintf("bytes=%d-", transfer.rangeStart))
		}
		var res *http.Response
		if err == nil {
			res, err = client.Do(req)
		}
		check.ElapsedMS = float64(time.Since(started).Microseconds()) / 1000
		if err != nil {
			check.Code = "http_failed"
			var netErr net.Error
			if errors.Is(err, context.DeadlineExceeded) || errors.As(err, &netErr) && netErr.Timeout() {
				check.Code = "timeout"
			}
			cancel()
			return check, ""
		}
		check.HTTPStatus = res.StatusCode
		wantStatus := http.StatusOK
		if transfer.rangeStart != 0 {
			wantStatus = http.StatusPartialContent
		}
		if res.StatusCode != wantStatus {
			body, _ := io.ReadAll(io.LimitReader(res.Body, 16*1024))
			if res.StatusCode == http.StatusServiceUnavailable {
				check.Response = describeResponse(res.Header, body)
			}
			res.Body.Close()
			cancel()
			if res.StatusCode == http.StatusServiceUnavailable && attempt < 3 {
				continue
			}
			return check, ""
		}
		hash := sha256.New()
		bytesRead, readErr := io.Copy(hash, io.LimitReader(res.Body, transfer.size+1))
		res.Body.Close()
		cancel()
		check.ElapsedMS = float64(time.Since(started).Microseconds()) / 1000
		if readErr != nil {
			check.Code = "http_failed"
			if errors.Is(readErr, context.DeadlineExceeded) || ctx.Err() != nil {
				check.Code = "timeout"
			}
			return check, ""
		}
		if bytesRead != transfer.size {
			return check, ""
		}
		responseDigest := res.Header.Get("X-TP-SHA256")
		if transfer.rangeStart == 0 && responseDigest != hex.EncodeToString(hash.Sum(nil)) {
			check.Code = "sha_mismatch"
			return check, ""
		}
		if transfer.rangeStart > 0 {
			wantRange := fmt.Sprintf("bytes %d-%d/%d", transfer.rangeStart, (10<<20)-1, 10<<20)
			if res.Header.Get("Content-Range") != wantRange || fullDigest == "" || responseDigest != fullDigest {
				return check, ""
			}
		}
		seconds := time.Since(transferStart).Seconds()
		if seconds <= 0 {
			seconds = 0.000001
		}
		check.State, check.Code = "passed", "ok"
		check.Detail = fmt.Sprintf("%.2f MB/s", float64(bytesRead)/1_000_000/seconds)
		return check, responseDigest
	}
	return check, ""
}
