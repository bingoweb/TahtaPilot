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
	"crypto/sha256"
	"database/sql"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"strings"
	"sync"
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
	spool            *materialSpool
	fieldMu          sync.Mutex
	frameMu          sync.Mutex
	frameWindows     map[string]frameWindow
	fieldBufMu       sync.Mutex
	fieldBuf         []fieldEvent
	fieldDropped     int
	fieldFlushMu     sync.Mutex
	fieldPrunedAt    time.Time
	fieldWarnedAt    time.Time
	boardSeen        map[string]time.Time
	polls            map[string]int
	labWaiters       labWaiterHub
	labMem           labMemory
	labAuth          labAuthState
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
	spoolDir := cfg.SpoolDir
	if spoolDir == "" {
		spoolDir = filepath.Join(filepath.Dir(cfg.DBPath), "spool")
	}
	spool, err := newMaterialSpool(spoolDir, now)
	if err != nil {
		_ = db.Close()
		return nil, err
	}
	s := &Server{cfg: cfg, log: log, now: now, db: db, key: key, auth: boardAuthState{
		started: started,
		seen:    make(map[replayKey]time.Time), attempts: make(map[[32]byte]enrollWindow),
	}, boardSeen: make(map[string]time.Time), polls: make(map[string]int)}
	s.spool = spool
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
	mux.Handle("GET /v1/board/material/{materialId}", s.withBoardAuth(http.HandlerFunc(s.handleBoardMaterial)))
	mux.Handle("POST /v1/board/frame", s.withBoardAuthLimit(FrameMaxBytes, http.HandlerFunc(s.handleBoardFrame)))
	mux.HandleFunc("PUT /v1/transfer/{ticket}", s.handleUploadPut)

	// Remote board lab (ADR 0014): board side, then the developer API.
	mux.Handle("POST /v1/board/lab/result", s.withBoardAuth(http.HandlerFunc(s.handleLabResult)))
	mux.Handle("POST /v1/board/lab/shot", s.withBoardAuthLimit(labShotMaxBytes, http.HandlerFunc(s.handleLabShot)))
	mux.HandleFunc("GET /v1/lab/boards", s.labRoute("boards", s.handleLabBoards))
	mux.HandleFunc("GET /v1/lab/boards/{board}/devices", s.labRoute("devices", s.handleLabDevices))
	mux.HandleFunc("DELETE /v1/lab/boards/{board}/devices/{device}", s.labRoute("revoke", s.handleLabRevokeDevice))
	mux.HandleFunc("POST /v1/lab/boards/{board}/commands", s.labRoute("command", s.handleLabCommand))
	mux.HandleFunc("GET /v1/lab/commands/{id}", s.labRoute("result", s.handleLabCommandGet))
	mux.HandleFunc("GET /v1/lab/shots/{id}", s.labRoute("shot", s.handleLabShotGet))
	mux.HandleFunc("GET /v1/lab/boards/{board}/live", s.labRoute("live", s.handleLabLive))
	mux.HandleFunc("GET /v1/lab/boards/{board}/state", s.labRoute("state", s.handleLabState))
	mux.HandleFunc("GET /v1/lab/boards/{board}/field", s.labRoute("field", s.handleLabField))
	mux.HandleFunc("POST /v1/lab/boards/{board}/material", s.labRoute("material", s.handleLabMaterial))

	// Faz 1: phone API.
	mux.HandleFunc("POST /v1/pair/redeem", s.handlePairRedeem)
	mux.HandleFunc("POST /v1/pair/confirm", s.handlePairConfirm)
	mux.HandleFunc("GET /v1/pair/status/{pairingId}", s.handlePairStatus)
	mux.HandleFunc("GET /v1/controller/ws", s.handleControllerWS)
	mux.HandleFunc("POST /paylas", func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, "/", http.StatusSeeOther)
	})

	if s.cfg.WebDir != "" {
		files := http.FileServer(http.Dir(s.cfg.WebDir))
		serveLab := func(w http.ResponseWriter, r *http.Request) {
			if r.URL.Path != "/lab" && r.URL.Path != "/lab/" {
				http.NotFound(w, r)
				return
			}
			w.Header().Set("Cache-Control", "no-cache")
			setHTMLSecurityHeaders(w)
			http.ServeFile(w, r, filepath.Join(s.cfg.WebDir, "lab.html"))
		}
		mux.HandleFunc("GET /lab", serveLab)
		mux.HandleFunc("GET /lab/", serveLab)
		mux.HandleFunc("GET /", func(w http.ResponseWriter, r *http.Request) {
			if strings.HasPrefix(r.URL.Path, "/v1/") || r.URL.Path == "/healthz" {
				http.NotFound(w, r)
				return
			}
			cleaned := path.Clean("/" + r.URL.Path)
			if cleaned == "/lab.html" || strings.HasPrefix(cleaned, "/lab.html/") {
				http.NotFound(w, r)
				return
			}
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
				if strings.HasSuffix(cleaned, ".html") {
					setHTMLSecurityHeaders(w)
				}
				files.ServeHTTP(w, r)
				return
			}
			w.Header().Set("Cache-Control", "no-cache")
			setHTMLSecurityHeaders(w)
			http.ServeFile(w, r, filepath.Join(s.cfg.WebDir, "index.html"))
		})
	}

	return s.withRecover(withSecurityHeaders(mux))
}

