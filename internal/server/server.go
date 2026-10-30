// Package server is the cloud control server (cmd/tahtapilot-server).
//
// Responsibilities (docs/ARCHITECTURE.md §2): board enrollment and request
// signature verification, invites, owner-device pairing, leases, intent
// queueing and ack/state routing. It never runs the reducer and treats
// BoardState as opaque JSON.
//
// It listens on loopback only and is exposed through Cloudflare Named Tunnel
// (ADR 0006).
package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"log/slog"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"strings"
	"sync/atomic"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/server/store"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

// Server wires HTTP routes to their handlers.
type Server struct {
	cfg              config.Server
	log              *slog.Logger
	now              func() time.Time
	db               *sql.DB
	key              *identity.Identity
	auth             boardAuthState
	blob             probeBlobLimiter
	mirrorLimiter    probeBlobLimiter
	mirrorHTTPClient *http.Client
	githubHTTPClient *http.Client
	githubStatusURL  string
	mirrorState      updateMirrorState
	hookLimiter      probeBlobLimiter
	updateSignal     atomic.Int64
	hub              pollHub
	events           eventSink
	controllers      *controllerHub
}

// New constructs a Server. now may be nil (time.Now).
func New(cfg config.Server, log *slog.Logger, now func() time.Time) (*Server, error) {
	if now == nil {
		now = time.Now
	}
	started := now()
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	db, err := store.Open(ctx, cfg.DBPath)
	if err != nil {
		return nil, err
	}
	key, err := loadServerKey(cfg.DBPath, started)
	if err != nil {
		_ = db.Close()
		return nil, err
	}
	s := &Server{cfg: cfg, log: log, now: now, db: db, key: key, auth: boardAuthState{
		started: started,
		seen:    make(map[replayKey]time.Time), attempts: make(map[[32]byte]enrollWindow),
	}}
	s.mirrorLimiter.limit = 600
	s.controllers = newControllerHub(s)
	s.events = s.controllers
	return s, nil
}

// Close releases the database after HTTP shutdown.
func (s *Server) Close() error { return s.db.Close() }

// Handler returns the root HTTP handler.
func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /healthz", s.handleHealth)
	mux.HandleFunc("POST /v1/update/hook", s.handleUpdateHook)
	mux.HandleFunc("GET /v1/update/{file}", s.handleUpdateMirror)

	// Faz 0: network measurement endpoints used by cmd/tp-netprobe (ADR 0006).
	mux.HandleFunc("GET /v1/probe/hold", s.handleProbeHold)
	mux.HandleFunc("GET /v1/probe/ws", s.handleProbeWS)
	mux.HandleFunc("GET /v1/probe/blob/{name}", s.handleProbeBlob)

	// Faz 1: board API (signed requests, docs/SECURITY.md §3).
	mux.HandleFunc("POST /v1/board/enroll", s.handleEnroll)
	mux.Handle("POST /v1/board/invite", s.withBoardAuth(http.HandlerFunc(s.handleInvite)))
	mux.Handle("GET /v1/board/poll", s.withBoardAuth(http.HandlerFunc(s.handlePoll)))
	mux.Handle("POST /v1/board/events", s.withBoardAuth(http.HandlerFunc(s.handleEvents)))
	mux.Handle("POST /v1/board/report", s.withBoardAuth(http.HandlerFunc(s.handleBoardReport)))
	mux.Handle("POST /v1/board/pairing/decide", s.withBoardAuth(http.HandlerFunc(s.handlePairDecide)))
	mux.Handle("POST /v1/board/lease/end", s.withBoardAuth(http.HandlerFunc(s.handleBoardLeaseEnd)))
	mux.Handle("POST /v1/board/devices/forget", s.withBoardAuth(http.HandlerFunc(s.handleForgetDevices)))

	// Faz 1: phone API.
	mux.HandleFunc("POST /v1/pair/redeem", s.handlePairRedeem)
	mux.HandleFunc("GET /v1/pair/status/{pairingId}", s.handlePairStatus)
	mux.HandleFunc("GET /v1/controller/ws", s.handleControllerWS)

	if s.cfg.WebDir != "" {
		files := http.FileServer(http.Dir(s.cfg.WebDir))
		mux.HandleFunc("GET /", func(w http.ResponseWriter, r *http.Request) {
			if strings.HasPrefix(r.URL.Path, "/v1/") || r.URL.Path == "/healthz" {
				http.NotFound(w, r)
				return
			}
			cleaned := path.Clean("/" + r.URL.Path)
			target := filepath.Join(s.cfg.WebDir, strings.TrimPrefix(cleaned, "/"))
			if info, err := os.Stat(target); err == nil && !info.IsDir() {
				switch {
				case cleaned == "/index.html" || cleaned == "/manifest.webmanifest" || cleaned == "/sw.js":
					w.Header().Set("Cache-Control", "no-cache")
				case strings.HasPrefix(cleaned, "/assets/"):
					w.Header().Set("Cache-Control", "public, max-age=31536000, immutable")
				default:
					w.Header().Set("Cache-Control", "public, max-age=3600")
				}
				files.ServeHTTP(w, r)
				return
			}
			w.Header().Set("Cache-Control", "no-cache")
			http.ServeFile(w, r, filepath.Join(s.cfg.WebDir, "index.html"))
		})
	}

	return s.withRecover(mux)
}

func (s *Server) handleHealth(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{
		"ok":      true,
		"product": "tahtapilot",
		"version": version.Version,
		"time":    s.now().UTC().Format(time.RFC3339),
	})
}

func notImplemented(phase int) http.HandlerFunc {
	return func(w http.ResponseWriter, _ *http.Request) {
		writeJSON(w, http.StatusNotImplemented, map[string]any{
			"error": "not_implemented",
			"phase": phase,
		})
	}
}

func (s *Server) withRecover(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer func() {
			if rec := recover(); rec != nil {
				s.log.Error("panic in handler", "path", r.URL.Path, "panic", rec)
				writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			}
		}()
		next.ServeHTTP(w, r)
	})
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}
