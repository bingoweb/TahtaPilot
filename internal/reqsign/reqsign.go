// Package reqsign implements the board request signature from
// docs/SECURITY.md §3. It is shared by the server (verify) and the board
// daemon (sign). TLS is NOT trusted on the MEB network (ADR 0006); this
// signature is what authenticates a board.
package reqsign

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"time"
)

const (
	HeaderBoard = "X-TP-Board"
	HeaderTime  = "X-TP-Time"
	HeaderSig   = "X-TP-Sig"

	// MaxSkew is the maximum accepted clock difference between board and server.
	MaxSkew = 180 * time.Second
)

var (
	ErrSkew      = errors.New("request time outside allowed skew")
	ErrSignature = errors.New("invalid request signature")
)

// Canonical builds the exact byte string that is signed.
//
//	METHOD "\n" PATH "\n" UNIX_SECONDS "\n" hex(sha256(body))
func Canonical(method, path string, unix int64, body []byte) []byte {
	sum := sha256.Sum256(body)
	var b strings.Builder
	b.WriteString(strings.ToUpper(method))
	b.WriteByte('\n')
	b.WriteString(path)
	b.WriteByte('\n')
	b.WriteString(strconv.FormatInt(unix, 10))
	b.WriteByte('\n')
	b.WriteString(hex.EncodeToString(sum[:]))
	return []byte(b.String())
}

// Sign returns the base64url (no padding) signature header value.
func Sign(priv ed25519.PrivateKey, method, path string, at time.Time, body []byte) (timeHeader, sigHeader string) {
	unix := at.Unix()
	sig := ed25519.Sign(priv, Canonical(method, path, unix, body))
	return strconv.FormatInt(unix, 10), base64.RawURLEncoding.EncodeToString(sig)
}

// Verify checks signature and skew. Replay protection (same board, time and
// signature seen twice) is the caller's job: see internal/server.
func Verify(pub ed25519.PublicKey, method, path, timeHeader, sigHeader string, body []byte, now time.Time) error {
	unix, err := VerifySignature(pub, method, path, timeHeader, sigHeader, body)
	if err != nil {
		return err
	}
	skew := now.Sub(time.Unix(unix, 0))
	if skew < -MaxSkew || skew > MaxSkew {
		return ErrSkew
	}
	return nil
}

// VerifySignature validates the request signature without checking the clock.
func VerifySignature(pub ed25519.PublicKey, method, path, timeHeader, sigHeader string, body []byte) (unix int64, err error) {
	unix, err = strconv.ParseInt(timeHeader, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("%w: bad time header", ErrSignature)
	}
	sig, err := base64.RawURLEncoding.DecodeString(sigHeader)
	if err != nil || len(sig) != ed25519.SignatureSize {
		return 0, ErrSignature
	}
	if !ed25519.Verify(pub, Canonical(method, path, unix, body), sig) {
		return 0, ErrSignature
	}
	return unix, nil
}
