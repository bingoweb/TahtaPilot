package server

import (
	"bytes"
	"database/sql"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func TestEnrollmentRejectsMalformedInput(t *testing.T) {
	t.Parallel()
	for _, tt := range []struct {
		name, body, media string
		want              int
	}{
		{"malformed JSON", "{", "application/json", 400},
		{"missing fields", "{}", "application/json", 400},
		{"null", "null", "application/json", 400},
		{"oversized", strings.Repeat(" ", protocol.MaxEnrollmentBytes+1), "application/json", 413},
		{"wrong media", "{}", "text/plain", 415},
		{"missing media", "{}", "", 415},
	} {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			s, _, _, _ := authFixture(t)
			r := httptest.NewRequest("POST", "/v1/board/enroll", strings.NewReader(tt.body))
			r.Header.Set("Content-Type", tt.media)
			r.Header.Set("CF-Connecting-IP", "203.0.113.20")
			w := httptest.NewRecorder()
			s.Handler().ServeHTTP(w, r)
			if w.Code != tt.want {
				t.Fatalf("status=%d; want %d", w.Code, tt.want)
			}
		})
	}
}

func TestEnrollmentWorksOverHTTP(t *testing.T) {
	t.Parallel()
	s, id, board, _ := authFixture(t)
	ts := httptest.NewServer(s.Handler())
	defer ts.Close()
	body, err := json.Marshal(protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"})
	if err != nil {
		t.Fatal(err)
	}
	r, err := http.NewRequest("POST", ts.URL+"/v1/board/enroll", bytes.NewReader(body))
	if err != nil {
		t.Fatal(err)
	}
	r.Header.Set("Content-Type", "application/json")
	r.Header.Set("CF-Connecting-IP", "203.0.113.30")
	client := &http.Client{Timeout: 5 * time.Second}
	res, err := client.Do(r)
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	data, err := io.ReadAll(res.Body)
	if err != nil {
		t.Fatal(err)
	}
	reply, err := protocol.DecodeEnrollmentResponse(data)
	if res.StatusCode != 200 || err != nil || reply.BoardID != board {
		t.Fatalf("HTTP enrollment: status=%d, error=%v", res.StatusCode, err)
	}
}

func TestInvalidRequestDoesNotConsumeSignatureOrTouchLastSeen(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	r := signed(id, board, *now)
	r.Body = io.NopCloser(strings.NewReader("tampered"))
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != 401 {
		t.Fatal("invalid signature accepted")
	}
	var seen sql.NullInt64
	if err := s.db.QueryRow("SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&seen); err != nil {
		t.Fatal(err)
	}
	if seen.Valid {
		t.Fatal("invalid request changed last_seen_at")
	}
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signed(id, board, *now))
	if w.Code != 400 {
		t.Fatal("invalid request consumed the valid signature")
	}
	if err := s.db.QueryRow("SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&seen); err != nil {
		t.Fatal(err)
	}
	if !seen.Valid || seen.Int64 != now.Unix() {
		t.Fatal("authenticated request did not update last_seen_at")
	}
}

func TestSignedQueryAndBodyLimit(t *testing.T) {
	t.Parallel()
	s, id, board, now := authFixture(t)
	r := signed(id, board, *now)
	r.Method = "POST"
	r.URL.Path = "/v1/board/invite"
	r.URL.RawQuery = "cursor=7"
	r.Body = http.NoBody
	ts, sig := reqsign.Sign(id.Private, r.Method, r.URL.RequestURI(), *now, nil)
	r.Header.Set(reqsign.HeaderTime, ts)
	r.Header.Set(reqsign.HeaderSig, sig)
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != 200 {
		t.Fatal("correctly signed query rejected")
	}
	r = signed(id, board, *now)
	r.Body = io.NopCloser(strings.NewReader(strings.Repeat("x", 64*1024+1)))
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, r)
	if w.Code != 413 {
		t.Fatal("oversized signed request was not bounded")
	}
}

func TestRateWindowResetsAndNormalizesIP(t *testing.T) {
	t.Parallel()
	s, id, _, now := authFixture(t)
	for i := range 6 {
		ip := "203.0.113.40"
		if i%2 == 1 {
			ip = "::ffff:203.0.113.40"
		}
		w := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: "wrong", PublicKey: id.PublicKeyBase64(), Name: "Board"}, ip)
		want := 401
		if i == 5 {
			want = 429
		}
		if w.Code != want {
			t.Fatalf("IP alias attempt %d=%d; want %d", i, w.Code, want)
		}
	}
	*now = now.Add(time.Minute)
	w := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: id.PublicKeyBase64(), Name: "Board"}, "203.0.113.40")
	if w.Code != 200 {
		t.Fatal("expired rate window did not reset")
	}
}
