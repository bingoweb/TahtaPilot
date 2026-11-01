package board

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

// ForgetDevices sends a signed, bodyless request to revoke this board's phones.
func (l *LongPoll) ForgetDevices(ctx context.Context) error {
	u, err := l.endpoint(ctx)
	if err != nil {
		return err
	}
	const path = "/v1/board/devices/forget"
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return err
	}
	uri := withNonce(path)
	req, err := http.NewRequestWithContext(ctx, "POST", target+strings.TrimPrefix(uri, path), nil)
	if err != nil {
		return err
	}
	t := l.now()
	when, sig := reqsign.Sign(l.Identity.Private, "POST", uri, t, nil)
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return err
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusNoContent {
		return fmt.Errorf("%w (HTTP %d)", ErrPollStatus, res.StatusCode)
	}
	body, err := io.ReadAll(io.LimitReader(res.Body, 1))
	if err != nil || len(body) != 0 {
		return fmt.Errorf("%w: forget devices body", ErrPollStatus)
	}
	if err := l.verifySignature(res, "POST", uri, when, sig, nil); err != nil {
		return err
	}
	return nil
}
