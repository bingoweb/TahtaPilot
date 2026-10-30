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

func TestForgetDevices(t *testing.T) {
	for _, tc := range []struct {
		name    string
		status  int
		signed  bool
		wantErr error
	}{
		{"signed no content", http.StatusNoContent, true, nil},
		{"unsigned no content", http.StatusNoContent, false, ErrServerSignature},
		{"server error", http.StatusInternalServerError, false, ErrPollStatus},
	} {
		t.Run(tc.name, func(t *testing.T) {
			key, err := identity.Generate(time.Now())
			if err != nil {
				t.Fatal(err)
			}
			var requests atomic.Int32
			server := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
				requests.Add(1)
				if r.Method != http.MethodPost || r.URL.RequestURI() != "/v1/board/devices/forget" {
					t.Errorf("unexpected forget request: %s %s", r.Method, r.URL.RequestURI())
				}
				if r.Header.Get(reqsign.HeaderBoard) != "board-id" ||
					r.Header.Get(reqsign.HeaderTime) == "" || r.Header.Get(reqsign.HeaderSig) == "" ||
					r.ContentLength != 0 {
					t.Error("forget request was not signed and bodyless")
				}
				return tc.status, nil, tc.signed
			})
			defer server.Close()
			poll := newFakePoll(t, key, server)
			err = poll.ForgetDevices(context.Background())
			if !errors.Is(err, tc.wantErr) {
				t.Fatalf("ForgetDevices = %v, want %v", err, tc.wantErr)
			}
			if requests.Load() != 1 || poll.failures != 0 {
				t.Fatalf("requests=%d poll failures=%d", requests.Load(), poll.failures)
			}
		})
	}
}
