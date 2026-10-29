package board

import (
	"context"
	"errors"
	"net/http"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestEndLease(t *testing.T) {
	for _, tc := range []struct {
		name    string
		status  int
		signed  bool
		wantErr error
	}{
		{"signed no content", http.StatusNoContent, true, nil},
		{"unsigned no content", http.StatusNoContent, false, ErrServerSignature},
		{"service unavailable", http.StatusServiceUnavailable, false, ErrPollStatus},
	} {
		t.Run(tc.name, func(t *testing.T) {
			key, err := identity.Generate(time.Now())
			if err != nil {
				t.Fatal(err)
			}
			var requests atomic.Int32
			server := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
				requests.Add(1)
				if r.Method != http.MethodPost || r.URL.RequestURI() != "/v1/board/lease/end" {
					t.Errorf("unexpected path: %s %s", r.Method, r.URL.RequestURI())
				}
				if r.Header.Get(reqsign.HeaderBoard) != "board-id" ||
					r.Header.Get(reqsign.HeaderTime) == "" || r.Header.Get(reqsign.HeaderSig) == "" ||
					r.ContentLength != 0 {
					t.Error("lease release was not a signed empty POST")
				}
				return tc.status, nil, tc.signed
			})
			defer server.Close()
			poll := newFakePoll(t, key, server)
			err = poll.EndLease(context.Background())
			if !errors.Is(err, tc.wantErr) {
				t.Fatalf("EndLease = %v, want %v", err, tc.wantErr)
			}
			if requests.Load() != 1 || poll.failures != 0 {
				t.Fatalf("requests = %d, poll failures = %d", requests.Load(), poll.failures)
			}
		})
	}
}
