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

// Report delivers a self-test report through board authentication and verifies
// the D6-signed 204 response before the caller persists the completed version.
func (l *LongPoll) Report(ctx context.Context, result selftestReport) error {
	body, err := json.Marshal(result)
	if err != nil {
		return err
	}
	if len(body) > 16*1024 {
		return fmt.Errorf("selftest report exceeds limit")
	}
	u, err := l.endpoint(ctx)
	if err != nil {
		return err
	}
	const path = "/v1/board/report"
	target, err := endpointRequestURL(u, path)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	uri := withNonce(path)
	req, err := http.NewRequestWithContext(ctx, "POST", target+strings.TrimPrefix(uri, path), bytes.NewReader(body))
	if err != nil {
		return l.failed(ctx, u, err)
	}
	t := l.now()
	when, sig := reqsign.Sign(l.Identity.Private, "POST", uri, t, body)
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusNoContent {
		return l.failed(ctx, u, &statusError{code: res.StatusCode, text: fmt.Sprintf("selftest report HTTP %d", res.StatusCode)})
	}
	raw, err := io.ReadAll(io.LimitReader(res.Body, 1))
	if err != nil || len(raw) != 0 {
		return l.failed(ctx, u, fmt.Errorf("selftest report %w", errResponseBody))
	}
	if err := l.verifySignature(res, "POST", uri, when, sig, nil); err != nil {
		return l.failed(ctx, u, err)
	}
	l.succeeded()
	return nil
}
