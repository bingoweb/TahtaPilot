package board

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestDecisionFrame(t *testing.T) {
	id := "Qm9hcmRQYWlyaW5nMDAwMQ"
	yes, no := true, false
	for _, tc := range []struct {
		name   string
		frame  Frame
		wantID string
		want   bool
		ok     bool
	}{
		{"accept", Frame{T: "decision", PairingID: id, Accept: &yes}, id, true, true},
		{"reject", Frame{T: "decision", PairingID: id, Accept: &no}, id, false, true},
		{"short id", Frame{T: "decision", PairingID: "short", Accept: &yes}, "", false, false},
		{"missing accept", Frame{T: "decision", PairingID: id}, "", false, false},
		{"wrong type", Frame{T: "out", PairingID: id, Accept: &yes}, "", false, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			gotID, gotAccept, ok := Decision(tc.frame)
			if ok != tc.ok || (ok && (gotID != tc.wantID || gotAccept != tc.want)) {
				t.Fatalf("Decision(%+v) = %q, %v, %v; want %q, %v, %v", tc.frame, gotID, gotAccept, ok, tc.wantID, tc.want, tc.ok)
			}
		})
	}
}

func TestDecidePairing(t *testing.T) {
	id := "Qm9hcmRQYWlyaW5nMDAwMQ"
	for _, tc := range []struct {
		name    string
		accept  bool
		code    int
		body    string
		signed  bool
		want    string
		wantErr error
	}{
		{"approved", true, http.StatusOK, `{"status":"approved"}`, true, "approved", nil},
		{"rejected", false, http.StatusOK, `{"status":"rejected"}`, true, "rejected", nil},
		{"contradictory signed decision", false, http.StatusOK, `{"status":"approved"}`, true, "", ErrPollStatus},
		{"unsigned decision", true, http.StatusOK, `{"status":"approved"}`, false, "", ErrServerSignature},
		{"expired", true, http.StatusConflict, `{"error":"expired"}`, false, "", ErrPairingClosed},
		{"not found", true, http.StatusNotFound, `{"error":"not_found"}`, false, "", ErrPairingClosed},
		{"server unavailable", true, http.StatusServiceUnavailable, "<html>unavailable</html>", false, "", ErrPollStatus},
	} {
		t.Run(tc.name, func(t *testing.T) {
			serverKey, err := identity.Generate(time.Now())
			if err != nil {
				t.Fatal(err)
			}
			var requests atomic.Int32
			server := fakeLongPollServer(t, serverKey, func(r *http.Request) (int, []byte, bool) {
				requests.Add(1)
				if r.Method != http.MethodPost || r.URL.RequestURI() != "/v1/board/pairing/decide" {
					t.Errorf("request %s %s", r.Method, r.URL.RequestURI())
				}
				if r.Header.Get("Content-Type") != "application/json" ||
					r.Header.Get(reqsign.HeaderBoard) != "board-id" ||
					r.Header.Get(reqsign.HeaderTime) == "" || r.Header.Get(reqsign.HeaderSig) == "" {
					t.Error("missing signed request headers")
				}
				var args struct {
					PairingID string `json:"pairingId"`
					Accept    bool   `json:"accept"`
				}
				if err := json.NewDecoder(r.Body).Decode(&args); err != nil || args.PairingID != id || args.Accept != tc.accept {
					t.Errorf("invalid decision request %+v: %v", args, err)
				}
				return tc.code, []byte(tc.body), tc.signed
			})
			defer server.Close()
			poll := newFakePoll(t, serverKey, server)
			got, err := poll.DecidePairing(context.Background(), id, tc.accept)
			if !errors.Is(err, tc.wantErr) || got != tc.want {
				t.Fatalf("DecidePairing() = %q, %v; want %q, %v", got, err, tc.want, tc.wantErr)
			}
			if requests.Load() != 1 {
				t.Fatalf("requests = %d, want 1", requests.Load())
			}
			if poll.failures != 0 {
				t.Fatalf("decision changed poll failures: %d", poll.failures)
			}
		})
	}
	t.Run("invalid id does not send", func(t *testing.T) {
		serverKey, err := identity.Generate(time.Now())
		if err != nil {
			t.Fatal(err)
		}
		var requests atomic.Int32
		server := fakeLongPollServer(t, serverKey, func(*http.Request) (int, []byte, bool) {
			requests.Add(1)
			return http.StatusOK, []byte(`{"status":"approved"}`), true
		})
		defer server.Close()
		poll := newFakePoll(t, serverKey, server)
		if _, err := poll.DecidePairing(context.Background(), "short", true); err == nil {
			t.Fatal("invalid pairing ID accepted")
		}
		if requests.Load() != 0 {
			t.Fatalf("invalid pairing ID caused %d requests", requests.Load())
		}
	})
}
