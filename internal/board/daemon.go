// Package board is the board daemon (cmd/tahtapilotd).
//
// Responsibilities (docs/ARCHITECTURE.md §2): Ed25519 identity, enrollment,
// transport ladder, lease checks, forwarding intents to the Sahne shell over
// the Unix socket, forwarding shell output to the server, state snapshot
// persistence, and (Faz 2) the material vault.
//
// It never draws UI, never runs the reducer and never opens an inbound port
// (Faz 3 local WebSocket is the only, explicitly gated, exception).
package board

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"math/rand/v2"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
)

// ReprobeInterval is how often a fallback endpoint re-tries the preferred one (ADR 0006).
const ReprobeInterval = 10 * time.Minute

// Daemon ties the board components together.
type Daemon struct {
	Cfg config.Board
	Log *slog.Logger
}

// Run blocks until ctx is cancelled.
func (d *Daemon) Run(parent context.Context) (runErr error) {
	if parent.Err() != nil {
		return nil
	}
	if err := validateEnrollmentEndpoints(d.Cfg.ServerURLs); err != nil {
		return err
	}
	endpoints := NewEndpointSelector(d.Cfg.ServerURLs, nil)
	ctx, cancel := context.WithCancel(parent)

	policy := PeerPolicy(ActiveSessionPolicy{}.Check)
	if d.Cfg.Dev {
		d.Log.Warn("TP_DEV=1: IPC peer policy relaxed, never use in production")
		policy = AllowAnyForDev
	}
	ipc := &IPCServer{
		Path:      d.Cfg.IPCSocket,
		Policy:    policy,
		BoardName: d.Cfg.BoardName,
		StateDir:  d.Cfg.StateDir,
		Log:       d.Log,
		ready:     make(chan struct{}),
	}
	ipcDone := make(chan error, 1)
	go func() {
		ipcDone <- ipc.Serve(ctx)
		cancel()
	}()
	defer func() {
		cancel()
		if err := <-ipcDone; err != nil && runErr == nil && parent.Err() == nil {
			runErr = fmt.Errorf("IPC configuration: %w", err)
		}
	}()
	// Listening is independent of network availability, including a blocked
	// activation code. Sahne receives an unregistered welcome until enrollment.
	select {
	case <-ctx.Done():
		return nil
	case <-ipc.ready:
	}
	if err := d.enrollUntilReady(ctx, endpoints, ipc); err != nil || ctx.Err() != nil {
		return err
	}
	if endpoints.Current() == nil {
		d.selectEndpoint(ctx, endpoints)
	}

	// TODO(faz-1): run the LongPoll transport loop: Receive -> lease check -> ipc.Send(intent),
	// shell "out" frames -> Transport.Send. Reply shell_offline when
	// !ipc.Connected().

	ticker := time.NewTicker(ReprobeInterval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
			if !endpoints.IsPreferred() {
				d.selectEndpoint(ctx, endpoints)
			}
		}
	}
}

func (d *Daemon) enrollUntilReady(ctx context.Context, endpoints *EndpointSelector, ipc *IPCServer) error {
	for attempt := 0; ; attempt++ {
		enrolled, err := Enroll(ctx, d.Cfg, endpoints)
		if ctx.Err() != nil {
			return nil
		}
		if err == nil {
			ipc.markEnrolled()
			d.Log.Info("board enrollment ready", "fingerprint", enrolled.BoardID[:8])
			return nil
		}
		if errors.Is(err, errEnrollmentConfig) {
			return err
		}
		if errors.Is(err, errEnrollmentRejected) {
			d.Log.Error("board enrollment rejected; correct activation configuration and restart", "err", err)
			<-ctx.Done()
			return nil
		}
		delay := enrollmentRetryDelay(attempt, rand.Float64())
		d.Log.Warn("board enrollment retry scheduled", "err", err, "delay", delay)
		timer := time.NewTimer(delay)
		select {
		case <-ctx.Done():
			timer.Stop()
			return nil
		case <-timer.C:
		}
	}
}

func enrollmentRetryDelay(attempt int, sample float64) time.Duration {
	base := time.Second
	for i := 0; i < attempt && base < time.Minute; i++ {
		base = min(2*base, time.Minute)
	}
	return time.Duration(float64(base) * (0.8 + 0.4*sample))
}

func (d *Daemon) selectEndpoint(ctx context.Context, sel *EndpointSelector) {
	probeCtx, cancel := context.WithTimeout(ctx, 30*time.Second)
	defer cancel()
	u, err := sel.Select(probeCtx)
	if err != nil {
		d.Log.Warn("no server endpoint reachable", "err", err)
		return
	}
	d.Log.Info("server endpoint selected", "host", u.Host, "preferred", sel.IsPreferred())
}
