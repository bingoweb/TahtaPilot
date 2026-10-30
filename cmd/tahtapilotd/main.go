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
	log := slog.New(slog.NewJSONHandler(os.Stdout, nil))
	cfg, err := config.LoadBoard(nil)
	if err != nil {
		log.Error("config", "err", err)
		os.Exit(2)
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	log.Info("tahtapilotd starting", "version", version.Version, "codename", version.Codename(version.Version), "endpoints", len(cfg.ServerURLs))
	d := &board.Daemon{Cfg: cfg, Log: log}
	if err := d.Run(ctx); err != nil {
		log.Error("daemon stopped", "err", err)
		os.Exit(1)
	}
}
