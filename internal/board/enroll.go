package board

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"mime"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/config"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// Enroll resumes a completed enrollment or persists the board identity before
// contacting the server. Only a durable server receipt counts as success.
func Enroll(ctx context.Context, cfg config.Board, endpoints *EndpointSelector) (protocol.EnrollmentResponse, error) {
	if err := ctx.Err(); err != nil {
		return protocol.EnrollmentResponse{}, err
	}
	path := filepath.Join(cfg.StateDir, "server_key.json")
	idPath := filepath.Join(cfg.StateDir, "identity.json")
	stored, err := readEnrollment(path)
	if err == nil {
		id, err := identity.Load(idPath)
		if err != nil {
			return protocol.EnrollmentResponse{}, fmt.Errorf("load enrolled board identity: %w", err)
		}
		if err := matchEnrollment(stored, id.Public); err != nil {
			return protocol.EnrollmentResponse{}, err
		}
		return stored, nil
	}
	if !errors.Is(err, os.ErrNotExist) {
		return protocol.EnrollmentResponse{}, err
	}
	id, _, err := identity.LoadOrCreate(idPath, time.Now())
	if err != nil {
		return protocol.EnrollmentResponse{}, err
	}
	value := protocol.EnrollmentRequest{ActivationCode: cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: cfg.BoardName}
	body, err := json.Marshal(value)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("encode enrollment: %w", err)
	}
	if _, err := protocol.DecodeEnrollmentRequest(body); err != nil || strings.TrimSpace(cfg.BoardName) == "" {
		return protocol.EnrollmentResponse{}, fmt.Errorf("invalid board enrollment configuration")
	}
	if endpoints == nil {
		return protocol.EnrollmentResponse{}, ErrNoEndpoint
	}
	requestCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	u := endpoints.Current()
	if u == nil {
		u, err = endpoints.Select(requestCtx)
		if err != nil {
			return protocol.EnrollmentResponse{}, err
		}
	}
	target, err := endpointRequestURL(u, "/v1/board/enroll")
	if err != nil {
		return protocol.EnrollmentResponse{}, err
	}
	req, err := http.NewRequestWithContext(requestCtx, "POST", target, bytes.NewReader(body))
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("create enrollment request: %w", err)
	}
	req.Header.Set("Content-Type", "application/json")
	res, err := endpoints.client.Do(req)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("enrollment request: %w", err)
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusOK {
		// Do not include a response body: an upstream may echo the activation code.
		return protocol.EnrollmentResponse{}, fmt.Errorf("enrollment HTTP status %d", res.StatusCode)
	}
	media, _, err := mime.ParseMediaType(res.Header.Get("Content-Type"))
	if err != nil || media != "application/json" {
		return protocol.EnrollmentResponse{}, fmt.Errorf("enrollment response is not JSON")
	}
	data, err := io.ReadAll(io.LimitReader(res.Body, protocol.MaxEnrollmentBytes+1))
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("read enrollment response: %w", err)
	}
	reply, err := protocol.DecodeEnrollmentResponse(data)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("invalid enrollment response: %w", err)
	}
	if err := matchEnrollment(reply, id.Public); err != nil {
		return protocol.EnrollmentResponse{}, err
	}
	data, err = json.Marshal(reply)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("encode server receipt: %w", err)
	}
	if err := identity.WriteFileAtomic(path, data, 0600); err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("persist server receipt: %w", err)
	}
	return reply, nil
}

func matchEnrollment(reply protocol.EnrollmentResponse, pub ed25519.PublicKey) error {
	sum := sha256.Sum256(pub)
	if reply.BoardID != hex.EncodeToString(sum[:]) {
		return fmt.Errorf("enrollment belongs to another board identity")
	}
	return nil
}

func readEnrollment(path string) (protocol.EnrollmentResponse, error) {
	info, err := os.Lstat(path)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("stat server receipt: %w", err)
	}
	if !info.Mode().IsRegular() {
		return protocol.EnrollmentResponse{}, fmt.Errorf("server receipt must be a regular file")
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0600 {
		return protocol.EnrollmentResponse{}, fmt.Errorf("server receipt permissions must be 0600")
	}
	file, err := os.Open(path)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("open server receipt: %w", err)
	}
	defer file.Close()
	data, err := io.ReadAll(io.LimitReader(file, protocol.MaxEnrollmentBytes+1))
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("read server receipt: %w", err)
	}
	value, err := protocol.DecodeEnrollmentResponse(data)
	if err != nil {
		return protocol.EnrollmentResponse{}, fmt.Errorf("invalid server receipt: %w", err)
	}
	return value, nil
}
