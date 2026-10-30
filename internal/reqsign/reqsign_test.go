package reqsign

import (
	"crypto/ed25519"
	"crypto/rand"
	"errors"
	"testing"
	"time"
)

func TestSignVerify(t *testing.T) {
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	now := time.Date(2026, 10, 17, 9, 0, 0, 0, time.UTC)
	body := []byte(`{"items":[]}`)
	ts, sig := Sign(priv, "post", "/v1/board/events", now, body)

	cases := []struct {
		name   string
		method string
		path   string
		body   []byte
		now    time.Time
		want   error
	}{
		{"ok", "POST", "/v1/board/events", body, now, nil},
		{"within skew", "POST", "/v1/board/events", body, now.Add(170 * time.Second), nil},
		{"too late", "POST", "/v1/board/events", body, now.Add(181 * time.Second), ErrSkew},
		{"too early", "POST", "/v1/board/events", body, now.Add(-181 * time.Second), ErrSkew},
		{"skewed valid signature", "POST", "/v1/board/events", body, now.Add(300 * time.Second), ErrSkew},
		{"skewed invalid signature", "POST", "/v1/board/events", []byte(`{"items":[1]}`), now.Add(300 * time.Second), ErrSignature},
		{"body tampered", "POST", "/v1/board/events", []byte(`{"items":[1]}`), now, ErrSignature},
		{"path tampered", "POST", "/v1/board/poll", body, now, ErrSignature},
		{"method tampered", "GET", "/v1/board/events", body, now, ErrSignature},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			err := Verify(pub, tc.method, tc.path, ts, sig, tc.body, tc.now)
			if !errors.Is(err, tc.want) {
				t.Fatalf("got %v, want %v", err, tc.want)
			}
		})
	}
}
