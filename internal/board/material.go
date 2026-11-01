package board

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

const (
	materialMaxSize      int64 = 94371840
	vaultMaxBytes        int64 = 2 * 1024 * 1024 * 1024
	vaultRetention             = 7 * 24 * time.Hour
	materialMaxAttempts        = 6
	materialShellRetries       = 30
	materialQueueSize          = 8
)

var (
	materialIDPattern      = regexp.MustCompile(`^[A-Za-z0-9_-]{22}$`)
	materialHashPattern    = regexp.MustCompile(`^[0-9a-f]{64}$`)
	errMaterialDownload    = errors.New("material download failed")
	errMaterialChecksum    = errors.New("material checksum mismatch")
	errMaterialConvert     = errors.New("material conversion failed")
	errMaterialUnsupported = errors.New("material extension unsupported")
)

var sweepVaultFunc = sweepVault

type materialNotice struct {
	MaterialID string `json:"materialId"`
	Ext        string `json:"ext"`
	Size       int64  `json:"size"`
	SHA256     string `json:"sha256"`
}

type materialQueue struct {
	vault         string
	transport     *LongPoll
	shell         shell
	log           *slog.Logger
	sleep         func(context.Context, time.Duration) bool
	onLocalIntent func(string, bool)
	pending       chan materialNotice
}

func materialMedia(ext string) (media, finalExt string, ok bool) {
	switch ext {
	case "pdf":
		return "pdf", "pdf", true
	case "docx", "doc", "odt", "rtf", "txt", "pptx", "ppt", "ppsx", "odp", "xlsx", "xls", "ods":
		return "pdf", "pdf", true
	case "jpg", "png", "webp", "gif":
		return "image", ext, true
	case "mp4", "webm", "mov":
		return "video", ext, true
	case "mp3", "m4a", "wav", "ogg":
		return "audio", ext, true
	}
	return "", "", false
}

func validMaterial(n materialNotice) bool {
	return materialIDPattern.MatchString(n.MaterialID) && n.Size > 0 && n.Size <= materialMaxSize &&
		materialHashPattern.MatchString(n.SHA256)
}

func (m *materialQueue) enqueue(ctx context.Context, n materialNotice) {
	select {
	case m.pending <- n:
	default:
		go func() { _ = m.notify(ctx, n.MaterialID, "failed", "download", "") }()
	}
}

func (m *materialQueue) run(ctx context.Context) {
	for {
		select {
		case <-ctx.Done():
			return
		case n := <-m.pending:
			if err := m.process(ctx, n); err != nil && ctx.Err() == nil {
				if m.log != nil {
					m.log.Warn("material processing failed")
				}
			}
		}
	}
}

func newIntentID() (string, error) {
	var value [16]byte
	if _, err := rand.Read(value[:]); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(value[:]), nil
}

func (m *materialQueue) notify(ctx context.Context, materialID, status, reason, media string) error {
	id, err := newIntentID()
	if err != nil {
		return err
	}
	args := map[string]any{"materialId": materialID, "status": status}
	if reason != "" {
		args["reason"] = reason
	}
	if media != "" {
		args["media"] = media
	}
	rawArgs, err := json.Marshal(args)
	if err != nil {
		return err
	}
	rev := int64(0)
	raw, err := json.Marshal(protocol.Envelope{
		V: protocol.Version, Kind: protocol.KindIntent, ID: id, BaseRev: &rev,
		Type: "system.material", Args: rawArgs,
	})
	if err != nil {
		return err
	}
	if m.onLocalIntent != nil {
		m.onLocalIntent(id, true)
	}
	sleep := m.sleep
	if sleep == nil {
		sleep = linkSleep
	}
	for attempt := 0; attempt <= materialShellRetries && ctx.Err() == nil; attempt++ {
		err := m.shell.ForwardIntent("system", raw)
		if err == nil {
			return nil
		}
		if !errors.Is(err, ErrShellOffline) || attempt == materialShellRetries {
			if m.onLocalIntent != nil {
				m.onLocalIntent(id, false)
			}
			return err
		}
		if !sleep(ctx, 2*time.Second) {
			if m.onLocalIntent != nil {
				m.onLocalIntent(id, false)
			}
			return ctx.Err()
		}
	}
	if m.onLocalIntent != nil {
		m.onLocalIntent(id, false)
	}
	return ctx.Err()
}

