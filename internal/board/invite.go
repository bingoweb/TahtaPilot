package board

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

type Invite struct {
	URL       string
	ExpiresAt int64
}

// Invite obtains one signed single-use pairing URL from the board's server.
func (l *LongPoll) Invite(ctx context.Context) (Invite, error) {
	u, err := l.endpoint(ctx)
	if err != nil {
		return Invite{}, err
	}
	const path = "/v1/board/invite"
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return Invite{}, err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, target, nil)
	if err != nil {
		return Invite{}, err
	}
	t, err := l.signTime(ctx, http.MethodPost, path)
	if err != nil {
		return Invite{}, err
	}
	when, sig := reqsign.Sign(l.Identity.Private, http.MethodPost, path, t, nil)
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return Invite{}, err
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusOK {
		return Invite{}, fmt.Errorf("%w (HTTP %d)", ErrPollStatus, res.StatusCode)
	}
	body, err := io.ReadAll(io.LimitReader(res.Body, 1025))
	if err != nil || len(body) > 1024 {
		return Invite{}, fmt.Errorf("%w: invite body", ErrPollStatus)
	}
	if err := l.verifySignature(res, http.MethodPost, path, when, sig, body); err != nil {
		return Invite{}, err
	}
	var decoded struct {
		Invite    string `json:"invite"`
		URL       string `json:"url"`
		ExpiresAt int64  `json:"expiresAt"`
	}
	dec := json.NewDecoder(bytes.NewReader(body))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&decoded); err != nil || dec.Decode(new(any)) != io.EOF ||
		!validPairingID(decoded.Invite) || decoded.ExpiresAt <= 0 ||
		!strings.HasPrefix(decoded.URL, "https://") ||
		!strings.HasSuffix(decoded.URL, "/e/"+decoded.Invite) {
		return Invite{}, fmt.Errorf("%w: invite body", ErrPollStatus)
	}
	return Invite{URL: decoded.URL, ExpiresAt: decoded.ExpiresAt}, nil
}
