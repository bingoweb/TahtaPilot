package server

import (
	"encoding/binary"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestReplayCacheFailsClosedUntilExpiry(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, *now))
	if w.Code != 400 {
		t.Fatal("initial authenticated request failed")
	}
	for i := range s.replayCapacity() - 1 {
		key := replayKey{board: "fixture", unix: now.Unix()}
		binary.LittleEndian.PutUint64(key.signature[:], uint64(i))
		if accepted, full := s.rememberRequest(key, *now); !accepted || full {
			t.Fatal("replay cache filled before its capacity")
		}
	}
	r := signed(id, board, *now)
	r.URL.RawQuery = "new=1"
	ts, sig := reqsign.Sign(id.Private, r.Method, r.URL.RequestURI(), *now, []byte(`{"items":[]}`))
	r.Header.Set(reqsign.HeaderTime, ts)
	r.Header.Set(reqsign.HeaderSig, sig)
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != 503 {
		t.Fatal("full replay cache did not fail closed")
	}
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, *now))
	if w.Code != 401 {
		t.Fatal("full cache evicted an unexpired signature")
	}
	*now = now.Add(6*time.Minute + time.Second)
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, *now))
	if w.Code != 400 || len(s.auth.seen) != 1 {
		t.Fatal("expired replay entries did not clear")
	}
}

func TestMissingCloudflareHeaderSharesRateBucket(t *testing.T) {
	t.Parallel()
	s, _, _, _ := authFixture(t)
	for i := range 6 {
		r := httptest.NewRequest("POST", "/v1/board/enroll", strings.NewReader("{}"))
		r.Header.Set("Content-Type", "application/json")
		r.Header.Set("X-Forwarded-For", strings.Repeat("x", i+1))
		r.RemoteAddr = strings.Repeat("x", i+1)
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, r)
		want := 400
		if i == 5 {
			want = 429
		}
		if w.Code != want {
			t.Fatalf("missing CF header attempt %d=%d; want %d", i, w.Code, want)
		}
	}
}