func (m *materialQueue) process(ctx context.Context, n materialNotice) error {
	if !materialIDPattern.MatchString(n.MaterialID) {
		return errMaterialUnsupported
	}
	media, finalExt, supported := materialMedia(n.Ext)
	if !supported {
		_ = m.notify(ctx, n.MaterialID, "failed", "unsupported", "")
		return errMaterialUnsupported
	}
	if !validMaterial(n) {
		_ = m.notify(ctx, n.MaterialID, "failed", "checksum", "")
		return errMaterialChecksum
	}
	if err := os.MkdirAll(m.vault, 0o755); err != nil {
		_ = m.notify(ctx, n.MaterialID, "failed", "download", "")
		return err
	}
	if err := os.Chmod(m.vault, 0o755); err != nil {
		return err
	}
	finalPath := filepath.Join(m.vault, n.MaterialID+"."+finalExt)
	info, statErr := os.Stat(finalPath)
	already := statErr == nil && info.Mode().IsRegular()
	if !already {
		_ = m.notify(ctx, n.MaterialID, "downloading", "", "")
		sourcePath, err := m.download(ctx, n)
		if err != nil {
			reason := "download"
			if errors.Is(err, errMaterialChecksum) {
				reason = "checksum"
			}
			_ = m.notify(ctx, n.MaterialID, "failed", reason, "")
			return err
		}
		if finalExt == "pdf" && n.Ext != "pdf" {
			_ = m.notify(ctx, n.MaterialID, "converting", "", "")
			if _, err := convertToPDF(ctx, sourcePath, m.vault); err != nil {
				_ = m.notify(ctx, n.MaterialID, "failed", "convert", "")
				return fmt.Errorf("%w: %v", errMaterialConvert, err)
			}
			if err := os.Chmod(finalPath, 0o644); err != nil {
				_ = m.notify(ctx, n.MaterialID, "failed", "convert", "")
				return err
			}
			if err := os.Remove(sourcePath); err != nil {
				if m.log != nil {
					m.log.Warn("material source cleanup failed")
				}
			}
		}
		if err := sweepVaultFunc(m.vault, time.Now()); err != nil {
			if m.log != nil {
				m.log.Warn("vault sweep failed")
			}
		}
	}
	return m.notify(ctx, n.MaterialID, "ready", "", media)
}

func (m *materialQueue) download(ctx context.Context, n materialNotice) (string, error) {
	partDir := filepath.Join(m.vault, ".part")
	if err := os.MkdirAll(partDir, 0o700); err != nil {
		return "", err
	}
	part := filepath.Join(partDir, n.MaterialID)
	final := filepath.Join(m.vault, n.MaterialID+"."+n.Ext)
	sleep := m.sleep
	if sleep == nil {
		sleep = linkSleep
	}
	for attempt := 0; attempt < materialMaxAttempts && ctx.Err() == nil; attempt++ {
		info, err := os.Stat(part)
		offset := int64(0)
		if err == nil {
			offset = info.Size()
		} else if !errors.Is(err, os.ErrNotExist) {
			return "", err
		}
		if offset > n.Size {
			_ = os.Remove(part)
			return "", errMaterialChecksum
		}
		if offset < n.Size {
			err = m.receiveMaterial(ctx, n, part, offset)
			if errors.Is(err, errMaterialDownload) || errors.Is(err, errMaterialChecksum) {
				_ = os.Remove(part)
				return "", err
			}
			if err != nil && attempt < materialMaxAttempts-1 {
				if !sleep(ctx, PollRetryDelay(attempt, 0.5)) {
					return "", ctx.Err()
				}
				continue
			}
			if err != nil {
				return "", errMaterialDownload
			}
		}
		info, err = os.Stat(part)
		if err != nil {
			return "", err
		}
		if info.Size() < n.Size {
			if attempt < materialMaxAttempts-1 && sleep(ctx, PollRetryDelay(attempt, 0.5)) {
				continue
			}
			return "", errMaterialDownload
		}
		if info.Size() != n.Size {
			_ = os.Remove(part)
			return "", errMaterialChecksum
		}
		f, err := os.Open(part)
		if err != nil {
			return "", err
		}
		hasher := sha256.New()
		_, hashErr := io.Copy(hasher, f)
		_ = f.Close()
		if hashErr != nil || hex.EncodeToString(hasher.Sum(nil)) != n.SHA256 {
			_ = os.Remove(part)
			return "", errMaterialChecksum
		}
		if err := os.Chmod(part, 0o644); err != nil {
			return "", err
		}
		if err := os.Rename(part, final); err != nil {
			return "", err
		}
		return final, nil
	}
	return "", errMaterialDownload
}

