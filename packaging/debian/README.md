# Debian package for Pardus ETAP 23

Step 1.13 produces a single `tahtapilot_A.BBB_amd64.deb` (or `tahtapilot_0.0.0-dev_amd64.deb` without a release version). The package includes the Sahne application, board daemon, signed-release updater, network probe, four systemd units, desktop autostart entries, release public key, build metadata, and the three embedded self-test files. `apt` installs the required WebKitGTK, GStreamer and LibreOffice dependencies from the Pardus/ETAP repositories.

## Build

Run `packaging/debian/build.sh` inside `node:26.15.0-bookworm-slim`, mounting the repository read-only at `/src`, `dist/packages` at `/out` and the persistent `tahtapilot-sahne-cache` Docker volume at `/cache` (the same cache as the Phase 0 build). The script validates the packaged server public key first, installs the `go.mod` Go version, builds `tahtapilotd`, `tahtapilot-update` and `tp-netprobe` for linux/amd64, writes `build.json`, builds Sahne using the tracked `apps/sahne/.env.production`, then bundles with Tauri. When `TP_THEME` is set, it is passed to Vite as `VITE_TP_THEME`.

`TP_VERSION` defaults to `0.0.0-dev`; release versions must be `A.BBB` (for example `0.023`). `TP_COMMIT` defaults to 40 zeroes. The Go build flags, `build.json`, Sahne and the installed Debian package use `TP_VERSION` unchanged. Tauri receives only a temporary SemVer equivalent, `0.023` → `0.23.0`; the final `dpkg-deb` operation replaces exactly the `Package` and `Version` control fields, leaving the package content unchanged. Exactly one `.deb` remains in `dist/packages`.

The public enrollment value (`TP_ACTIVATION_CODE=open`) and release public key are not secrets. The build-time server key comes from `packaging/server-pubkey.txt`; while it contains the **GELİŞTİRME** marker, its value is not the production server key and the field installation cannot be considered verified. No private key enters a package.

## Clean installation test

Run `packaging/debian/smoke.sh` inside a **fresh** `pardus/yirmiuc:23.5` Docker container, mounting `dist/packages` at `/pkg` and passing the same `TP_VERSION` and `TP_COMMIT` used for the build. Test both default `0.0.0-dev` and release `0.023`. The script adds the ETAP repository and, only inside the clean test container, replaces the original Pardus mirror with the official `ulakbimdepo2.pardus.org.tr` mirror (Claude's P-13 decision). It checks dependency installation, installed `dpkg` version, binary permissions, systemd unit validity, packaged server key, JSON metadata, school logo in the Sahne bundle, and unattended reinstall after the default `board.env` changes. Successful output ends in `SMOKE OK`.

The installed package stores default settings at `/usr/lib/tahtapilot/board.env`. An optional `/etc/tahtapilot/board.env` may override them but is never shipped. `postinst` reloads systemd, enables and restarts the daemon and enables the update timer and path unit. It never makes network requests. The daemon retains its `DynamicUser=yes`, `StateDirectory` and IPC peer checks.

The real ETAP board installation and automatic enrollment remain a field acceptance check. The teacher installs the single `.deb` by opening it in the Pardus Package Installer; no terminal steps or setup fields are required.

## Signed releases (Step 1.18)

`cmd/tp-release` runs only on a developer machine or in CI, never on a board. `keygen -out <file>` creates a private Ed25519 seed in a 0600 file outside the repository and prints only its public key for a future key rotation. The existing release signing key remains outside the repository. `next-version -last <A.BBB|none> -message-file <file>` prints a single release number from the commit's last `Card:` line or an explicit `Sürüm:` line. `sign -key-env TP_RELEASE_SIGNING_KEY -deb <file> -version <A.BBB> -commit <sha> -rollout 100 -out <dir>` produces `manifest.json` and `manifest.json.sig` in the 1.17 updater format. The private seed is read from that environment variable only, never printed.

The `.github/workflows/ci.yml` release job starts only after the existing `gate` succeeds on a code push. It ignores documentation-only and proposal pushes, reads the latest published `vA.BBB` tag in the public `bingoweb/tahtapilot-releases` repository, builds the single `.deb` in the same Node/Debian container, signs the manifest, and publishes all three files as the latest release. There is one release channel, no drafts or prereleases. A missing `TP_RELEASES_TOKEN` or `TP_RELEASE_SIGNING_KEY` GitHub Actions secret causes a notice and a successful skip rather than an unsigned release. Only Claude or the user configures GitHub secrets.

The control server's `TP_UPDATE_REPO` defaults to `bingoweb/tahtapilot-releases`. Its unsigned `GET /v1/update/{file}` mirror caches the unmodified manifest and signature for 30 seconds and at most three release packages in `<TP_DB directory>/update-cache`. The updater on each board remains responsible for Ed25519 signature verification and package hash checks.
