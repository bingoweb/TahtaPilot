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
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"math/rand/v2"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

// ReprobeInterval is how often a fallback endpoint re-tries the preferred one (ADR 0006).
const ReprobeInterval = 10 * time.Minute

var writeMarkerFile = identity.WriteFileAtomic

type selftestCoordinator struct {
	stateDir string
	runner   *selftestRunner
	mu       sync.Mutex
	latest   int64
	wake     chan struct{}
}

// writeHandled retries briefly: on Windows a rename fails while another
// handle reads the target (P-21).
func writeHandled(ctx context.Context, path string, n int64) error {
	data, err := json.Marshal(struct {
		Handled int64 `json:"handled"`
	}{Handled: n})
	if err != nil {
		return err
	}
	for attempt := 0; ; attempt++ {
		err = writeMarkerFile(path, append(data, '\n'), 0o600)
		if err == nil || attempt == 9 {
			return err
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}

func newSelftestCoordinator(stateDir string, runner *selftestRunner) *selftestCoordinator {
	return &selftestCoordinator{
		stateDir: stateDir, runner: runner, wake: make(chan struct{}, 1),
	}
}

func (c *selftestCoordinator) request(n int64) {
	c.mu.Lock()
	if n > c.latest {
		c.latest = n
	}
	c.mu.Unlock()
	select {
	case c.wake <- struct{}{}:
	default:
	}
}

func (c *selftestCoordinator) run(ctx context.Context, log *slog.Logger) {
	if _, err := c.runner.run(ctx); err != nil && ctx.Err() == nil && log != nil {
		log.Warn("board selftest incomplete", "err", err)
	}
	path := filepath.Join(c.stateDir, "selftest-request.json")
	var stored struct {
		Handled int64 `json:"handled"`
	}
	if data, err := os.ReadFile(path); err == nil {
		_ = json.Unmarshal(data, &stored)
	}
	for {
		select {
		case <-ctx.Done():
			return
		case <-c.wake:
		}
		c.mu.Lock()
		n := c.latest
		c.mu.Unlock()
		if n <= stored.Handled {
			continue
		}
		if _, err := c.runner.runWithForce(ctx, true); err != nil {
			if ctx.Err() != nil {
				return
			}
			if log != nil {
				log.Warn("requested board selftest incomplete", "err", err)
			}
			continue
		}
		err := writeHandled(ctx, path, n)
		if err != nil {
			if log != nil {
				log.Warn("selftest request marker write failed", "err", err)
			}
			continue
		}
		stored.Handled = n
	}
}

// Daemon ties the board components together.
type Daemon struct {
	Cfg  config.Board
	Log  *slog.Logger
	Ring *LogRing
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
	use := &useTracker{changed: make(chan struct{}, 1)}
	data, _ := os.ReadFile(filepath.Join(d.Cfg.StateDir, SnapshotFile))
	use.Set(initialInUse(data))
	statusDone := make(chan struct{})
	go func() {
		defer close(statusDone)
		runStatus(ctx, statusPath(d.Cfg.StateDir, d.Cfg.Dev), d.Log, use)
	}()
	defer func() {
		cancel()
		<-statusDone
	}()
	l := &link{log: d.Log, wake: make(chan struct{}, 1), sleep: linkSleep, use: use}
	serverReady := make(chan struct{})
	shellReady := make(chan struct{})
	carrierReady := make(chan struct{})
	var reportCarrier *LongPoll
	var serverOnce, shellOnce sync.Once
	stageResponses := make(chan Frame, 1)
	ring := d.Ring
	if ring == nil {
		ring = NewLogRing()
	}
	lab := &labService{
		ctx: ctx, ring: ring, log: d.Log, use: use, start: time.Now(),
		buildPath: selftestBuildPath, journal: runJournal,
	}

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
		Handler:   l,
		ready:     make(chan struct{}),
		OnSelftestResult: func(f Frame) {
			select {
			case stageResponses <- f:
			default:
			}
		},
		OnHello: func(shellVersion string) {
			if shellVersion == version.Version {
				shellOnce.Do(func() { close(shellReady) })
			}
		},
		OnLabHello: lab.onHello,
		OnLabFrame: lab.onShell,
	}
	lab.ipc = ipc
	l.shell = ipc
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
	tester := &selftestRunner{
		stateDir: d.Cfg.StateDir, buildPath: selftestBuildPath,
		fixturesDir: selftestFixturesPath, expectedVersion: version.Version,
		vaultDir: filepath.Join(d.Cfg.StateDir, "vault"),
		now:      time.Now,
		clock: func() (time.Duration, bool) {
			select {
			case <-carrierReady:
				return reportCarrier.ClockOffset()
			default:
				return 0, false
			}
		},
		waitServer: func(ctx context.Context, limit time.Duration) bool {
			return waitSelftestSignal(ctx, serverReady, limit)
		},
		waitShell: func(ctx context.Context, shellVersion string, limit time.Duration) bool {
			if shellVersion != version.Version {
				return false
			}
			return waitSelftestSignal(ctx, shellReady, limit)
		},
		convert:     convertToPDF,
		media:       checkSelftestMedia,
		sendStage:   ipc.Send,
		stageResult: stageResponses,
		report: func(ctx context.Context, report selftestReport) error {
			select {
			case <-ctx.Done():
				return ctx.Err()
			case <-carrierReady:
				return reportCarrier.Report(ctx, report)
			}
		},
		sleep: linkSleep,
	}
	selftests := newSelftestCoordinator(d.Cfg.StateDir, tester)
	lab.runSelftest = func() { selftests.request(time.Now().UnixMilli()) }
	go lab.runLive(ctx)
	go selftests.run(ctx, d.Log)
	// Listening is independent of network availability, including a blocked
	// activation code. Sahne receives an unregistered welcome until enrollment.
	select {
	case <-ctx.Done():
		return nil
	case <-ipc.ready:
	}
	enrolled, err := d.enrollUntilReady(ctx, endpoints, ipc)
	if err != nil || ctx.Err() != nil {
		return err
	}
	if endpoints.Current() == nil {
		d.selectEndpoint(ctx, endpoints)
	}

	id, err := identity.Load(filepath.Join(d.Cfg.StateDir, "identity.json"))
	if err != nil {
		return err
	}
	serverKey, err := config.ParseServerPublicKey(d.Cfg.ServerPublicKey)
	if err != nil {
		return err
	}
	carrier := &LongPoll{Endpoints: endpoints, Identity: id, BoardID: enrolled.BoardID,
		ServerKey: serverKey, StateDir: d.Cfg.StateDir, Log: d.Log,
		Signal:        newUpdateSignalWriter(updateSignalPath(d.Cfg.StateDir, d.Cfg.Dev), d.Log),
		OnClock:       func(o time.Duration) { ipc.SetClockOffset(o.Milliseconds()) },
		OnSelftest:    selftests.request,
		OnLab:         lab.accept,
		OnPollSuccess: func() { serverOnce.Do(func() { close(serverReady) }) }}
	lab.carrier = carrier
	l.materials = &materialQueue{
		vault:     filepath.Join(d.Cfg.StateDir, "vault"),
		transport: carrier, shell: ipc, log: d.Log, sleep: linkSleep,
		onLocalIntent: l.trackLocalIntent,
		pending:       make(chan materialNotice, materialQueueSize),
	}
	reportCarrier = carrier
	close(carrierReady)
	linkDone := make(chan struct{})
	go func() {
		defer close(linkDone)
		l.start(ctx, carrier)
	}()
	defer func() {
		cancel()
		<-linkDone
	}()
	// Controller intents are lease-checked by the server before they are queued (1.10a).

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

func (d *Daemon) enrollUntilReady(ctx context.Context, endpoints *EndpointSelector, ipc *IPCServer) (protocol.EnrollmentResponse, error) {
	for attempt := 0; ; attempt++ {
		enrolled, err := Enroll(ctx, d.Cfg, endpoints)
		if ctx.Err() != nil {
			return protocol.EnrollmentResponse{}, nil
		}
		if err == nil {
			ipc.markEnrolled()
			d.Log.Info("board enrollment ready", "fingerprint", enrolled.BoardID[:8])
			return enrolled, nil
		}
		if errors.Is(err, errEnrollmentConfig) {
			return protocol.EnrollmentResponse{}, err
		}
		if errors.Is(err, errEnrollmentRejected) {
			d.Log.Error("board enrollment rejected; correct activation configuration and restart", "err", err)
			<-ctx.Done()
			return protocol.EnrollmentResponse{}, nil
		}
		delay := enrollmentRetryDelay(attempt, rand.Float64())
		d.Log.Warn("board enrollment retry scheduled", "err", err, "delay", delay)
		timer := time.NewTimer(delay)
		select {
		case <-ctx.Done():
			timer.Stop()
			return protocol.EnrollmentResponse{}, nil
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
