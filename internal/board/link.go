package board

import (
	"context"
	"encoding/json"
	"errors"
	"log/slog"
	"math/rand/v2"
	"strings"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

const (
	MaxPendingOut       = 256
	MaxDecisionAttempts = 3
)

type carrier interface {
	Receive(context.Context) ([]protocol.Envelope, error)
	Send(context.Context, []protocol.Envelope) error
	Invite(context.Context) (Invite, error)
	DecidePairing(context.Context, string, bool) (string, error)
	EndLease(context.Context) error
	ForgetDevices(context.Context) error
}

type shell interface {
	ForwardIntent(string, json.RawMessage) error
	Send(Frame) error
	MarkPaired() error
	ForgetPaired() error
}

// Sıra numaralı kayıt: taşmada atılanlar gönderimden sonra yanlış silinmez.
type pendingOut struct {
	seq uint64
	env protocol.Envelope
	raw int // json.Marshal(env) uzunluğu, push'ta bir kez hesaplanır.
}

type link struct {
	shell     shell
	log       *slog.Logger
	sleep     func(context.Context, time.Duration) bool
	materials *materialQueue
	use       *useTracker

	mu           sync.Mutex
	carrier      carrier
	ctx          context.Context
	out          []pendingOut
	seq          uint64
	wake         chan struct{}
	localIntents map[string]bool
}

func (l *link) trackLocalIntent(id string, add bool) {
	l.mu.Lock()
	defer l.mu.Unlock()
	if add {
		if l.localIntents == nil {
			l.localIntents = make(map[string]bool)
		}
		l.localIntents[id] = true
	} else {
		delete(l.localIntents, id)
	}
}

func (l *link) consumeLocalAck(id string) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	if !l.localIntents[id] {
		return false
	}
	delete(l.localIntents, id)
	return true
}

func linkSleep(ctx context.Context, d time.Duration) bool {
	timer := time.NewTimer(d)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return false
	case <-timer.C:
		return true
	}
}

func originFor(env protocol.Envelope) string {
	// originFor: kaynağı tür önekinden, yalnız sunucu kuyruğu için.
	if strings.HasPrefix(env.Type, "system.") {
		return "system"
	}
	return "controller"
}

func (l *link) OnShellFrame(f Frame) {
	switch f.T {
	case "invite-request":
		l.mu.Lock()
		c, ctx := l.carrier, l.ctx
		l.mu.Unlock()
		if c == nil || ctx == nil {
			_ = l.shell.Send(Frame{T: "invite-error"})
			return
		}
		go l.invite(ctx, c)
	case "forget-devices":
		l.mu.Lock()
		c, ctx := l.carrier, l.ctx
		l.mu.Unlock()
		if c == nil || ctx == nil {
			_ = l.shell.Send(Frame{T: "forget-error"})
			return
		}
		go l.forget(ctx, c)
	case "out":
		env, err := protocol.Decode(f.Env)
		if err != nil || (env.Kind != protocol.KindAck && env.Kind != protocol.KindState) {
			l.log.Warn("ipc out frame rejected")
			return
		}
		if env.Kind == protocol.KindAck && l.consumeLocalAck(env.ID) {
			return
		}
		l.push(*env)
	case "decision":
		pairingID, accept, ok := Decision(f)
		if !ok {
			l.log.Warn("ipc decision frame rejected")
			return
		}
		l.mu.Lock()
		c, ctx := l.carrier, l.ctx
		l.mu.Unlock()
		if c == nil || ctx == nil {
			l.log.Warn("pairing decision before enrollment dropped")
			return
		}
		go l.decide(ctx, c, pairingID, accept)
	case "release":
		if l.use != nil {
			l.use.Set(false)
		}
		l.mu.Lock()
		c, ctx := l.carrier, l.ctx
		l.mu.Unlock()
		if c == nil || ctx == nil {
			l.log.Warn("lease release before enrollment dropped")
			return
		}
		go l.release(ctx, c)
	}
}

func (l *link) forget(ctx context.Context, c carrier) {
	if err := c.ForgetDevices(ctx); err != nil {
		if ctx.Err() == nil {
			_ = l.shell.Send(Frame{T: "forget-error"})
		}
		return
	}
	if err := l.shell.ForgetPaired(); err != nil {
		_ = l.shell.Send(Frame{T: "forget-error"})
	}
}

func (l *link) invite(ctx context.Context, c carrier) {
	value, err := c.Invite(ctx)
	if ctx.Err() != nil {
		return
	}
	if err != nil {
		_ = l.shell.Send(Frame{T: "invite-error"})
		return
	}
	_ = l.shell.Send(Frame{T: "invite", URL: value.URL, ExpiresAt: value.ExpiresAt})
}

func (l *link) push(env protocol.Envelope) {
	data, err := json.Marshal(env)
	if err != nil {
		l.log.Warn("ipc out frame rejected")
		return
	}
	// A frame that can never fit one events body would block the queue head forever.
	if len(`{"envelopes":[]}`)+len(data)+1 > protocol.MaxEventsBody {
		l.log.Warn("shell output too large; dropped")
		return
	}
	l.mu.Lock()
	l.seq++
	l.out = append(l.out, pendingOut{seq: l.seq, env: env, raw: len(data)})
	if len(l.out) > MaxPendingOut {
		l.out = l.out[1:]
		l.log.Warn("shell output dropped")
	}
	l.mu.Unlock()
	select {
	case l.wake <- struct{}{}:
	default:
	}
}

