#!/usr/bin/env bash
# Build one Pardus board package inside node:26.15.0-bookworm-slim.
# Since Faz 5.7 the board runs the Rust service (tahtapilotd) and the Rust
# desktop agent (tahtapilot-masaustu); since 5.8 also the Rust updater, with
# the Go updater kept as tahtapilot-update-go for systemd's OnFailure= until 5.9b.
set -euo pipefail

source /etc/os-release
if [[ "$ID" != debian || "$VERSION_ID" != 12 || "$(uname -m)" != x86_64 || "$(id -u)" != 0 ]]; then
  printf '%s\n' 'The Debian 12 amd64 build container must run as root.' >&2
  exit 1
fi

tp_source=/src
tp_output=/out
node "$tp_source/packaging/debian/server-key.mjs" --check

export TP_VERSION="${TP_VERSION:-0.0.0-dev}"
export TP_COMMIT="${TP_COMMIT:-0000000000000000000000000000000000000000}"
if [[ "$TP_VERSION" != 0.0.0-dev && ! "$TP_VERSION" =~ ^[0-9]+\.[0-9]{3}$ ]]; then
  printf '%s\n' 'TP_VERSION must be A.BBB or the default 0.0.0-dev.' >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
export RUSTUP_HOME=/cache/rustup
export CARGO_HOME=/cache/cargo
export CARGO_TARGET_DIR=/cache/board-target
export RUSTUP_TOOLCHAIN=1.100.1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export GOCACHE=/cache/go-build
export GOPATH=/cache/gopath
export PATH="$CARGO_HOME/bin:$PATH"
mkdir -p "$tp_output" /cache
# The Tauri shell's build outputs and pnpm store are no longer used.
rm -rf /cache/target /cache/pnpm /cache/pnpm-store

# The downloaded .deb files stay in the build cache, so a release does not
# fetch the same libraries from Debian every time.
rm -f /etc/apt/apt.conf.d/docker-clean
mkdir -p /cache/apt/archives/partial
tp_apt_cache=(-o Dir::Cache::Archives=/cache/apt/archives -o APT::Keep-Downloaded-Packages=true)
apt-get update
apt-get "${tp_apt_cache[@]}" install --yes --no-install-recommends \
  ca-certificates curl xz-utils git file build-essential pkg-config cmake
apt-get "${tp_apt_cache[@]}" autoclean

tp_go_version=$(awk '$1 == "go" { print $2; exit }' "$tp_source/go.mod")
tp_go_sha256=174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91 # SHA-256 of the go.dev/dl linux-amd64 archive; update together with go.mod
tp_go_root="/cache/go/toolchains/$tp_go_version"
if [[ ! -x "$tp_go_root/go/bin/go" ]]; then
  mkdir -p "$tp_go_root"
  curl --proto '=https' --tlsv1.2 -fsSL "https://go.dev/dl/go${tp_go_version}.linux-amd64.tar.gz" -o /tmp/tahtapilot-go.tar.gz
  echo "$tp_go_sha256  /tmp/tahtapilot-go.tar.gz" | sha256sum -c -
  tar -xzf /tmp/tahtapilot-go.tar.gz -C "$tp_go_root"
fi
export PATH="$tp_go_root/go/bin:$PATH"

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/tahtapilot-rustup.sh
  sh /tmp/tahtapilot-rustup.sh -y --profile minimal --default-toolchain "$RUSTUP_TOOLCHAIN" --no-modify-path
fi
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal

tp_work=$(mktemp -d /tmp/tahtapilot-package.XXXXXX)
tp_root=$(mktemp -d /tmp/tahtapilot-root.XXXXXX)
trap 'rm -rf "$tp_work" "$tp_root"' EXIT
# mktemp makes 0700; the package's ./ entry would carry that onto /.
chmod 755 "$tp_root"
tar -C "$tp_source" --exclude=.git --exclude=node_modules --exclude=target \
  --exclude=dist --exclude=var --exclude='.env*' -cf - go.mod go.sum cmd internal board packaging | tar -C "$tp_work" -xf -
cd "$tp_work"

# Rust: the service and the desktop agent. TP_VERSION is compiled in; the
# Go updater's health check waits for the service to report it.
cargo build --release --locked --manifest-path board/Cargo.toml -p tahtapilotd -p tahtapilot-masaustu -p tahtapilot-update

