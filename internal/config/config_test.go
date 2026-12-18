package config

import "testing"

func TestParseServerURLs(t *testing.T) {
	cases := []struct {
		raw     string
		wantLen int
		wantErr bool
	}{
		{"https://tahta.example.org, https://tp.example.workers.dev", 2, false},
		{"http://127.0.0.1:8080", 1, false},
		{"http://localhost:8080", 1, false},
		{"http://tahta.example.org", 0, true},
		{"https://tahta.example.org/api", 0, true},
		{"ftp://x", 0, true},
		{" , ", 0, true},
	}
	for _, tc := range cases {
		got, err := ParseServerURLs(tc.raw)
		if (err != nil) != tc.wantErr {
			t.Fatalf("%q: err=%v wantErr=%v", tc.raw, err, tc.wantErr)
		}
		if len(got) != tc.wantLen {
			t.Fatalf("%q: len=%d want %d", tc.raw, len(got), tc.wantLen)
		}
	}
}
