// Command tahtapilot-update performs one signed release check and exits.
package main

import (
	"context"
	"log/slog"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/update"
)

func updaterMode(args []string) (bool, int) {
	if len(args) == 0 {
		return false, 0
	}
	if len(args) == 1 && args[0] == "--system" {
		return true, 0
	}
	return false, 2
}

func main() {
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))
	system, exitCode := updaterMode(os.Args[1:])
	if exitCode != 0 {
		os.Exit(exitCode)
	}
	if system {
		u := &update.Updater{
			Runner: update.ExecRunner{}, StatusPath: update.StatusPath,
			SystemStatePath: update.SystemStatePath, SystemStatusPath: update.SystemStatusPath,
		}
		ctx, cancel := context.WithTimeout(context.Background(), 4*time.Hour)
		defer cancel()
		if err := u.SystemRound(ctx); err != nil {
			log.Error("system update round failed", "err", err)
			os.Exit(1)
		}
		log.Info("system update round complete")
		return
	}
	repo := strings.TrimSpace(os.Getenv("TP_UPDATE_REPO"))
	if repo == "" {
		repo = update.DefaultRepo
	}
	rawURLs := strings.TrimSpace(os.Getenv("TP_SERVER_URLS"))
	if rawURLs == "" {
		rawURLs = "http://127.0.0.1:8080"
	}
	endpoints, err := config.ParseServerURLs(rawURLs)
	if err != nil {
		log.Error("update endpoints", "err", err)
		os.Exit(1)
	}
	sources, err := update.SourceURLs(repo, endpoints)
	if err != nil {
		log.Error("update sources", "err", err)
		os.Exit(1)
	}
	u := &update.Updater{
		Client: &http.Client{}, Runner: update.ExecRunner{}, Sources: sources,
		KeyPath: update.ReleaseKeyPath, CacheDir: update.CachePath,
		StatePath: update.StatePath, BoardKeyPath: update.BoardKeyPath,
		StatusPath: update.StatusPath, SignalPath: update.SignalPath,
	}
	if err := u.Round(context.Background()); err != nil {
		log.Error("update round failed", "err", err)
		os.Exit(1)
	}
	log.Info("update round complete")
}
