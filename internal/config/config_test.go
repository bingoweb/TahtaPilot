package config

import "testing"

func env(m map[string]string) Getenv {
	return func(k string) string { return m[k] }
}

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

func TestServerMustListenOnLoopback(t *testing.T) {
	if _, err := LoadServer(env(map[string]string{"TP_LISTEN": "0.0.0.0:8080"})); err == nil {
		t.Fatal("public listen address must be rejected (ADR 0006)")
	}
	cfg, err := LoadServer(env(nil))
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Listen != "127.0.0.1:8080" || cfg.PollHold.Seconds() != 25 {
		t.Fatalf("unexpected defaults: %+v", cfg)
	}
}

func TestPollHoldBounds(t *testing.T) {
	for _, v := range []string{"2s", "5m", "abc"} {
		if _, err := LoadServer(env(map[string]string{"TP_POLL_HOLD": v})); err == nil {
			t.Fatalf("TP_POLL_HOLD=%s must be rejected", v)
		}
	}
}

func TestBoardDefaults(t *testing.T) {
	cfg, err := LoadBoard(env(map[string]string{"STATE_DIRECTORY": "/var/lib/tahtapilot", "TP_SERVER_PUBKEY": configTestServerKey}))
	if err != nil {
		t.Fatal(err)
	}
	if cfg.StateDir != "/var/lib/tahtapilot" {
		t.Fatalf("StateDir = %q", cfg.StateDir)
	}
	if cfg.Dev {
		t.Fatal("Dev must default to false")
	}
}

func TestServerActivationCode(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil || cfg.ActivationCode != "" {
		t.Fatal("enrollment must default to disabled")
	}
	cfg, err = LoadServer(env(map[string]string{"TP_ACTIVATION_CODE": " test-only-code "}))
	if err != nil || cfg.ActivationCode != "test-only-code" {
		t.Fatal("server activation code was not loaded")
	}
}
