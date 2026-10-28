package e2e

import (
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"math/rand"
	"net/http"
	"net/http/httptest"
	"net/url"
	"path/filepath"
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

func TestLongPollThousandIntentsWithDeterministicDisconnections(t *testing.T) {
	cfg, err := config.LoadServer(func(string) string { return "" })
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	cfg.DBPath = filepath.Join(dir, "server.db")
	cfg.ActivationCode = "e2e-only"
	cfg.PollHold = 200 * time.Millisecond
	service, err := server.New(cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer service.Close()
	origin := httptest.NewServer(service.Handler())
	defer origin.Close()
	originURL, err := url.Parse(origin.URL)
	if err != nil {
		t.Fatal(err)
	}
	var disrupt atomic.Bool
	var mu sync.Mutex
	rng := rand.New(rand.NewSource(14))
	client := &http.Client{Timeout: 3 * time.Second}
	proxy := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		fault := 0
		if disrupt.Load() && r.URL.Path == "/v1/board/poll" {
			mu.Lock()
			n := rng.Intn(10)
			mu.Unlock()
			if n == 0 {
				fault = 1
			} else if n == 1 {
				fault = 2
			}
		}
		drop := func() {
			conn, _, err := w.(http.Hijacker).Hijack()
			if err == nil {
				_ = conn.Close()
			}
		}
		if fault == 1 {
			drop()
			return
		}
		req := r.Clone(r.Context())
		req.RequestURI = ""
		req.URL.Scheme = originURL.Scheme
		req.URL.Host = originURL.Host
		req.Host = originURL.Host
		res, err := client.Do(req)
		if err != nil {
			http.Error(w, "upstream unavailable", 502)
			return
		}
		defer res.Body.Close()
		if fault == 2 {
			_, _ = io.Copy(io.Discard, res.Body)
			drop()
			return
		}
		for key, vals := range res.Header {
			for _, value := range vals {
				w.Header().Add(key, value)
			}
		}
		w.WriteHeader(res.StatusCode)
		_, _ = io.Copy(w, res.Body)
	}))
	defer proxy.Close()
	proxyURL, err := url.Parse(proxy.URL)
	if err != nil {
		t.Fatal(err)
	}
	key, err := identity.Load(filepath.Join(dir, "server_key.json"))
	if err != nil {
		t.Fatal(err)
	}
	stateDir := t.TempDir()
	bcfg := config.Board{
		ServerURLs: []*url.URL{proxyURL}, StateDir: stateDir,
		ServerPublicKey: base64.RawURLEncoding.EncodeToString(key.Public),
		ActivationCode:  cfg.ActivationCode, BoardName: "E2E Board",
	}
	selector := board.NewEndpointSelector(bcfg.ServerURLs, nil)
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	enrollment, err := board.Enroll(ctx, bcfg, selector)
	if err != nil {
		t.Fatal(err)
	}
	id, err := identity.Load(filepath.Join(stateDir, "identity.json"))
	if err != nil {
		t.Fatal(err)
	}
	var tick atomic.Int64
	now := func() time.Time { return time.Now().Add(time.Duration(tick.Add(1)) * time.Second) }
	newTransport := func() *board.LongPoll {
		return &board.LongPoll{
			Endpoints: board.NewEndpointSelector(bcfg.ServerURLs, nil),
			Identity:  id, BoardID: enrollment.BoardID,
			ServerKey: ed25519.PublicKey(key.Public), StateDir: stateDir, Now: now,
		}
	}
	transport := newTransport()
	disrupt.Store(true)
	received := 0
	seen := make(map[string]bool)
	for batch := 0; batch < 20; batch++ {
		for i := batch*50 + 1; i <= (batch+1)*50; i++ {
			rev := int64(0)
			raw, err := json.Marshal(protocol.Envelope{
				V: 1, Kind: protocol.KindIntent, ID: fmt.Sprintf("%016d", i),
				BaseRev: &rev, Type: "scene.idle", Args: json.RawMessage("{}"),
			})
			if err != nil {
				t.Fatal(err)
			}
			if _, err := service.Enqueue(ctx, enrollment.BoardID, raw); err != nil {
				t.Fatalf("enqueue %d: %v", i, err)
			}
		}
		target := (batch + 1) * 50
		for received < target {
			if err := ctx.Err(); err != nil {
				t.Fatalf("deadline before %d: %v", target, err)
			}
			envs, err := transport.Receive(ctx)
			if err != nil {
				time.Sleep(10 * time.Millisecond)
				continue
			}
			for _, env := range envs {
				expected := fmt.Sprintf("%016d", received+1)
				if env.ID != expected || seen[env.ID] {
					t.Fatalf("out of order or duplicate: %s, expected %s", env.ID, expected)
				}
				seen[env.ID] = true
				received++
			}
		}
	}
	if received != 1000 {
		t.Fatalf("received %d", received)
	}
	disrupt.Store(false)
	if _, err := transport.Receive(ctx); err != nil {
		t.Fatal(err)
	}
	rev := int64(0)
	raw, _ := json.Marshal(protocol.Envelope{
		V: 1, Kind: protocol.KindIntent, ID: fmt.Sprintf("%016d", 1001),
		BaseRev: &rev, Type: "scene.idle", Args: json.RawMessage("{}"),
	})
	if _, err := service.Enqueue(ctx, enrollment.BoardID, raw); err != nil {
		t.Fatal(err)
	}
	restored := newTransport()
	envs, err := restored.Receive(ctx)
	if err != nil || len(envs) != 1 || envs[0].ID != fmt.Sprintf("%016d", 1001) {
		t.Fatalf("restart: %v %v", envs, err)
	}
	if len(seen) != 1000 {
		t.Fatal("incorrect delivery count")
	}
}
