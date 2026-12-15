package reqsign

import (
	"crypto/ed25519"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// contracts/fixtures/signing/vectors.json is the cross-language signing suite:
// the Rust board crates (board/crates/tp-signing) read the same file. A vector
// that stops matching means the wire format changed; never edit it to pass.
type signingVectors struct {
	BoardSeed       string `json:"boardSeed"`
	BoardPublicKey  string `json:"boardPublicKey"`
	ServerSeed      string `json:"serverSeed"`
	ServerPublicKey string `json:"serverPublicKey"`
	Requests        []struct {
		Name, Method, Path, Body, Canonical, Time, Sig string
		Unix                                           int64
	} `json:"requests"`
	Responses []struct {
		Name, Method, Board, RequestTime, RequestSig, Body, Canonical, Sig string
		RequestURI                                                         string `json:"requestUri"`
		Status                                                             int
	} `json:"responses"`
}

func loadVectors(t *testing.T) signingVectors {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("..", "..", "contracts", "fixtures", "signing", "vectors.json"))
	if err != nil {
		t.Fatal(err)
	}
	var v signingVectors
	if err := json.Unmarshal(data, &v); err != nil {
		t.Fatal(err)
	}
	if len(v.Requests) == 0 || len(v.Responses) == 0 {
		t.Fatal("signing vectors are empty")
	}
	return v
}

func seedKey(t *testing.T, seedHex, wantPub string) ed25519.PrivateKey {
	t.Helper()
	seed, err := hex.DecodeString(seedHex)
	if err != nil || len(seed) != ed25519.SeedSize {
		t.Fatalf("bad seed %q", seedHex)
	}
	key := ed25519.NewKeyFromSeed(seed)
	if got := base64.RawURLEncoding.EncodeToString(key.Public().(ed25519.PublicKey)); got != wantPub {
		t.Fatalf("public key %s, want %s", got, wantPub)
	}
	return key
}

func TestRequestSigningVectors(t *testing.T) {
	v := loadVectors(t)
	board := seedKey(t, v.BoardSeed, v.BoardPublicKey)
	for _, r := range v.Requests {
		t.Run(r.Name, func(t *testing.T) {
			if got := string(Canonical(r.Method, r.Path, r.Unix, []byte(r.Body))); got != r.Canonical {
				t.Fatalf("canonical %q, want %q", got, r.Canonical)
			}
			tm, sig := Sign(board, r.Method, r.Path, time.Unix(r.Unix, 0), []byte(r.Body))
			if tm != r.Time || sig != r.Sig {
				t.Fatalf("signed %s %s, want %s %s", tm, sig, r.Time, r.Sig)
			}
			if err := Verify(board.Public().(ed25519.PublicKey), r.Method, r.Path, r.Time, r.Sig, []byte(r.Body), time.Unix(r.Unix, 0)); err != nil {
				t.Fatal(err)
			}
		})
	}
}

func TestResponseSigningVectors(t *testing.T) {
	v := loadVectors(t)
	server := seedKey(t, v.ServerSeed, v.ServerPublicKey)
	for _, r := range v.Responses {
		t.Run(r.Name, func(t *testing.T) {
			canon := protocol.ResponseCanonical(r.Method, r.RequestURI, r.Board, r.RequestTime, r.RequestSig, r.Status, []byte(r.Body))
			if string(canon) != r.Canonical {
				t.Fatalf("canonical %q, want %q", canon, r.Canonical)
			}
			if got := base64.RawURLEncoding.EncodeToString(ed25519.Sign(server, canon)); got != r.Sig {
				t.Fatalf("signature %s, want %s", got, r.Sig)
			}
		})
	}
}
