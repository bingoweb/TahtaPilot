package config

import (
	"path/filepath"
	"strings"
	"testing"
)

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

func TestServerSpoolDir(t *testing.T) {
	cfg, err := LoadServer(env(map[string]string{"TP_DB": filepath.Join("var", "custom.db")}))
	if err != nil || cfg.SpoolDir != "" {
		t.Fatalf("default spool must follow the final DB path: %q %v", cfg.SpoolDir, err)
	}
	cfg, err = LoadServer(env(map[string]string{"TP_SPOOL_DIR": filepath.Join("data", "transfer")}))
	if err != nil || cfg.SpoolDir != filepath.Join("data", "transfer") {
		t.Fatalf("explicit spool directory not loaded: %q %v", cfg.SpoolDir, err)
	}
}

func TestPollHoldBounds(t *testing.T) {
	for _, v := range []string{"2s", "5m", "abc"} {
		if _, err := LoadServer(env(map[string]string{"TP_POLL_HOLD": v})); err == nil {
			t.Fatalf("TP_POLL_HOLD=%s must be rejected", v)
		}
	}
}

func TestUpdateHookSecretLength(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil || cfg.UpdateHookSecret != "" {
		t.Fatalf("disabled hook config: %+v, err=%v", cfg, err)
	}
	for _, invalid := range []string{"x", "0123456789012345678901234567890"} {
		if _, err := LoadServer(env(map[string]string{"TP_UPDATE_HOOK_SECRET": invalid})); err == nil {
			t.Fatal("accepted short update hook secret")
		}
	}
	value := "test-only-secret-that-is-long-enough"
	cfg, err = LoadServer(env(map[string]string{"TP_UPDATE_HOOK_SECRET": value}))
	if err != nil || cfg.UpdateHookSecret != value {
		t.Fatal("valid update hook secret not preserved")
	}
}

func TestServerUpdateRepo(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil || cfg.UpdateRepo != "bingoweb/tahtapilot-releases" {
		t.Fatalf("default update repo: %q, %v", cfg.UpdateRepo, err)
	}
	cfg, err = LoadServer(env(map[string]string{"TP_UPDATE_REPO": "owner/release-artifacts"}))
	if err != nil || cfg.UpdateRepo != "owner/release-artifacts" {
		t.Fatalf("configured update repo: %q, %v", cfg.UpdateRepo, err)
	}
	for _, invalid := range []string{"https://example.org/foo", "owner/repo/other", "../repo"} {
		if _, err := LoadServer(env(map[string]string{"TP_UPDATE_REPO": invalid})); err == nil {
			t.Fatalf("invalid update repository accepted: %q", invalid)
		}
	}
}

func TestGitHubStatusConfig(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil || cfg.GitHubStatusToken != "" || cfg.GitHubStatusRepo != "bingoweb/TahtaPilot" {
		t.Fatalf("unexpected status defaults: %+v %v", cfg, err)
	}
	cfg, err = LoadServer(env(map[string]string{
		"TP_GITHUB_STATUS_TOKEN": "private-test-value",
		"TP_GITHUB_STATUS_REPO":  "example/test-repository",
	}))
	if err != nil || cfg.GitHubStatusToken != "private-test-value" || cfg.GitHubStatusRepo != "example/test-repository" {
		t.Fatalf("status configuration not preserved: %v", err)
	}
	for _, invalid := range []string{"http://example.org/repo", "owner/repo/extra", "../repo"} {
		if _, err := LoadServer(env(map[string]string{"TP_GITHUB_STATUS_REPO": invalid})); err == nil {
			t.Fatalf("invalid GitHub status repository accepted: %q", invalid)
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

func TestEnrollmentModeAndMaxBoards(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil {
		t.Fatal(err)
	}
	if cfg.EnrollmentMode != "code" || cfg.MaxBoards != 200 {
		t.Fatalf("default enrollment = %q, %d; want code, 200", cfg.EnrollmentMode, cfg.MaxBoards)
	}
	for _, tc := range []struct {
		mode string
		cap  string
		want int
	}{
		{"open", "2", 2},
		{"code", "100000", 100000},
		{"open", "1", 1},
	} {
		cfg, err := LoadServer(env(map[string]string{"TP_ENROLLMENT_MODE": tc.mode, "TP_MAX_BOARDS": tc.cap}))
		if err != nil || cfg.EnrollmentMode != tc.mode || cfg.MaxBoards != tc.want {
			t.Fatalf("valid mode=%q cap=%q: cfg=%+v err=%v", tc.mode, tc.cap, cfg, err)
		}
	}
	for _, tc := range []struct{ mode, cap string }{
		{"invalid", "200"},
		{"OPEN", "200"},
		{"code", "0"},
		{"open", "-1"},
		{"open", "100001"},
		{"open", "not-a-number"},
	} {
		if _, err := LoadServer(env(map[string]string{"TP_ENROLLMENT_MODE": tc.mode, "TP_MAX_BOARDS": tc.cap})); err == nil {
			t.Fatalf("accepted invalid enrollment settings: mode=%q cap=%q", tc.mode, tc.cap)
		}
	}
	board, err := LoadBoard(env(map[string]string{"TP_SERVER_PUBKEY": configTestServerKey}))
	if err != nil {
		t.Fatal(err)
	}
	if board.ActivationCode != "open" {
		t.Fatalf("board default activation code = %q, want open", board.ActivationCode)
	}
}

func TestLabTokenLength(t *testing.T) {
	cfg, err := LoadServer(env(nil))
	if err != nil || cfg.LabToken != "" {
		t.Fatalf("empty lab token: %q %v", cfg.LabToken, err)
	}
	if _, err := LoadServer(env(map[string]string{"TP_LAB_TOKEN": strings.Repeat("a", 42)})); err == nil || err.Error() != "lab token too short" {
		t.Fatalf("short lab token accepted: %v", err)
	}
	cfg, err = LoadServer(env(map[string]string{"TP_LAB_TOKEN": strings.Repeat("a", 43)}))
	if err != nil || cfg.LabToken != strings.Repeat("a", 43) {
		t.Fatalf("valid lab token: %v", err)
	}
}
