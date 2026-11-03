package e2e

import (
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"path"
	"strings"
	"time"

	"github.com/coder/websocket"
	"github.com/coder/websocket/wsjson"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

type loadPhone struct {
	key     *ecdsa.PrivateKey
	pub     string
	wsURL   string
	conn    *websocket.Conn
	pending map[string]time.Time
	order   []string
	acks    map[string]bool
}

func newLoadPhone(t interface{ Fatal(...any) }, serverURL string) *loadPhone {
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	pub := elliptic.Marshal(elliptic.P256(), key.PublicKey.X, key.PublicKey.Y)
	return &loadPhone{
		key: key, pub: base64.RawURLEncoding.EncodeToString(pub),
		wsURL:   "ws" + strings.TrimPrefix(serverURL, "http") + "/v1/controller/ws",
		pending: make(map[string]time.Time), acks: make(map[string]bool),
	}
}

func (p *loadPhone) close() {
	if p.conn != nil {
		_ = p.conn.CloseNow()
	}
}

func (p *loadPhone) pair(ctx context.Context, serverURL, invite string) error {
	parsed, err := url.Parse(invite)
	if err != nil || !strings.HasPrefix(parsed.Path, "/e/") {
		return fmt.Errorf("invalid board invite: %w", err)
	}
	token := path.Base(parsed.Path)
	raw, err := json.Marshal(map[string]string{
		"invite": token, "devicePublicKey": p.pub, "deviceName": "Load Teacher",
	})
	if err != nil {
		return err
	}
	client := &http.Client{Timeout: 4 * time.Second}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, serverURL+"/v1/pair/redeem", bytes.NewReader(raw))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	res, err := client.Do(req)
	if err != nil {
		return err
	}
	var redeemed struct {
		PairingID string `json:"pairingId"`
		Status    string `json:"status"`
	}
	err = json.NewDecoder(io.LimitReader(res.Body, 2048)).Decode(&redeemed)
	_ = res.Body.Close()
	if err != nil || res.StatusCode != http.StatusOK || redeemed.Status != "pending_approval" {
		return fmt.Errorf("pair redeem status=%d body=%+v err=%v", res.StatusCode, redeemed, err)
	}
	waitCtx, cancel := context.WithTimeout(ctx, 8*time.Second)
	defer cancel()
	for waitCtx.Err() == nil {
		req, err := http.NewRequestWithContext(waitCtx, http.MethodGet,
			serverURL+"/v1/pair/status/"+redeemed.PairingID, nil)
		if err != nil {
			return err
		}
		res, err := client.Do(req)
		if err != nil {
			return err
		}
		var state struct {
			Status string `json:"status"`
		}
		err = json.NewDecoder(io.LimitReader(res.Body, 1024)).Decode(&state)
		_ = res.Body.Close()
		if err != nil || res.StatusCode != http.StatusOK {
			return fmt.Errorf("pair status=%d err=%v", res.StatusCode, err)
		}
		if state.Status == "approved" {
			return nil
		}
		if state.Status != "pending_approval" {
			return fmt.Errorf("pair status %s", state.Status)
		}
		select {
		case <-waitCtx.Done():
		case <-time.After(25 * time.Millisecond):
		}
	}
	return waitCtx.Err()
}

func (p *loadPhone) connect(ctx context.Context) error {
	authCtx, cancel := context.WithTimeout(ctx, 5*time.Second)
	defer cancel()
	conn, _, err := websocket.Dial(authCtx, p.wsURL, nil)
	if err != nil {
		return err
	}
	connected := false
	defer func() {
		if !connected {
			_ = conn.CloseNow()
		}
	}()
	var challenge struct {
		T     string `json:"t"`
		Nonce string `json:"nonce"`
	}
	if err := wsjson.Read(authCtx, conn, &challenge); err != nil {
		return err
	}
	if challenge.T != "challenge" || challenge.Nonce == "" {
		return fmt.Errorf("unexpected challenge: %+v", challenge)
	}
	sum := sha256.Sum256([]byte("tahtapilot-controller-v1\n" + challenge.Nonce))
	r, s, err := ecdsa.Sign(rand.Reader, p.key, sum[:])
	if err != nil {
		return err
	}
	sig := make([]byte, 64)
	r.FillBytes(sig[:32])
	s.FillBytes(sig[32:])
	if err := wsjson.Write(authCtx, conn, map[string]string{
		"t": "auth", "devicePublicKey": p.pub,
		"signature": base64.RawURLEncoding.EncodeToString(sig),
	}); err != nil {
		return err
	}
	for _, want := range []string{"ready", "board"} {
		var msg struct {
			T string `json:"t"`
		}
		if err := wsjson.Read(authCtx, conn, &msg); err != nil {
			return err
		}
		if msg.T != want {
			return fmt.Errorf("phone setup got %s instead of %s", msg.T, want)
		}
	}
	p.conn = conn
	connected = true
	return nil
}