func (m *materialQueue) receiveMaterial(ctx context.Context, n materialNotice, part string, offset int64) error {
	l := m.transport
	u, err := l.endpoint(ctx)
	if err != nil {
		return err
	}
	path := "/v1/board/material/" + n.MaterialID
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return errMaterialDownload
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return err
	}
	t, err := l.signTime(ctx, "GET", path)
	if err != nil {
		return err
	}
	when, sig := reqsign.Sign(l.Identity.Private, "GET", path, t, nil)
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	if offset > 0 {
		req.Header.Set("Range", "bytes="+strconv.FormatInt(offset, 10)+"-")
	}
	client := l.httpClient()
	client.Timeout = 0
	res, err := client.Do(req)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusNotFound || res.StatusCode < 200 || res.StatusCode >= 300 && res.StatusCode < 500 {
		return errMaterialDownload
	}
	if res.StatusCode >= 500 {
		return l.failed(ctx, u, fmt.Errorf("temporary download HTTP %d", res.StatusCode))
	}
	if res.StatusCode != http.StatusOK && res.StatusCode != http.StatusPartialContent {
		return errMaterialDownload
	}
	if res.StatusCode == http.StatusPartialContent {
		prefix := "bytes " + strconv.FormatInt(offset, 10) + "-"
		if !strings.HasPrefix(res.Header.Get("Content-Range"), prefix) {
			return errMaterialDownload
		}
	} else {
		offset = 0
	}
	flags := os.O_CREATE | os.O_WRONLY
	if offset == 0 {
		flags |= os.O_TRUNC
	} else {
		flags |= os.O_APPEND
	}
	f, err := os.OpenFile(part, flags, 0o600)
	if err != nil {
		return err
	}
	written, copyErr := io.Copy(f, io.LimitReader(res.Body, n.Size-offset+1))
	closeErr := f.Close()
	if copyErr != nil {
		return l.failed(ctx, u, copyErr)
	}
	if closeErr != nil {
		return closeErr
	}
	if offset+written != n.Size {
		return errMaterialChecksum
	}
	l.succeeded()
	return nil
}

func sweepVault(dir string, now time.Time) error {
	files, err := os.ReadDir(dir)
	if err != nil {
		return err
	}
	type entry struct {
		path string
		size int64
		mod  time.Time
	}
	var ordered []entry
	var total int64
	for _, file := range files {
		if !file.Type().IsRegular() {
			continue
		}
		info, err := file.Info()
		if err != nil {
			return err
		}
		path := filepath.Join(dir, file.Name())
		if now.Sub(info.ModTime()) > vaultRetention {
			if err := os.Remove(path); err != nil {
				return err
			}
			continue
		}
		total += info.Size()
		ordered = append(ordered, entry{path: path, size: info.Size(), mod: info.ModTime()})
	}
	sort.Slice(ordered, func(i, j int) bool { return ordered[i].mod.Before(ordered[j].mod) })
	for _, file := range ordered {
		if total <= vaultMaxBytes {
			break
		}
		if err := os.Remove(file.path); err != nil {
			return err
		}
		total -= file.size
	}
	return nil
}
