package server

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestSignedClockSkewAndBadSignature(t *testing.T) {
	s, id, board, now := authFixture(t)
	const uri = "/v1/board/poll?cursor=0&model=2"
	stale := now.Add(-300 * time.Second)
	w := pollSigned(t, s, id, board, stale, "GET", uri, nil)
	if w.Code != http.StatusUnauthorized {
		t.Fatalf("valid skew = %d: %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "GET", uri, stale, nil, w)
	var got protocol.ClockSkew
	if err := json.Unmarshal(w.Body.Bytes(), &got); err != nil ||
		got.Error != "clock_skew" || got.ServerTime != now.UnixMilli() {
		t.Fatalf("clock skew reply: %+v, %v", got, err)
	}
	request := httptest.NewRequest("GET", uri, nil)
	ts, _ := reqsign.Sign(id.Private, "GET", uri, stale, nil)
	request.Header.Set(reqsign.HeaderBoard, board)
	request.Header.Set(reqsign.HeaderTime, ts)
	request.Header.Set(reqsign.HeaderSig, "invalid")
	bad := httptest.NewRecorder()
	s.Handler().ServeHTTP(bad, request)
	if bad.Code != http.StatusUnauthorized || bad.Header().Get(protocol.HeaderServerSig) != "" {
		t.Fatalf("invalid signature: %d, headers=%v", bad.Code, bad.Header())
	}
}

func TestPollClockQueryIsOptInAndStrict(t *testing.T) {
	s, id, board, now := authFixture(t)
	s.cfg.PollHold = time.Millisecond
	for _, tc := range []struct {
		uri  string
		code int
		want bool
	}{
		{"/v1/board/poll?cursor=0&clock=1&model=2", http.StatusOK, true},
		{"/v1/board/poll?cursor=0&model=2", http.StatusOK, false},
		{"/v1/board/poll?cursor=0&clock=2&model=2", http.StatusBadRequest, false},
		{"/v1/board/poll?cursor=0&clock=1&clock=1&model=2", http.StatusBadRequest, false},
	} {
		w := pollSigned(t, s, id, board, *now, "GET", tc.uri, nil)
		if w.Code != tc.code {
			t.Fatalf("%s = %d: %s", tc.uri, w.Code, w.Body.String())
		}
		if tc.code != http.StatusOK {
			if w.Body.String() != "{\"error\":\"bad_cursor\"}\n" {
				t.Fatalf("bad clock query: %s", w.Body.String())
			}
			continue
		}
		verifyPollSigned(t, s, id, board, "GET", tc.uri, *now, nil, w)
		var body map[string]json.RawMessage
		if err := json.Unmarshal(w.Body.Bytes(), &body); err != nil {
			t.Fatal(err)
		}
		value, exists := body["serverTime"]
		if exists != tc.want {
			t.Fatalf("%s serverTime presence = %v, want %v", tc.uri, exists, tc.want)
		}
		if tc.want {
			var ms int64
			if err := json.Unmarshal(value, &ms); err != nil || ms != now.UnixMilli() {
				t.Fatalf("server time = %d, %v; want %d", ms, err, now.UnixMilli())
			}
		}
	}
}
