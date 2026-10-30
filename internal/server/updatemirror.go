package server

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/update"
)

var mirrorPackageName = regexp.MustCompile(`^tahtapilot_([0-9]+\.[0-9]{3})_amd64\.deb$`)

type updateMirrorState struct {
	mu         sync.Mutex
	pkg        sync.Mutex
	manifest   []byte
	signature  []byte
	expires    time.Time
	generation int64
}

func (s *Server) handleUpdateMirror(w http.ResponseWriter, r *http.Request) {
	name := r.PathValue("file")
	isManifest := name == "manifest.json" || name == "manifest.json.sig"
	if !isManifest && !mirrorPackageName.MatchString(name) {
		http.NotFound(w, r)
		return
	}
	if !s.mirrorLimiter.allow(r, s.now()) {
		w.Header().Set("Retry-After", "60")
		writeJSON(w, http.StatusTooManyRequests, map[string]string{"error": "rate_limited"})
		return
	}
	w.Header().Set("Cache-Control", "no-store")
	if isManifest {
		raw, err := s.mirrorLatest(r.Context(), name)
		if err != nil {
			http.Error(w, "update unavailable", http.StatusBadGateway)
			return
		}
		if name == "manifest.json" {
			w.Header().Set("Content-Type", "application/json")
		} else {
			w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		}
		_, _ = w.Write(raw)
		return
	}
	file, err := s.mirrorPackage(r.Context(), name)
	if err != nil {
		http.Error(w, "update unavailable", http.StatusBadGateway)
		return
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil {
		http.Error(w, "update unavailable", http.StatusBadGateway)
		return
	}
	w.Header().Set("Content-Type", "application/vnd.debian.binary-package")
	http.ServeContent(w, r, name, info.ModTime(), file)
}

func (s *Server) mirrorClient() *http.Client {
	if s.mirrorHTTPClient != nil {
		return s.mirrorHTTPClient
	}
	return &http.Client{Timeout: 15 * time.Minute}
}

func (s *Server) mirrorURL(suffix string) string {
	return "https://github.com/" + s.cfg.UpdateRepo + "/releases/" + suffix
}

func (s *Server) mirrorGet(ctx context.Context, path string, maxBytes int64) ([]byte, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, s.mirrorURL(path), nil)
	if err != nil {
		return nil, err
	}
	resp, err := s.mirrorClient().Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("upstream HTTP %d", resp.StatusCode)
	}
	raw, err := io.ReadAll(io.LimitReader(resp.Body, maxBytes+1))
	if err != nil {
		return nil, err
	}
	if len(raw) == 0 || int64(len(raw)) > maxBytes {
		return nil, errors.New("upstream response size invalid")
	}
	return raw, nil
}

func (s *Server) mirrorLatest(ctx context.Context, name string) ([]byte, error) {
	state := &s.mirrorState
	state.mu.Lock()
	defer state.mu.Unlock()
	generation := s.updateSignal.Load()
	if generation != state.generation || !s.now().Before(state.expires) || len(state.manifest) == 0 {
		manifest, err := s.mirrorGet(ctx, "latest/download/manifest.json", update.MaxManifestBytes)
		if err != nil {
			return nil, err
		}
		signature, err := s.mirrorGet(ctx, "latest/download/manifest.json.sig", update.MaxSignatureBytes)
		if err != nil {
			return nil, err
		}
		state.manifest, state.signature = manifest, signature
		state.expires = s.now().Add(30 * time.Second)
		state.generation = generation
	}
	if name == "manifest.json.sig" {
		return state.signature, nil
	}
	return state.manifest, nil
}

func (s *Server) mirrorPackage(ctx context.Context, name string) (*os.File, error) {
	state := &s.mirrorState
	state.pkg.Lock()
	defer state.pkg.Unlock()

	dir := filepath.Join(filepath.Dir(s.cfg.DBPath), "update-cache")
	if err := os.MkdirAll(dir, 0700); err != nil {
		return nil, err
	}
	target := filepath.Join(dir, name)
	if cached, err := os.Open(target); err == nil {
		info, statErr := cached.Stat()
		if statErr == nil && info.Mode().IsRegular() && info.Size() > 0 && info.Size() <= update.MaxPackageBytes {
			return cached, nil
		}
		_ = cached.Close()
		_ = os.Remove(target)
	} else if !os.IsNotExist(err) {
		return nil, err
	}

	version := mirrorPackageName.FindStringSubmatch(name)[1]
	req, err := http.NewRequestWithContext(context.WithoutCancel(ctx), http.MethodGet, s.mirrorURL("download/v"+version+"/"+name), nil)
	if err != nil {
		return nil, err
	}
	resp, err := s.mirrorClient().Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("upstream HTTP %d", resp.StatusCode)
	}
	tmp, err := os.CreateTemp(dir, ".update-*.part")
	if err != nil {
		return nil, err
	}
	tmpName := tmp.Name()
	defer os.Remove(tmpName)
	size, writeErr := io.Copy(tmp, io.LimitReader(resp.Body, update.MaxPackageBytes+1))
	closeErr := tmp.Close()
	if writeErr != nil {
		return nil, writeErr
	}
	if closeErr != nil {
		return nil, closeErr
	}
	if size <= 0 || size > update.MaxPackageBytes {
		return nil, errors.New("upstream package size invalid")
	}
	if err := os.Rename(tmpName, target); err != nil {
		return nil, err
	}
	s.pruneMirrorPackages(dir)
	return os.Open(target)
}

func (s *Server) pruneMirrorPackages(dir string) {
	entries, err := os.ReadDir(dir)
	if err != nil {
		return
	}
	type packageFile struct {
		name string
		at   time.Time
	}
	var files []packageFile
	for _, entry := range entries {
		if entry.IsDir() || !mirrorPackageName.MatchString(entry.Name()) {
			continue
		}
		info, err := entry.Info()
		if err == nil && info.Mode().IsRegular() {
			files = append(files, packageFile{name: entry.Name(), at: info.ModTime()})
		}
	}
	sort.Slice(files, func(i, j int) bool {
		if files[i].at.Equal(files[j].at) {
			return strings.Compare(files[i].name, files[j].name) > 0
		}
		return files[i].at.After(files[j].at)
	})
	for _, entry := range files[min(len(files), 3):] {
		_ = os.Remove(filepath.Join(dir, entry.name))
	}
}
