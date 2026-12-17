// Command tp-release prepares signed releases for the CI publisher, never for boards.
package main

import (
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/update"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

var (
	releaseVersionPattern = regexp.MustCompile(`^([0-9]+)\.([0-9]{3})$`)
	releaseCommitPattern  = regexp.MustCompile(`^[0-9a-f]{40}$`)
	explicitVersionLine   = regexp.MustCompile(`(?m)^Sürüm: ([0-9]+\.[0-9]{3})$`)
	featureCardLine       = regexp.MustCompile(`^Card: [0-9]+\.[0-9]+$`)
)

func main() {
	if err := runCommand(os.Args[1:], os.Getenv, os.Stdout, time.Now); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func runCommand(args []string, getenv func(string) string, stdout io.Writer, now func() time.Time) error {
	if len(args) == 0 {
		return errors.New("expected keygen, next-version, sign or page")
	}
	flags := flag.NewFlagSet(args[0], flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	switch args[0] {
	case "keygen":
		path := flags.String("out", "", "private seed path")
		if err := flags.Parse(args[1:]); err != nil {
			return err
		}
		if flags.NArg() != 0 || *path == "" {
			return errors.New("keygen requires -out <file>")
		}
		return keygen(*path, stdout)
	case "next-version":
		last := flags.String("last", "", "last published version")
		messageFile := flags.String("message-file", "", "commit message file")
		if err := flags.Parse(args[1:]); err != nil {
			return err
		}
		if flags.NArg() != 0 || *last == "" || *messageFile == "" {
			return errors.New("next-version requires -last and -message-file")
		}
		message, err := os.ReadFile(*messageFile)
		if err != nil {
			return err
		}
		next, err := nextVersion(*last, string(message))
		if err != nil {
			return err
		}
		_, err = fmt.Fprintln(stdout, next)
		return err
	case "page":
		template := flags.String("template", "", "page template")
		releases := flags.String("releases", "", "published releases JSON")
		latest := flags.String("latest", "", "latest release or none")
		date := flags.String("date", "", "release date (YYYY-MM-DD)")
		out := flags.String("out", "", "rendered page")
		if err := flags.Parse(args[1:]); err != nil {
			return err
		}
		if flags.NArg() != 0 || *template == "" || *releases == "" || *latest == "" ||
			*date == "" || *out == "" {
			return errors.New("page requires template, releases, latest, date and output")
		}
		return writeReleasePage(*template, *releases, *latest, *date, *out)
	case "sign":
		keyEnv := flags.String("key-env", "", "environment variable with private seed")
		deb := flags.String("deb", "", "Debian package")
		server := flags.String("server", "", "Linux server binary")
		web := flags.String("web", "", "phone web bundle")
		rustServer := flags.String("rust-server", "", "Linux Rust server binary (with -server and -web)")
		release := flags.String("version", "", "release version")
		commit := flags.String("commit", "", "source revision")
		rollout := flags.Int("rollout", -1, "rollout percentage")
		out := flags.String("out", "", "manifest directory")
		if err := flags.Parse(args[1:]); err != nil {
			return err
		}
		if flags.NArg() != 0 || *keyEnv != "TP_RELEASE_SIGNING_KEY" || *deb == "" || *out == "" ||
			!releaseVersionPattern.MatchString(*release) || !releaseCommitPattern.MatchString(*commit) ||
			*rollout < 0 || *rollout > 100 || (*server == "") != (*web == "") || (*rustServer != "" && *server == "") {
			return errors.New("sign requires a valid key environment, package, version, commit, rollout and output")
		}
		assets := slices.DeleteFunc([]string{*server, *web, *rustServer}, func(s string) bool { return s == "" })
		return signRelease(getenv(*keyEnv), *deb, *release, *commit, *rollout, *out, now(), assets...)
	default:
		return errors.New("unknown tp-release command")
	}
}

func keygen(path string, stdout io.Writer) error {
	pub, private, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return err
	}
	seed := base64.RawURLEncoding.EncodeToString(private.Seed())
	f, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
	if err != nil {
		return err
	}
	if _, err := io.WriteString(f, seed); err != nil {
		_ = f.Close()
		return errors.New("failed to write private seed")
	}
	if err := f.Close(); err != nil {
		return errors.New("failed to close private seed")
	}
	_, err = fmt.Fprintln(stdout, base64.RawURLEncoding.EncodeToString(pub))
	return err
}

func nextVersion(last, message string) (string, error) {
	if last != "none" && !releaseVersionPattern.MatchString(last) {
		return "", errors.New("invalid last release version")
	}
	major, part := 0, 0
	if last != "none" {
		matches := releaseVersionPattern.FindStringSubmatch(last)
		var err error
		major, err = strconv.Atoi(matches[1])
		if err != nil {
			return "", errors.New("invalid last major version")
		}
		part, _ = strconv.Atoi(matches[2])
	}
	overrides := explicitVersionLine.FindAllStringSubmatch(message, -1)
	if len(overrides) > 1 {
		return "", errors.New("multiple explicit release versions")
	}
	if len(overrides) == 1 {
		want := overrides[0][1]
		if last != "none" && update.CompareVersion(want, last) <= 0 {
			return "", errors.New("explicit release version must exceed previous version")
		}
		return want, nil
	}
	if last == "none" {
		return "0.001", nil
	}
	lines := strings.Split(strings.TrimSpace(message), "\n")
	trailer := strings.TrimSpace(lines[len(lines)-1])
	if featureCardLine.MatchString(trailer) {
		part = (part/10)*10 + 10
	} else {
		part++
	}
	if part > 999 {
		major++
		part = 0
	}
	return fmt.Sprintf("%d.%03d", major, part), nil
}

func signRelease(encodedSeed, deb, release, commit string, rollout int, out string, now time.Time, assets ...string) error {
	seed, err := base64.RawURLEncoding.Strict().DecodeString(encodedSeed)
	if err != nil || len(seed) != ed25519.SeedSize ||
		base64.RawURLEncoding.EncodeToString(seed) != encodedSeed {
		return errors.New("invalid release signing key")
	}
	if filepath.Base(deb) != "tahtapilot_"+release+"_amd64.deb" {
		return errors.New("release package name does not match version")
	}
	file, err := os.Open(deb)
	if err != nil {
		return err
	}
	defer file.Close()
	hash := sha256.New()
	size, err := io.Copy(hash, io.LimitReader(file, update.MaxPackageBytes+1))
	if err != nil {
		return err
	}
	if size <= 0 || size > update.MaxPackageBytes {
		return errors.New("release package size invalid")
	}
	m := update.Manifest{
		Version:     release,
		Codename:    version.Codename(release),
		Tag:         "v" + release,
		Commit:      commit,
		Deb:         filepath.Base(deb),
		SHA256:      hex.EncodeToString(hash.Sum(nil)),
		Size:        size,
		Rollout:     rollout,
		PublishedAt: now.UTC().Format(time.RFC3339),
	}
	if len(assets) != 0 {
		if len(assets) != 2 && len(assets) != 3 {
			return errors.New("expected both server and web release files")
		}
		server, err := signReleaseAsset(assets[0], "tahtapilot-server_"+release+"_linux_amd64")
		if err != nil {
			return err
		}
		web, err := signReleaseAsset(assets[1], "tahtapilot-web_"+release+".tar.gz")
		if err != nil {
			return err
		}
		m.Server, err = json.Marshal(server)
		if err != nil {
			return err
		}
		m.Web, err = json.Marshal(web)
		if err != nil {
			return err
		}
		if len(assets) == 3 {
			rust, err := signReleaseAsset(assets[2], "tahtapilot-sunucu_"+release+"_linux_amd64")
			if err != nil {
				return err
			}
			m.RustServer, err = json.Marshal(rust)
			if err != nil {
				return err
			}
		}
	}
	raw, err := json.Marshal(m)
	if err != nil {
		return err
	}
	raw = append(raw, '\n')
	signature := ed25519.Sign(ed25519.NewKeyFromSeed(seed), raw)
	encodedSignature := base64.RawURLEncoding.EncodeToString(signature) + "\n"
	if err := os.MkdirAll(out, 0700); err != nil {
		return err
	}
	if err := os.WriteFile(filepath.Join(out, "manifest.json"), raw, 0644); err != nil {
		return err
	}
	return os.WriteFile(filepath.Join(out, "manifest.json.sig"), []byte(encodedSignature), 0644)
}

func signReleaseAsset(filePath, expected string) (update.ReleaseAsset, error) {
	var asset update.ReleaseAsset
	if filepath.Base(filePath) != expected {
		return asset, errors.New("release asset filename does not match version")
	}
	f, err := os.Open(filePath)
	if err != nil {
		return asset, err
	}
	defer f.Close()
	hash := sha256.New()
	size, err := io.Copy(hash, io.LimitReader(f, update.MaxPackageBytes+1))
	if err != nil {
		return asset, err
	}
	if size <= 0 || size > update.MaxPackageBytes {
		return asset, errors.New("release asset exceeds size limit")
	}
	return update.ReleaseAsset{File: expected, SHA256: hex.EncodeToString(hash.Sum(nil)), Size: size}, nil
}