install -d -m 755 "$tp_root/opt/tahtapilot/bin" "$tp_root/usr/bin" "$tp_root/lib/systemd/system" \
  "$tp_root/etc/xdg/autostart" "$tp_root/usr/share/applications" "$tp_root/usr/lib/tahtapilot" \
  "$tp_root/usr/share/tahtapilot" "$tp_root/DEBIAN"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilotd" "$tp_root/opt/tahtapilot/bin/tahtapilotd"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-masaustu" "$tp_root/usr/bin/tahtapilot-masaustu"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-update" "$tp_root/opt/tahtapilot/bin/tahtapilot-update"
for tp_bin in tahtapilot-update tp-netprobe; do
  tp_name="$tp_bin"
  [[ "$tp_bin" == tahtapilot-update ]] && tp_name=tahtapilot-update-go
  CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
    go build -trimpath -ldflags "-X github.com/taylansoylu/tahtapilot/internal/version.Version=$TP_VERSION" \
      -o "$tp_root/opt/tahtapilot/bin/$tp_name" "./cmd/$tp_bin"
  chmod 755 "$tp_root/opt/tahtapilot/bin/$tp_name"
done

for tp_unit in tahtapilotd.service tahtapilot-update.service tahtapilot-update.timer \
  tahtapilot-update.path tahtapilot-system-update.service tahtapilot-system-update.timer \
  tahtapilot-update-go.service tahtapilot-system-update-go.service; do
  install -m 644 "packaging/debian/$tp_unit" "$tp_root/lib/systemd/system/$tp_unit"
done
# The agent starts at login. The file keeps the old shell's name and, like the
# Tauri package's copy, is no conffile: dpkg overwrites it on upgrade, and the
# old package overwrites it back on rollback, whatever the updater's conffile
# options say.
install -m 644 board/tahtapilot-masaustu/menu/tahtapilot-masaustu.desktop \
  "$tp_root/etc/xdg/autostart/tahtapilot-sahne.desktop"
for tp_entry in baglan birak unut; do
  install -m 644 "board/tahtapilot-masaustu/menu/tahtapilot-$tp_entry.desktop" \
    "$tp_root/usr/share/applications/tahtapilot-$tp_entry.desktop"
done
node packaging/debian/server-key.mjs "$tp_root/usr/lib/tahtapilot/board.env"
install -m 644 packaging/debian/release-key.pub "$tp_root/usr/share/tahtapilot/release-key.pub"

tp_version_line=$("$tp_root/opt/tahtapilot/bin/tahtapilotd" --version)
tp_codename="${tp_version_line#"$TP_VERSION ("}"
tp_codename="${tp_codename%)}"
if [[ "$tp_version_line" != "$TP_VERSION ($tp_codename)" || -z "$tp_codename" ]]; then
  printf 'Unexpected service version line: %s\n' "$tp_version_line" >&2
  exit 1
fi
TP_CODENAME="$tp_codename" TP_BUILD_JSON="$tp_root/usr/share/tahtapilot/build.json" node - <<'NODE'
const { writeFileSync } = require('node:fs')
const row = {
  version: process.env.TP_VERSION,
  codename: process.env.TP_CODENAME,
  commit: process.env.TP_COMMIT,
  builtAt: new Date().toISOString(),
}
writeFileSync(process.env.TP_BUILD_JSON, JSON.stringify(row) + '\n', { mode: 0o644 })
NODE

install -m 755 packaging/debian/postinst "$tp_root/DEBIAN/postinst"
install -m 755 packaging/debian/prerm "$tp_root/DEBIAN/prerm"
tp_size=$(du -sk --exclude=DEBIAN "$tp_root" | cut -f1)
# D92: the old field app (package tahta-pilot-sahne) owned the shell files.
cat > "$tp_root/DEBIAN/control" <<CONTROL
Package: tahtapilot
Version: $TP_VERSION
Architecture: amd64
Maintainer: Taylan, Arya, Melinda
Installed-Size: $tp_size
Depends: adduser, procps, libglib2.0-bin, pulseaudio-utils, xdg-utils
Conflicts: tahta-pilot-sahne
Replaces: tahta-pilot-sahne
Section: education
Priority: optional
Description: TahtaPilot akıllı tahta hizmeti
 Tahtayı öğretmenin telefonundan yönetmeyi sağlayan hizmet, masaüstü ajanı
 ve imzalı güncelleyici.
CONTROL
(cd "$tp_root" && find . -path ./DEBIAN -prune -o -type f -printf '%P\0' | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
chmod 644 "$tp_root/DEBIAN/control" "$tp_root/DEBIAN/md5sums"

rm -f "$tp_output"/tahtapilot_*.deb
dpkg-deb --root-owner-group -Zxz --build "$tp_root" "$tp_output/tahtapilot_${TP_VERSION}_amd64.deb"
printf 'Built %s\n' "$tp_output/tahtapilot_${TP_VERSION}_amd64.deb"