func (p *loadPhone) write(ctx context.Context, id string) error {
	rev := int64(0)
	return wsjson.Write(ctx, p.conn, map[string]any{
		"t": "intent",
		"env": protocol.Envelope{
			V: 1, Kind: protocol.KindIntent, ID: id,
			BaseRev: &rev, Type: "scene.idle", Args: json.RawMessage("{}"),
		},
	})
}

func (p *loadPhone) reconnect(ctx context.Context) error {
	p.close()
	delay := time.Second
	for ctx.Err() == nil {
		for id, start := range p.pending {
			if time.Since(start) >= 30*time.Second {
				return fmt.Errorf("stale unacked intent %s", id)
			}
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(delay):
		}
		if err := p.connect(ctx); err == nil {
			allSent := true
			for _, id := range p.order {
				if _, pending := p.pending[id]; pending {
					if err := p.write(ctx, id); err != nil {
						allSent = false
						break
					}
				}
			}
			if allSent {
				return nil
			}
		}
		p.close()
		delay = min(10*time.Second, delay*2)
	}
	return ctx.Err()
}

func (p *loadPhone) send(ctx context.Context, id string) error {
	if p.acks[id] {
		return fmt.Errorf("id already acknowledged: %s", id)
	}
	p.pending[id] = time.Now()
	p.order = append(p.order, id)
	if err := p.write(ctx, id); err != nil {
		return p.reconnect(ctx)
	}
	return nil
}

func (p *loadPhone) readAck(ctx context.Context) (time.Duration, error) {
	for ctx.Err() == nil {
		var msg struct {
			T   string          `json:"t"`
			Env json.RawMessage `json:"env"`
		}
		if err := wsjson.Read(ctx, p.conn, &msg); err != nil {
			if ctx.Err() != nil {
				return 0, ctx.Err()
			}
			if websocket.CloseStatus(err) == websocket.StatusCode(4401) {
				return 0, fmt.Errorf("phone authorization revoked: %w", err)
			}
			if err := p.reconnect(ctx); err != nil {
				return 0, err
			}
			continue
		}
		if msg.T != "out" {
			if msg.T == "replaced" || msg.T == "ended" {
				return 0, fmt.Errorf("phone control ended: %s", msg.T)
			}
			continue
		}
		env, err := protocol.Decode(msg.Env)
		if err != nil {
			return 0, err
		}
		if env.Kind != protocol.KindAck {
			continue
		}
		start, found := p.pending[env.ID]
		if !found {
			return 0, fmt.Errorf("duplicate or unexpected phone ack: %s", env.ID)
		}
		if env.OK == nil || !*env.OK {
			return 0, fmt.Errorf("negative phone ack: %s (%s)", env.ID, env.Code)
		}
		delete(p.pending, env.ID)
		p.acks[env.ID] = true
		return time.Since(start), nil
	}
	return 0, ctx.Err()
}

func (p *loadPhone) runIntents(ctx context.Context, prefix string, forceReconnect bool) ([]time.Duration, error) {
	durations := make([]time.Duration, 0, loadCount)
	sent := 0
	for len(durations) < loadCount {
		for sent < loadCount && len(p.pending) < 8 {
			id := fmt.Sprintf("%s%015d", prefix, sent+1)
			if err := p.send(ctx, id); err != nil {
				return nil, fmt.Errorf("send %s: %w", id, err)
			}
			sent++
			if forceReconnect && sent == 504 {
				p.close()
				break
			}
		}
		d, err := p.readAck(ctx)
		if err != nil {
			return nil, fmt.Errorf("ack %d of %d: %w", len(durations)+1, loadCount, err)
		}
		if d >= 10*time.Second {
			return nil, fmt.Errorf("ack %d slower than 10 seconds: %s", len(durations)+1, d)
		}
		durations = append(durations, d)
	}
	if len(p.pending) != 0 {
		return nil, fmt.Errorf("unacknowledged intents: %d", len(p.pending))
	}
	return durations, nil
}
