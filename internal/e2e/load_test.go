package e2e

import (
	"bufio"
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"math"
	"math/rand"
	"net"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/board"
	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/server"
)

const loadCount = 1000

type loadLatency struct {
	P50Ms float64 `json:"p50Ms"`
	P95Ms float64 `json:"p95Ms"`
	Count int     `json:"count"`
}

type loadShell struct {
	mu         sync.Mutex
	revision   int64
	ledger     map[string]protocol.Envelope
	ledgerIDs  []string
	seen       map[string]bool
	duplicates int
}

func (s *loadShell) reply(env protocol.Envelope) protocol.Envelope {
	s.mu.Lock()
	defer s.mu.Unlock()
	if cached, ok := s.ledger[env.ID]; ok {
		s.duplicates++
		return cached
	}
	if env.Type == "scene.idle" {
		if s.seen[env.ID] {
			s.duplicates++
		}
		s.seen[env.ID] = true
	}
	s.revision++
	ok := true
	rev := s.revision
	ack := protocol.Envelope{V: 1, Kind: protocol.KindAck, ID: env.ID, OK: &ok, Rev: &rev}
	s.ledger[env.ID] = ack
	s.ledgerIDs = append(s.ledgerIDs, env.ID)
	if len(s.ledgerIDs) > 256 {
		delete(s.ledger, s.ledgerIDs[0])
		s.ledgerIDs = s.ledgerIDs[1:]
	}
	return ack
}

func (s *loadShell) assertSeen(prefix string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	for i := 1; i <= loadCount; i++ {
		id := fmt.Sprintf("%s%015d", prefix, i)
		if !s.seen[id] {
			return fmt.Errorf("shell missing intent %s", id)
		}
	}
	return nil
}

func runLoadShell(ctx context.Context, socketPath string, invites chan<- string, stats *loadShell, polling <-chan struct{}) error {
	var conn net.Conn
	var err error
	for ctx.Err() == nil {
		conn, err = net.DialTimeout("unix", socketPath, 100*time.Millisecond)
		if err == nil {
			break
		}
		select {
		case <-ctx.Done():
			return nil
		case <-time.After(10 * time.Millisecond):
		}
	}
	if ctx.Err() != nil {
		return nil
	}
	defer conn.Close()
	stop := context.AfterFunc(ctx, func() { _ = conn.Close() })
	defer stop()
	write := func(frame board.Frame) error {
		raw, err := json.Marshal(frame)
		if err != nil {
			return err
		}
		_, err = fmt.Fprintln(conn, string(raw))
		return err
	}
	if err := write(board.Frame{T: "hello"}); err != nil {
		return err
	}
	reader := bufio.NewReader(conn)
	invited := false
	inviteRetries := 0
	for ctx.Err() == nil {
		line, err := reader.ReadBytes('\n')
		if err != nil {
			if ctx.Err() != nil {
				return nil
			}
			return err
		}
		var frame board.Frame
		if err := json.Unmarshal(line, &frame); err != nil {
			return err
		}
		switch frame.T {
		case "welcome":
			if frame.Enrollment == "registered" && !invited {
				invited = true
				select {
				case <-ctx.Done():
					return nil
				case <-polling:
				}
				if err := write(board.Frame{T: "invite-request"}); err != nil {
					return err
				}
			}
		case "invite":
			select {
			case invites <- frame.URL:
			case <-ctx.Done():
				return nil
			}
		case "invite-error":
			inviteRetries++
			if inviteRetries > 10 {
				return fmt.Errorf("board invite failed after %d attempts", inviteRetries)
			}
			select {
			case <-ctx.Done():
				return nil
			case <-time.After(50 * time.Millisecond):
			}
			if err := write(board.Frame{T: "invite-request"}); err != nil {
				return err
			}
		case "intent":
			env, err := protocol.Decode(frame.Env)
			if err != nil {
				return fmt.Errorf("shell intent decode: %w", err)
			}
			if env.Type == "system.approval" {
				var args struct {
					PairingID string `json:"pairingId"`
				}
				if err := json.Unmarshal(env.Args, &args); err != nil {
					return err
				}
				accept := true
				if err := write(board.Frame{T: "decision", PairingID: args.PairingID, Accept: &accept}); err != nil {
					return err
				}
			}
			ack, err := json.Marshal(stats.reply(*env))
			if err != nil {
				return err
			}
			if err := write(board.Frame{T: "out", Env: ack}); err != nil {
				return err
			}
		}
	}
	return nil
}

