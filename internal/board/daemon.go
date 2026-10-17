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
	"log/slog"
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
func (d *Daemon) Run(ctx context.Context) error {
	endpoints := NewEndpointSelector(d.Cfg.ServerURLs, nil)
	enrolled, err := Enroll(ctx, d.Cfg, endpoints)
	if err != nil {
		if ctx.Err() != nil {
			return nil
		}
		return err
	}
	d.Log.Info("board enrollment ready", "fingerprint", enrolled.BoardID[:8])
	if endpoints.Current() == nil {
		d.selectEndpoint(ctx, endpoints)
	}
	ctx, cancel := context.WithCancel(ctx)

	policy := PeerPolicy(DenyAll)
	if d.Cfg.Dev {
		d.Log.Warn("TP_DEV=1: IPC peer policy relaxed, never use in production")
		policy = AllowAnyForDev
	}
	ipc := &IPCServer{
		Path:      d.Cfg.IPCSocket,
		Policy:    policy,
		BoardName: d.Cfg.BoardName,
		Log:       d.Log,
	}
	ipcDone := make(chan struct{})
	go func() {
		defer close(ipcDone)
		if err := ipc.Serve(ctx); err != nil {
			d.Log.Error("ipc server stopped", "err", err)
		}
	}()
	defer func() { cancel(); <-ipcDone }()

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
