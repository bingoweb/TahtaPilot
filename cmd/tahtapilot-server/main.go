// Command tahtapilot-server is the cloud control server. It listens on
// loopback only and is exposed through Cloudflare Named Tunnel (ADR 0006).
package main

import (
	"context"
	"errors"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"sync"
	"syscall"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/server"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

func main() {
	log := slog.New(slog.NewJSONHandler(os.Stdout, nil))
	cfg, err := config.LoadServer(nil)
	if err != nil {
		log.Error("config", "err", err)
		os.Exit(2)
	}

	app, err := server.New(cfg, log, nil)
	if err != nil {
		log.Error("initialize server", "err", err)
		os.Exit(2)
	}
	defer func() { _ = app.Close() }()
	srv := &http.Server{
		Addr:              cfg.Listen,
		Handler:           app.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
		// No WriteTimeout: long-poll and probe/hold keep responses open by design.
		IdleTimeout: 120 * time.Second,
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	go app.RunLeaseSweeper(ctx)
	go app.RunSpoolSweeper(ctx)
	go app.RunLabRetention(ctx)
	// The field writer outlives the signal: it stops only after Shutdown has
	// drained the handlers, so their last events reach the database.
	writerCtx, stopWriter := context.WithCancel(context.Background())
	var wg sync.WaitGroup
	wg.Go(func() { app.RunFieldWriter(writerCtx) })

	go func() {
		log.Info("tahtapilot-server listening", "addr", cfg.Listen, "version", version.Version, "codename", version.Codename(version.Version))
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Error("listen", "err", err)
			stop()
		}
	}()

	<-ctx.Done()
	shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	_ = srv.Shutdown(shutdownCtx)
	stopWriter()
	wg.Wait()
}
