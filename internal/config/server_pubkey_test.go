package config

import (
	"encoding/base64"
	"strings"
	"testing"
)

const configTestServerKey = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"

func TestBoardRequiresCanonicalServerPublicKey(t *testing.T) {
	t.Parallel()
	for _, value := range []string{"", "not-a-key", base64.RawURLEncoding.EncodeToString(make([]byte, 31)), base64.RawURLEncoding.EncodeToString(make([]byte, 33)), configTestServerKey + "=", strings.Repeat("A", 42) + "B", configTestServerKey + "\n", " " + configTestServerKey} {
		t.Run(value, func(t *testing.T) {
			if _, err := LoadBoard(env(map[string]string{"TP_SERVER_PUBKEY": value})); err == nil || !strings.Contains(err.Error(), "TP_SERVER_PUBKEY") {
				t.Fatal("missing or invalid server key must be a clear configuration error")
			}
		})
	}
	if _, err := LoadBoard(env(map[string]string{"TP_SERVER_PUBKEY": configTestServerKey})); err != nil {
		t.Fatalf("canonical 32-byte key rejected: %v", err)
	}
}
