// Command tahtapilot-server-update performs one signed VPS server release check.
package main

import (
	"context"
	"log/slog"
	"net/http"
	"os"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/update"
)

func main() {
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))
	repo := strings.TrimSpace(os.Getenv("TP_UPDATE_REPO"))
	if repo == "" {
		repo = update.DefaultRepo
	}
	sources, err := update.SourceURLs(repo, nil)
	if err != nil {
		log.Error("update source configuration", "err", err)
		os.Exit(1)
	}
	assetRepo := strings.TrimSpace(os.Getenv("TP_SERVER_ASSET_REPO"))
	if assetRepo == "" {
		assetRepo = update.DefaultServerAssetRepo
	}
	assetBase, err := update.ServerAssetBase(assetRepo)
	if err != nil {
		log.Error("update source configuration", "err", err)
		os.Exit(1)
	}
	sources[0].PackageBase = assetBase
	u := &update.ServerUpdater{
		Client: &http.Client{}, Runner: update.ExecRunner{},
		RootDir: update.ServerRootDir, KeyPath: update.ServerReleaseKeyPath,
		Source: sources[0], HealthURL: update.ServerHealthURL,
		RustPath: update.RustServerPath, RustHealthURL: update.RustServerHealthURL,
	}
	if err := u.Round(context.Background()); err != nil {
		log.Error("server update round failed", "err", err)
		os.Exit(1)
	}
	log.Info("server update round complete")
}
