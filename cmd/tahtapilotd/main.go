// Command tahtapilotd is the board daemon (systemd system service).
package main

import (
	"context"
	"fmt"
	"log/slog"
	"os"
	"os/signal"
	"syscall"

	"github.com/taylansoylu/tahtapilot/internal/board"
	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

func main() {
	if len(os.Args) == 2 && os.Args[1] == "--version" {
		fmt.Printf("%s (%s)\n", version.Version, version.Codename(version.Version))
		return
	}
	ring := board.NewLogRing()
	log := slog.New(board.NewLogRingHandler(slog.NewJSONHandler(os.Stdout, nil), ring))
	cfg, err := config.LoadBoard(nil)
	if err != nil {
		log.Error("config", "err", err)
		os.Exit(2)
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	log.Info("tahtapilotd starting", "version", version.Version, "codename", version.Codename(version.Version), "endpoints", len(cfg.ServerURLs))
	d := &board.Daemon{Cfg: cfg, Log: log, Ring: ring}
	if err := d.Run(ctx); err != nil {
		log.Error("daemon stopped", "err", err)
		os.Exit(1)
	}
}