func (s *Server) handleHealth(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{
		"ok":      true,
		"product": "tahtapilot",
		"version": version.Version,
		"time":    s.now().UTC().Format(time.RFC3339),
	})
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

func (s *Server) handleUploadPut(w http.ResponseWriter, r *http.Request) {
	ticket, err := s.spool.consumeTicket(r.PathValue("ticket"))
	if err != nil {
		if errors.Is(err, errUploadBusy) {
			writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "busy"})
		} else {
			writeJSON(w, http.StatusGone, map[string]string{"error": "ticket_gone"})
		}
		return
	}
	defer s.spool.release(ticket)
	if r.ContentLength != ticket.size {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
		return
	}
	path := filepath.Join(s.spool.dir, ticket.materialID+".part")
	file, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	defer os.Remove(path)
	defer file.Close()
	reader := http.MaxBytesReader(w, r.Body, ticket.size)
	defer reader.Close()
	head := make([]byte, 512)
	n, readErr := io.ReadFull(reader, head)
	if readErr != nil && readErr != io.EOF && readErr != io.ErrUnexpectedEOF {
		writeJSON(w, http.StatusUnprocessableEntity, map[string]string{"error": "checksum"})
		return
	}
	if !sniffOK(ticket.ext, head[:n]) {
		writeJSON(w, http.StatusUnsupportedMediaType, map[string]string{"error": "unsupported_type"})
		return
	}
	hash := sha256.New()
	dest := io.MultiWriter(file, hash)
	written, err := dest.Write(head[:n])
	if err != nil || written != n {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	copied, err := io.Copy(dest, reader)
	if err != nil || int64(n)+copied != ticket.size || hex.EncodeToString(hash.Sum(nil)) != ticket.sha256 {
		writeJSON(w, http.StatusUnprocessableEntity, map[string]string{"error": "checksum"})
		return
	}
	if err := file.Close(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	if err := s.spool.complete(ticket, path); err != nil {
		if errors.Is(err, errSpoolFull) {
			writeJSON(w, http.StatusInsufficientStorage, map[string]string{"error": "spool_full"})
		} else {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		}
		return
	}
	if err := s.enqueueIncoming(r.Context(), ticket.board, ticket); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return
	}
	writeJSON(w, http.StatusCreated, map[string]string{"materialId": ticket.materialID})
}

func (s *Server) handleBoardMaterial(w http.ResponseWriter, r *http.Request) {
	filePath, modtime, ok := s.spool.lookup(authenticatedBoard(r), r.PathValue("materialId"))
	if !ok {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	file, err := os.Open(filePath)
	if err != nil {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	defer file.Close()
	w.Header().Set("Content-Type", "application/octet-stream")
	w.Header().Set("Cache-Control", "no-store")
	http.ServeContent(w, r, filepath.Base(filePath), modtime, file)
}
