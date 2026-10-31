package board

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"regexp"

	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

var ErrPairingClosed = errors.New("pairing no longer pending")

func validPairingID(id string) bool {
	ok, _ := regexp.MatchString(`^[A-Za-z0-9_-]{22}$`, id)
	return ok
}

// Decision reads only a complete, board-originated decision frame.
func Decision(f Frame) (pairingID string, accept bool, ok bool) {
	if f.T != "decision" || !validPairingID(f.PairingID) || f.Accept == nil {
		return "", false, false
	}
	return f.PairingID, *f.Accept, true
}

// DecidePairing forwards a physical board decision using a signed HTTP request.
func (l *LongPoll) DecidePairing(ctx context.Context, pairingID string, accept bool) (string, error) {
	if !validPairingID(pairingID) {
		return "", fmt.Errorf("%w: invalid pairing ID", ErrPollStatus)
	}
	body, err := json.Marshal(struct {
		PairingID string `json:"pairingId"`
		Accept    bool   `json:"accept"`
	}{PairingID: pairingID, Accept: accept})
	if err != nil {
		return "", err
	}
	u, err := l.endpoint(ctx)
	if err != nil {
		return "", err
	}
	const path = "/v1/board/pairing/decide"
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return "", err
	}
	req, err := http.NewRequestWithContext(ctx, "POST", target, bytes.NewReader(body))
	if err != nil {
		return "", err
	}
	t, err := l.signTime(ctx, "POST", path)
	if err != nil {
		return "", err
	}
	when, sig := reqsign.Sign(l.Identity.Private, "POST", path, t, body)
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return "", err
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusNotFound || res.StatusCode == http.StatusConflict {
		return "", ErrPairingClosed
	}
	if res.StatusCode != http.StatusOK {
		return "", fmt.Errorf("%w (HTTP %d)", ErrPollStatus, res.StatusCode)
	}
	data, err := io.ReadAll(io.LimitReader(res.Body, 1025))
	if err != nil || len(data) > 1024 {
		return "", fmt.Errorf("%w: decision body", ErrPollStatus)
	}
	if err := l.verifySignature(res, "POST", path, when, sig, data); err != nil {
		return "", err
	}
	var out struct {
		Status string `json:"status"`
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	// A signed response must contain exactly one status object.
	if err := dec.Decode(&out); err != nil || (out.Status != "approved" && out.Status != "rejected") ||
		(out.Status == "approved") != accept {
		return "", fmt.Errorf("%w: decision body", ErrPollStatus)
	}
	if dec.Decode(new(any)) != io.EOF {
		return "", fmt.Errorf("%w: decision body", ErrPollStatus)
	}
	return out.Status, nil
}
