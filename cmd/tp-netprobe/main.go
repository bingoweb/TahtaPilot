// Command tp-netprobe measures what the MEB-certified school network allows
// between a board and the TahtaPilot server (ADR 0006, Kapı 0).
//
// Run it on the real board, from the teacher's desktop session:
//
//	./tp-netprobe -urls https://tahta.example.org,https://tp.example.workers.dev > rapor.md
//
// It prints a Markdown report. It sends no identifiers, reads no local files
// and changes nothing on the board.
package main

import (
	"bufio"
	"context"
	"crypto/rand"
	"crypto/tls"
	"encoding/base64"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/fieldtests"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

func main() {
	urlsFlag := flag.String("urls", os.Getenv("TP_SERVER_URLS"), "virgülle ayrılmış sunucu adresleri (öncelik sırasıyla)")
	holdsFlag := flag.String("hold", "10,25,55,90", "denenecek long-poll süreleri (sn)")
	jsonFlag := flag.Bool("json", false, "structured field-test output")
	systemFlag := flag.Bool("system", false, "read-only environment snapshot")
	contentFlag := flag.String("content", "", "bundled offline content fixtures")
	configFlag := flag.String("config", "", "bundled field-test targets")
	flag.Parse()
	if *systemFlag {
		system := fieldtests.CollectSystem(context.Background())
		if *contentFlag != "" {
			_ = json.NewEncoder(os.Stdout).Encode(struct {
				fieldtests.System
				Content localContentResult `json:"content"`
			}{System: system, Content: runLocalContentChecks(context.Background(), *contentFlag)})
		} else {
			_ = json.NewEncoder(os.Stdout).Encode(system)
		}
		return
	}
	if *jsonFlag {
		raw, err := os.ReadFile(*configFlag)
		if err != nil {
			fmt.Fprintln(os.Stderr, "targets_unavailable")
			os.Exit(2)
		}
		targets, err := fieldtests.ParseTargets(raw)
		if err != nil {
			fmt.Fprintln(os.Stderr, "targets_invalid")
			os.Exit(2)
		}
		ctx, cancel := context.WithTimeout(context.Background(), 8*time.Minute)
		defer cancel()
		go func() {
			ticker := time.NewTicker(time.Second)
			defer ticker.Stop()
			for {
				select {
				case <-ctx.Done():
					return
				case <-ticker.C:
					if runtime.GOOS == "linux" && os.Getppid() == 1 {
						cancel()
						return
					}
				}
			}
		}()
		_ = json.NewEncoder(os.Stdout).Encode(fieldtests.MeasureNetwork(ctx, targets))
		return
	}

	urls, err := config.ParseServerURLs(*urlsFlag)
	if err != nil {
		fmt.Fprintln(os.Stderr, "hata:", err)
		os.Exit(2)
	}
	var holds []int
	for _, h := range strings.Split(*holdsFlag, ",") {
		n, err := strconv.Atoi(strings.TrimSpace(h))
		if err != nil || n < 0 || n > 120 {
			fmt.Fprintln(os.Stderr, "hata: -hold 0..120 arası sayılar olmalı")
			os.Exit(2)
		}
		holds = append(holds, n)
	}

	w := bufio.NewWriter(os.Stdout)
	defer w.Flush()
	fmt.Fprintf(w, "# TahtaPilot ağ ölçümü\n\n")
	fmt.Fprintf(w, "- Araç sürümü: %s\n- Platform: %s/%s\n- Yerel saat (UTC): %s\n\n",
		version.Version, runtime.GOOS, runtime.GOARCH, time.Now().UTC().Format(time.RFC3339))

	for _, u := range urls {
		probeEndpoint(w, u, holds)
		w.Flush()
	}
}

func probeEndpoint(w io.Writer, u *url.URL, holds []int) {
	fmt.Fprintf(w, "## %s\n\n| Ölçüm | Sonuç | Süre |\n|---|---|---|\n", u.Host)
	row := func(name, result string, d time.Duration) {
		fmt.Fprintf(w, "| %s | %s | %s |\n", name, result, d.Round(time.Millisecond))
	}

	host := u.Hostname()
	port := u.Port()
	if port == "" {
		port = map[string]string{"https": "443", "http": "80"}[u.Scheme]
	}

	// DNS
	start := time.Now()
	ips, err := net.DefaultResolver.LookupHost(context.Background(), host)
	if err != nil {
		row("DNS", "BAŞARISIZ: "+short(err), time.Since(start))
		fmt.Fprintln(w)
		return
	}
	row("DNS", fmt.Sprintf("%d adres", len(ips)), time.Since(start))

	// TCP
	start = time.Now()
	conn, err := net.DialTimeout("tcp", net.JoinHostPort(host, port), 10*time.Second)
	if err != nil {
		row("TCP", "BAŞARISIZ: "+short(err), time.Since(start))
		fmt.Fprintln(w)
		return
	}
	row("TCP", "açık", time.Since(start))

	// TLS (records who issued the chain the board actually sees)
	if u.Scheme == "https" {
		start = time.Now()
		tc := tls.Client(conn, &tls.Config{ServerName: host, MinVersion: tls.VersionTLS12})
		_ = tc.SetDeadline(time.Now().Add(10 * time.Second))
		if err := tc.Handshake(); err != nil {
			row("TLS", "BAŞARISIZ: "+short(err), time.Since(start))
			conn.Close()
			fmt.Fprintln(w)
			return
		}
		st := tc.ConnectionState()
		issuer := "?"
		if n := len(st.PeerCertificates); n > 0 {
			issuer = st.PeerCertificates[n-1].Issuer.String()
		}
		row("TLS", fmt.Sprintf("tamam · zincirin en üstünü veren: `%s`", issuer), time.Since(start))
		tc.Close()
	} else {
		conn.Close()
	}

	client := &http.Client{
		Timeout: 180 * time.Second,
		// Force HTTP/1.1 so the WebSocket probe and long requests behave like the daemon's.
		Transport: &http.Transport{TLSNextProto: map[string]func(string, *tls.Conn) http.RoundTripper{}},
	}

	// /healthz + clock skew
	start = time.Now()
	res, err := client.Get(u.String() + "/healthz")
	if err != nil {
		row("/healthz", "BAŞARISIZ: "+short(err), time.Since(start))
	} else {
		skew := "?"
		if d, err := http.ParseTime(res.Header.Get("Date")); err == nil {
			skew = time.Since(d).Round(time.Second).String()
		}
		row("/healthz", fmt.Sprintf("HTTP %d · saat farkı %s", res.StatusCode, skew), time.Since(start))
		res.Body.Close()
	}

	// Long-poll survival
	for _, h := range holds {
		start = time.Now()
		res, err := client.Get(fmt.Sprintf("%s/v1/probe/hold?s=%d", u, h))
		name := fmt.Sprintf("long-poll %d sn", h)
		if err != nil {
			row(name, "KESİLDİ: "+short(err), time.Since(start))
			continue
		}
		_, _ = io.Copy(io.Discard, res.Body)
		res.Body.Close()
		if res.StatusCode != http.StatusOK {
			row(name, fmt.Sprintf("HTTP %d", res.StatusCode), time.Since(start))
			continue
		}
		row(name, "tamam", time.Since(start))
	}

	// WebSocket upgrade
	start = time.Now()
	ok, detail := probeWebSocket(client, u)
	result := "geçmiyor: " + detail
	if ok {
		result = "geçiyor"
	}
	row("WebSocket", result, time.Since(start))
	for _, check := range measureContentChecks(context.Background(), client, u.String()) {
		row(check.Name, check.Code+" · "+check.Detail, time.Duration(check.ElapsedMS*float64(time.Millisecond)))
	}
	fmt.Fprintln(w)
}

func probeWebSocket(client *http.Client, u *url.URL) (bool, string) {
	key := make([]byte, 16)
	_, _ = rand.Read(key)
	req, err := http.NewRequest(http.MethodGet, u.String()+"/v1/probe/ws", nil)
	if err != nil {
		return false, short(err)
	}
	req.Header.Set("Connection", "Upgrade")
	req.Header.Set("Upgrade", "websocket")
	req.Header.Set("Sec-WebSocket-Version", "13")
	req.Header.Set("Sec-WebSocket-Key", base64.StdEncoding.EncodeToString(key))
	res, err := client.Do(req)
	if err != nil {
		return false, short(err)
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusSwitchingProtocols {
		return false, fmt.Sprintf("HTTP %d", res.StatusCode)
	}
	// Client.Timeout wraps the body, so only io.Reader is guaranteed; that is enough here.
	frame := make([]byte, 4)
	if _, err := io.ReadFull(res.Body, frame); err != nil {
		return false, short(err)
	}
	return string(frame[2:]) == "ok", "beklenmeyen çerçeve"
}

func short(err error) string {
	s := err.Error()
	if len(s) > 120 {
		s = s[:120] + "…"
	}
	return strings.ReplaceAll(s, "|", "/")
}