// Parti: 32 büyük state zarfı 64 KiB'ye sığmaz; boyutla sınırla.
func nextBatch(out []pendingOut) ([]protocol.Envelope, uint64) {
	size := len(`{"envelopes":[]}`)
	var batch []protocol.Envelope
	var last uint64
	for _, p := range out {
		if len(batch) == protocol.MaxEventEnvelopes || size+p.raw+1 > protocol.MaxEventsBody {
			break
		}
		size += p.raw + 1
		batch = append(batch, p.env)
		last = p.seq
	}
	return batch, last
}

func (l *link) deliver(ctx context.Context, envs []protocol.Envelope) {
	for _, env := range envs {
		if ctx.Err() != nil {
			return
		}
		switch env.Kind {
		case protocol.KindIntent:
			if env.Type == "system.incoming" {
				if l.materials != nil {
					var notice materialNotice
					if err := json.Unmarshal(env.Args, &notice); err == nil {
						l.materials.enqueue(ctx, notice)
					}
				}
				continue
			}
			if env.Type == "system.controller" && l.use != nil {
				var controller struct {
					Name *string `json:"name"`
				}
				if json.Unmarshal(env.Args, &controller) == nil {
					l.use.Set(controller.Name != nil)
				}
			}
			raw, err := json.Marshal(env)
			if err != nil {
				l.log.Warn("intent not forwarded")
				continue
			}
			if err := l.shell.ForwardIntent(originFor(env), raw); err != nil {
				if errors.Is(err, ErrShellOffline) {
					l.push(protocol.NewAckError(env.ID, protocol.CodeShellOffline, "shell not connected"))
				} else {
					l.log.Warn("intent not forwarded")
				}
			} else if env.Type == "lease.end" && l.use != nil {
				l.use.Set(false)
			}
		case protocol.KindSync:
			_ = l.shell.Send(Frame{T: "sync"})
		}
	}
}

func (l *link) receive(ctx context.Context) {
	attempt := 0
	for ctx.Err() == nil {
		l.mu.Lock()
		c := l.carrier
		l.mu.Unlock()
		envs, err := c.Receive(ctx)
		if ctx.Err() != nil {
			return
		}
		if err != nil {
			l.log.Warn("long-poll failed", "reason", failureReason(err))
			if !l.sleep(ctx, PollRetryDelay(attempt, rand.Float64())) {
				return
			}
			attempt++
			continue
		}
		attempt = 0
		l.deliver(ctx, envs)
	}
}

func (l *link) send(ctx context.Context) {
	attempt := 0
	for ctx.Err() == nil {
		l.mu.Lock()
		batch, last := nextBatch(l.out)
		c := l.carrier
		l.mu.Unlock()
		if len(batch) == 0 {
			select {
			case <-ctx.Done():
				return
			case <-l.wake:
				continue
			}
		}
		if err := c.Send(ctx, batch); err != nil {
			if ctx.Err() != nil {
				return
			}
			l.log.Warn("shell output send failed", "reason", failureReason(err))
			if !l.sleep(ctx, PollRetryDelay(attempt, rand.Float64())) {
				return
			}
			attempt++
			continue
		}
		attempt = 0
		l.mu.Lock()
		// send, başarıdan sonra:
		for len(l.out) > 0 && l.out[0].seq <= last {
			l.out = l.out[1:]
		}
		l.mu.Unlock()
	}
}

func (l *link) decide(ctx context.Context, c carrier, pairingID string, accept bool) {
	for attempt := 0; attempt < MaxDecisionAttempts && ctx.Err() == nil; attempt++ {
		status, err := c.DecidePairing(ctx, pairingID, accept)
		if ctx.Err() != nil {
			return
		}
		if err == nil {
			if status == "approved" {
				if err := l.shell.MarkPaired(); err != nil {
					l.log.Warn("pairing ownership persistence failed")
				}
			}
			l.log.Info("pairing decision delivered", "status", status)
			return
		}
		if errors.Is(err, ErrPairingClosed) {
			l.log.Warn("pairing decision refused: no longer pending")
			return
		}
		if attempt == MaxDecisionAttempts-1 {
			l.log.Warn("pairing decision not delivered")
			return
		}
		if !l.sleep(ctx, PollRetryDelay(attempt, rand.Float64())) {
			return
		}
	}
}

func (l *link) release(ctx context.Context, c carrier) {
	for attempt := 0; attempt < MaxDecisionAttempts && ctx.Err() == nil; attempt++ {
		err := c.EndLease(ctx)
		if ctx.Err() != nil {
			return
		}
		if err == nil {
			return
		}
		if attempt == MaxDecisionAttempts-1 {
			l.log.Warn("lease release not delivered")
			return
		}
		if !l.sleep(ctx, PollRetryDelay(attempt, rand.Float64())) {
			return
		}
	}
}

func (l *link) start(ctx context.Context, c carrier) {
	l.mu.Lock()
	l.carrier, l.ctx = c, ctx
	l.mu.Unlock()
	materialDone := make(chan struct{})
	if l.materials != nil {
		go func() {
			defer close(materialDone)
			l.materials.run(ctx)
		}()
	} else {
		close(materialDone)
	}
	done := make(chan struct{})
	go func() {
		defer close(done)
		l.send(ctx)
	}()
	l.receive(ctx)
	<-done
	<-materialDone
}

var _ ShellHandler = (*link)(nil)
