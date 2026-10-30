package board

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestInvite(t *testing.T) {
	token := "Qm9hcmRQYWlyaW5nMDAwMQ"
	goodURL := "https://tahtapilot.example/e/" + token
	other := "ABCDEFGHIJKLMNOPQRSTUV"
	cases := []struct {
		name    string
		code    int
		body    map[string]any
		signed  bool
		wantErr error
	}{
		{"signed valid", http.StatusOK, map[string]any{"invite": token, "url": goodURL, "expiresAt": int64(1761900000)}, true, nil},
		{"unsigned", http.StatusOK, map[string]any{"invite": token, "url": goodURL, "expiresAt": int64(1761900000)}, false, ErrServerSignature},
		{"insecure URL", http.StatusOK, map[string]any{"invite": token, "url": "http://tahtapilot.example/e/" + token, "expiresAt": int64(1761900000)}, true, ErrPollStatus},
		{"mismatched token", http.StatusOK, map[string]any{"invite": token, "url": "https://tahtapilot.example/e/" + other, "expiresAt": int64(1761900000)}, true, ErrPollStatus},
		{"bad token", http.StatusOK, map[string]any{"invite": "short", "url": goodURL, "expiresAt": int64(1761900000)}, true, ErrPollStatus},
		{"extra field", http.StatusOK, map[string]any{"invite": token, "url": goodURL, "expiresAt": int64(1761900000), "extra": 1}, true, ErrPollStatus},
		{"unauthorized", http.StatusUnauthorized, map[string]any{"error": "unauthorized"}, false, ErrPollStatus},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			key, err := identity.Generate(time.Now())
			if err != nil {
				t.Fatal(err)
			}
			var requests atomic.Int32
			server := fakeLongPollServer(t, key, func(r *http.Request) (int, []byte, bool) {
				requests.Add(1)
				if r.Method != http.MethodPost || r.URL.RequestURI() != "/v1/board/invite" {
					t.Errorf("unexpected request %s %s", r.Method, r.URL.RequestURI())
				}
				b, readErr := io.ReadAll(io.LimitReader(r.Body, 2))
				if readErr != nil || len(b) != 0 || r.ContentLength != 0 ||
					r.Header.Get(reqsign.HeaderBoard) != "board-id" ||
					r.Header.Get(reqsign.HeaderTime) == "" ||
					r.Header.Get(reqsign.HeaderSig) == "" {
					t.Error("invite must be a signed bodiless POST")
				}
				body, marshalErr := json.Marshal(tc.body)
				if marshalErr != nil {
					t.Fatal(marshalErr)
				}
				return tc.code, body, tc.signed
			})
			defer server.Close()
			poll := newFakePoll(t, key, server)
			got, err := poll.Invite(context.Background())
			if !errors.Is(err, tc.wantErr) {
				t.Fatalf("Invite() error=%v, want %v", err, tc.wantErr)
			}
			if tc.wantErr == nil && (got.URL != goodURL || got.ExpiresAt != int64(1761900000)) {
				t.Fatalf("Invite() = %+v", got)
			}
			if requests.Load() != 1 || poll.failures != 0 {
				t.Fatalf("invite requests=%d, poll failures=%d", requests.Load(), poll.failures)
			}
		})
	}
}