func loadProxy(origin *httptest.Server, enabled *atomic.Bool, polling chan<- struct{}) *httptest.Server {
	upstream, _ := url.Parse(origin.URL)
	client := &http.Client{Timeout: 3 * time.Second}
	rng := rand.New(rand.NewSource(14))
	var mu sync.Mutex
	var firstPoll sync.Once
	return httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		fault := 0
		if enabled.Load() && r.URL.Path == "/v1/board/poll" {
			mu.Lock()
			fault = rng.Intn(20)
			mu.Unlock()
		}
		drop := func() {
			if conn, _, err := w.(http.Hijacker).Hijack(); err == nil {
				_ = conn.Close()
			}
		}
		if fault == 0 && enabled.Load() && r.URL.Path == "/v1/board/poll" {
			drop()
			return
		}
		req := r.Clone(r.Context())
		req.RequestURI = ""
		req.URL.Scheme, req.URL.Host, req.Host = upstream.Scheme, upstream.Host, upstream.Host
		res, err := client.Do(req)
		if err != nil {
			http.Error(w, "upstream unavailable", http.StatusBadGateway)
			return
		}
		defer res.Body.Close()
		// The server rejects signatures from its startup second (D2).
		if r.URL.Path == "/v1/board/poll" && res.StatusCode == http.StatusOK {
			firstPoll.Do(func() { close(polling) })
		}
		if fault == 1 && enabled.Load() && r.URL.Path == "/v1/board/poll" {
			_, _ = io.Copy(io.Discard, res.Body)
			drop()
			return
		}
		for key, values := range res.Header {
			for _, value := range values {
				w.Header().Add(key, value)
			}
		}
		w.WriteHeader(res.StatusCode)
		_, _ = io.Copy(w, res.Body)
	}))
}

func summarizeLatency(durations []time.Duration) (loadLatency, time.Duration) {
	sort.Slice(durations, func(i, j int) bool { return durations[i] < durations[j] })
	p50 := durations[int(math.Ceil(float64(len(durations))*0.50))-1]
	p95 := durations[int(math.Ceil(float64(len(durations))*0.95))-1]
	return loadLatency{
		P50Ms: float64(p50) / float64(time.Millisecond),
		P95Ms: float64(p95) / float64(time.Millisecond),
		Count: len(durations),
	}, durations[len(durations)-1]
}

