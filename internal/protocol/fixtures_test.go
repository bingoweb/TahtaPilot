package protocol

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// The fixtures in contracts/ are the cross-language conformance suite.
// Do not weaken Decode to make a fixture pass; fix the fixture or the schema.

func fixtureFiles(t *testing.T, dir string) []string {
	t.Helper()
	files, err := filepath.Glob(filepath.Join("..", "..", "contracts", "fixtures", dir, "*.json"))
	if err != nil {
		t.Fatal(err)
	}
	if len(files) == 0 {
		t.Fatalf("no fixtures found in contracts/fixtures/%s", dir)
	}
	return files
}

func TestValidFixtures(t *testing.T) {
	files := append(fixtureFiles(t, "valid"), fixtureFiles(t, filepath.Join("v2", "valid"))...)
	for _, f := range files {
		t.Run(filepath.Base(f), func(t *testing.T) {
			data, err := os.ReadFile(f)
			if err != nil {
				t.Fatal(err)
			}
			if _, err := Decode(data); err != nil {
				t.Fatalf("expected valid, got %v", err)
			}
		})
	}
}

func TestInvalidFixtures(t *testing.T) {
	for _, f := range fixtureFiles(t, "invalid") {
		t.Run(filepath.Base(f), func(t *testing.T) {
			data, err := os.ReadFile(f)
			if err != nil {
				t.Fatal(err)
			}
			if _, err := Decode(data); err == nil {
				t.Fatal("expected rejection, got nil error")
			}
		})
	}
}

func TestNewAckErrorRoundTrip(t *testing.T) {
	ack := NewAckError("01JB7Q3M9Z8K2N4P6R8T0V2X4Y", CodeShellOffline, "shell not connected")
	data, err := json.Marshal(ack)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Decode(data); err != nil {
		t.Fatalf("own negative ack must be valid: %v", err)
	}
}

func TestOversizedEnvelopeRejected(t *testing.T) {
	big := make([]byte, MaxEnvelopeBytes+1)
	for i := range big {
		big[i] = ' '
	}
	if _, err := Decode(big); err == nil {
		t.Fatal("expected size rejection")
	}
}
