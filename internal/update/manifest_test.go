package update

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"net/url"
	"strings"
	"testing"
)

func testManifest(version string) Manifest {
	return Manifest{
		Version: version, Codename: "Melinda", Tag: "v" + version,
		Commit: strings.Repeat("a", 40), Deb: "tahtapilot_" + version + "_amd64.deb",
		SHA256: strings.Repeat("b", 64), Size: 123, Rollout: 100,
		PublishedAt: "2026-10-30T00:00:00Z",
	}
}

func signTestManifest(t *testing.T, manifest Manifest) ([]byte, []byte, ed25519.PublicKey) {
	t.Helper()
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	raw, err := json.Marshal(manifest)
	if err != nil {
		t.Fatal(err)
	}
	sig := []byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(priv, raw)) + "\n")
	return raw, sig, pub
}

func TestManifestVerifiesSignature(t *testing.T) {
	raw, sig, pub := signTestManifest(t, testManifest("0.023"))
	if m, err := VerifyManifest(raw, sig, pub); err != nil || m.Version != "0.023" {
		t.Fatalf("valid signature: %+v (%v)", m, err)
	}
	mutated := append([]byte(nil), raw...)
	mutated[len(mutated)-2] ^= 1
	if _, err := VerifyManifest(mutated, sig, pub); err == nil {
		t.Fatal("changed byte accepted")
	}
	other, _, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := VerifyManifest(raw, sig, other); err == nil {
		t.Fatal("other key accepted")
	}
}

func TestManifestRejectsUnknownFieldsAndBadNames(t *testing.T) {
	for _, mutate := range []func(*Manifest){
		func(m *Manifest) { m.Version = "0.23" },
		func(m *Manifest) { m.Codename = "Taylan" },
		func(m *Manifest) { m.Tag = "v0.024" },
		func(m *Manifest) { m.Deb = "../bad.deb" },
		func(m *Manifest) { m.Commit = "bad" },
		func(m *Manifest) { m.SHA256 = "xyz" },
		func(m *Manifest) { m.Size = 301 << 20 },
		func(m *Manifest) { m.Rollout = -1 },
		func(m *Manifest) { m.Rollout = 101 },
		func(m *Manifest) { m.PublishedAt = "yesterday" },
	} {
		m := testManifest("0.023")
		mutate(&m)
		raw, sig, pub := signTestManifest(t, m)
		if _, err := VerifyManifest(raw, sig, pub); err == nil {
			t.Fatalf("bad manifest accepted: %+v", m)
		}
	}
	raw, sig, pub := signTestManifest(t, testManifest("0.023"))
	var obj map[string]any
	if err := json.Unmarshal(raw, &obj); err != nil {
		t.Fatal(err)
	}
	obj["unknown"] = true
	bad, _ := json.Marshal(obj)
	// The signature is valid for the altered JSON; the schema still rejects it.
	_, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	pub = priv.Public().(ed25519.PublicKey)
	sig = []byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(priv, bad)))
	if _, err := VerifyManifest(bad, sig, pub); err == nil {
		t.Fatal("unknown field accepted")
	}
	obj = map[string]any{}
	_ = json.Unmarshal(raw, &obj)
	obj["server"] = map[string]any{"version": "0.023"}
	good, _ := json.Marshal(obj)
	sig = []byte(base64.RawURLEncoding.EncodeToString(ed25519.Sign(priv, good)))
	if _, err := VerifyManifest(good, sig, pub); err != nil {
		t.Fatalf("optional server rejected: %v", err)
	}
}

func TestVersionCompare(t *testing.T) {
	for _, tc := range []struct {
		a, b string
		want int
	}{
		{"0.100", "0.099", 1}, {"1.000", "0.999", 1},
		{"0.099", "0.100", -1}, {"1.000", "1.000", 0},
		{"0.001", "0.0.0-dev", 1}, {"dev", "0.001", -1},
	} {
		got := CompareVersion(tc.a, tc.b)
		if got != tc.want {
			t.Errorf("compare %q %q = %d, want %d", tc.a, tc.b, got, tc.want)
		}
	}
}

func TestRolloutBucket(t *testing.T) {
	if got := RolloutBucket("0123456789abcdef"); got != 45 {
		t.Fatalf("bucket = %d", got)
	}
	if RolloutBucket("0123456789abcdef") >= 46 {
		t.Fatal("rollout 46 should accept")
	}
}

func TestSourceURLs(t *testing.T) {
	u, err := url.Parse("https://board.example")
	if err != nil {
		t.Fatal(err)
	}
	sources, err := SourceURLs("owner/releases", []*url.URL{u})
	if err != nil {
		t.Fatal(err)
	}
	if len(sources) != 2 {
		t.Fatalf("sources %d", len(sources))
	}
	if got := sources[0].Manifest; got != "https://github.com/owner/releases/releases/latest/download/manifest.json" {
		t.Fatal(got)
	}
	if got := sources[0].Package(testManifest("0.023")); got != "https://github.com/owner/releases/releases/download/v0.023/tahtapilot_0.023_amd64.deb" {
		t.Fatal(got)
	}
	if got := sources[1].Signature; got != "https://board.example/v1/update/manifest.json.sig" {
		t.Fatal(got)
	}
	if got := sources[1].Package(testManifest("0.023")); got != "https://board.example/v1/update/tahtapilot_0.023_amd64.deb" {
		t.Fatal(got)
	}
}

func TestServerAssetBase(t *testing.T) {
	got, err := ServerAssetBase(DefaultServerAssetRepo)
	if err != nil || got != "https://github.com/bingoweb/tahtapilot-sunucu/releases/download" {
		t.Fatalf("default server asset base = %q, %v", got, err)
	}
	for _, repo := range []string{"bad repo", "a/b/c"} {
		if _, err := ServerAssetBase(repo); err == nil || err.Error() != "invalid TP_SERVER_ASSET_REPO" {
			t.Fatalf("invalid server asset repo %q accepted: %v", repo, err)
		}
	}
}