func TestEndToEndThousandIntents(t *testing.T) {
	cfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	cfg.DBPath = filepath.Join(t.TempDir(), "server.db")
	cfg.ActivationCode = "e2e-load-only"
	cfg.PollHold = 200 * time.Millisecond
	cfg.PublicURL = "https://tahtapilot.example"
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	s, err := server.New(cfg, log, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	origin := httptest.NewServer(s.Handler())
	defer origin.Close()
	var disrupt atomic.Bool
	polling := make(chan struct{})
	proxy := loadProxy(origin, &disrupt, polling)
	defer proxy.Close()
	serverURL, err := url.Parse(proxy.URL)
	if err != nil {
		t.Fatal(err)
	}
	serverKey, err := identity.Load(filepath.Join(filepath.Dir(cfg.DBPath), "server_key.json"))
	if err != nil {
		t.Fatal(err)
	}
	socketDir, err := os.MkdirTemp("", "tp-e2e-load-")
	if err != nil {
		t.Fatal(err)
	}
	defer os.RemoveAll(socketDir)
	bcfg := config.Board{
		ServerURLs: []*url.URL{serverURL}, StateDir: t.TempDir(),
		IPCSocket: filepath.Join(socketDir, "s.sock"), Dev: true,
		ServerPublicKey: base64.RawURLEncoding.EncodeToString(ed25519.PublicKey(serverKey.Public)),
		ActivationCode:  cfg.ActivationCode, BoardName: "Load Board",
	}
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Minute)
	defer cancel()
	if _, err := board.Enroll(ctx, bcfg, board.NewEndpointSelector(bcfg.ServerURLs, nil)); err != nil {
		t.Fatal(err)
	}
	daemonDone := make(chan error, 1)
	go func() { daemonDone <- (&board.Daemon{Cfg: bcfg, Log: log}).Run(ctx) }()
	invites := make(chan string, 1)
	shell := &loadShell{ledger: make(map[string]protocol.Envelope), seen: make(map[string]bool)}
	shellDone := make(chan error, 1)
	go func() { shellDone <- runLoadShell(ctx, bcfg.IPCSocket, invites, shell, polling) }()
	defer func() {
		cancel()
		for _, done := range []<-chan error{shellDone, daemonDone} {
			select {
			case err := <-done:
				if err != nil {
					t.Errorf("shutdown: %v", err)
				}
			case <-time.After(3 * time.Second):
				t.Error("shutdown timeout")
			}
		}
	}()

	var invite string
	select {
	case invite = <-invites:
	case err := <-shellDone:
		t.Fatalf("shell ended before invite: %v", err)
	case <-time.After(8 * time.Second):
		t.Fatal("board pairing invite timeout")
	}
	phone := newLoadPhone(t, origin.URL)
	if err := phone.pair(ctx, origin.URL, invite); err != nil {
		t.Fatal(err)
	}
	if err := phone.connect(ctx); err != nil {
		t.Fatal(err)
	}
	defer phone.close()

	healthyCtx, stopHealthy := context.WithTimeout(ctx, 90*time.Second)
	healthySamples, err := phone.runIntents(healthyCtx, "h", false)
	stopHealthy()
	if err != nil {
		t.Fatalf("healthy run: %v", err)
	}
	if err := shell.assertSeen("h"); err != nil {
		t.Fatal(err)
	}
	healthy, healthyMax := summarizeLatency(healthySamples)
	t.Logf("healthy p50=%.2f ms p95=%.2f ms max=%s count=%d", healthy.P50Ms, healthy.P95Ms, healthyMax, healthy.Count)

	disrupt.Store(true)
	faultyCtx, stopFaulty := context.WithTimeout(ctx, 90*time.Second)
	faultySamples, err := phone.runIntents(faultyCtx, "f", true)
	stopFaulty()
	disrupt.Store(false)
	if err != nil {
		t.Fatalf("faulty run: %v", err)
	}
	if err := shell.assertSeen("f"); err != nil {
		t.Fatal(err)
	}
	faulty, faultyMax := summarizeLatency(faultySamples)
	t.Logf("faulty p50=%.2f ms p95=%.2f ms max=%s count=%d", faulty.P50Ms, faulty.P95Ms, faultyMax, faulty.Count)
	if healthy.Count != loadCount || faulty.Count != loadCount {
		t.Fatalf("ack counts: healthy=%d faulty=%d", healthy.Count, faulty.Count)
	}

	result := map[string]loadLatency{"healthy": healthy, "faulty": faulty}
	raw, err := json.MarshalIndent(result, "", "  ")
	if err != nil {
		t.Fatal(err)
	}
	dir := filepath.Join("..", "..", "var", "e2e")
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "latency.json"), append(raw, '\n'), 0o644); err != nil {
		t.Fatal(err)
	}
	if raceEnabled {
		t.Logf("latency limits are checked without -race (CI step \"Load test latency\")")
	} else if healthy.P95Ms >= 300 || faulty.P95Ms >= 2000 || faultyMax >= 10*time.Second {
		t.Fatalf("latency limits: healthy p95 %.2f ms, faulty p95 %.2f ms, faulty max %s", healthy.P95Ms, faulty.P95Ms, faultyMax)
	}
	if len(phone.pending) != 0 {
		t.Fatalf("pending intents after both runs: %d", len(phone.pending))
	}
	if len(phone.acks) != 2*loadCount {
		t.Fatalf("unique phone acks = %d, want %d", len(phone.acks), 2*loadCount)
	}
	if !strings.HasPrefix(invite, "https://") {
		t.Fatalf("invite URL must be HTTPS")
	}
}
