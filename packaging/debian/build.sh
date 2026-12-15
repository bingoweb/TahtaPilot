#!/usr/bin/env bash
# Build one Pardus board package inside node:26.15.0-bookworm-slim.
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
if [[ "$TP_VERSION" == 0.0.0-dev ]]; then
  tp_tauri_version=0.0.0-dev
elif [[ "$TP_VERSION" =~ ^[0-9]+\.[0-9]{3}$ ]]; then
  tp_major="${TP_VERSION%.*}"
  tp_revision="${TP_VERSION#*.}"
  tp_tauri_version="$tp_major.$((10#$tp_revision)).0"
else
  printf '%s\n' 'TP_VERSION must be A.BBB or the default 0.0.0-dev.' >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
export RUSTUP_HOME=/cache/rustup
export CARGO_HOME=/cache/cargo
export CARGO_TARGET_DIR=/cache/target
export RUSTUP_TOOLCHAIN=1.100.1
export PNPM_HOME=/cache/pnpm
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export GOCACHE=/cache/go-build
export GOPATH=/cache/gopath
export PATH="$CARGO_HOME/bin:$PNPM_HOME/bin:$PNPM_HOME:$PATH"
mkdir -p "$tp_output" /cache

# The downloaded .deb files stay in the build cache, so a release does not
# fetch the same ~300 MB of libraries from Debian every time.
rm -f /etc/apt/apt.conf.d/docker-clean
mkdir -p /cache/apt/archives/partial
tp_apt_cache=(-o Dir::Cache::Archives=/cache/apt/archives -o APT::Keep-Downloaded-Packages=true)
apt-get update
apt-get "${tp_apt_cache[@]}" install --yes --no-install-recommends \
  ca-certificates curl xz-utils openssl git file build-essential pkg-config \
  libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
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

if ! command -v pnpm >/dev/null || [[ "$(pnpm --version)" != 12.29.0 ]]; then
  curl --proto '=https' --tlsv1.2 -fsSL https://get.pnpm.io/install.sh -o /tmp/tahtapilot-pnpm.sh
  PNPM_VERSION=12.29.0 SHELL=/bin/bash sh /tmp/tahtapilot-pnpm.sh
fi

tp_work=$(mktemp -d /tmp/tahtapilot-package.XXXXXX)
trap 'rm -rf "$tp_work"' EXIT
tar -C "$tp_source" --exclude=.git --exclude=node_modules --exclude=target \
  --exclude=dist --exclude=var --exclude='.env*' -cf - . | tar -C "$tp_work" -xf -
install -m 644 "$tp_source/apps/sahne/.env.production" "$tp_work/apps/sahne/.env.production"
chmod 755 "$tp_work/packaging/debian/postinst"
cd "$tp_work"
pnpm install --frozen-lockfile --store-dir /cache/pnpm-store
pnpm store prune --store-dir /cache/pnpm-store

tp_stage=apps/sahne/src-tauri/field-resources/package
mkdir -p "$tp_stage/selftest"
for tp_bin in tahtapilotd tahtapilot-update tp-netprobe; do
  CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
    go build -trimpath -ldflags "-X github.com/taylansoylu/tahtapilot/internal/version.Version=$TP_VERSION" \
      -o "$tp_stage/$tp_bin" "./cmd/$tp_bin"
  chmod 755 "$tp_stage/$tp_bin"
done
for tp_fixture in ornek.docx ornek-h264.mp4 ornek.mp3; do
  install -m 644 "tools/etap-spike/fixtures/content/$tp_fixture" "$tp_stage/selftest/$tp_fixture"
done

tp_version_line=$("$tp_stage/tahtapilotd" --version)
tp_codename="${tp_version_line#"$TP_VERSION ("}"
tp_codename="${tp_codename%)}"
TP_CODENAME="$tp_codename" node - <<'NODE'
const { writeFileSync } = require('node:fs')
const file = 'apps/sahne/src-tauri/field-resources/package/build.json'
const row = {
  version: process.env.TP_VERSION,
  codename: process.env.TP_CODENAME,
  commit: process.env.TP_COMMIT,
  builtAt: new Date().toISOString(),
}
writeFileSync(file, JSON.stringify(row) + '\n')
NODE

if [[ -n "${TP_THEME:-}" ]]; then
  export VITE_TP_THEME="$TP_THEME"
fi

mkdir -p "$CARGO_TARGET_DIR/release/bundle/deb"
rm -f "$CARGO_TARGET_DIR/release/bundle/deb/"*.deb
pnpm --filter @tahtapilot/sahne tauri build --bundles deb --config "{\"version\":\"$tp_tauri_version\"}" -- --locked

shopt -s nullglob
tp_packages=("$CARGO_TARGET_DIR"/release/bundle/deb/*.deb)
if [[ ${#tp_packages[@]} -ne 1 ]]; then
  printf '%s\n' 'Expected exactly one Tauri Debian package.' >&2
  exit 1
fi

tp_repackage=$(mktemp -d /tmp/tahtapilot-repackage.XXXXXX)
dpkg-deb -R "${tp_packages[0]}" "$tp_repackage"
chmod 0644 "$tp_repackage"/lib/systemd/system/tahtapilotd.service "$tp_repackage"/lib/systemd/system/tahtapilot-update.service "$tp_repackage"/lib/systemd/system/tahtapilot-update.timer "$tp_repackage"/lib/systemd/system/tahtapilot-update.path "$tp_repackage"/lib/systemd/system/tahtapilot-system-update.service "$tp_repackage"/lib/systemd/system/tahtapilot-system-update.timer
# D92: the old field app (package tahta-pilot-sahne) owns the same shell files;
# without these fields dpkg refuses the install on boards that still have it.
sed -i -e 's/^Package: .*/Package: tahtapilot/' \
  -e "s/^Version: .*/Version: $TP_VERSION/" \
  -e '/^Description: /i Conflicts: tahta-pilot-sahne' \
  -e '/^Description: /i Replaces: tahta-pilot-sahne' "$tp_repackage/DEBIAN/control"
# D93: one menu entry; Tauri's own entry duplicates packaging/debian/tahtapilot-sahne.desktop.
rm -f "$tp_repackage/usr/share/applications/TahtaPilot Sahne.desktop"
sed -i '/  usr\/share\/applications\/TahtaPilot Sahne\.desktop$/d' "$tp_repackage/DEBIAN/md5sums"
rm -f "$tp_output"/tahtapilot_*.deb
dpkg-deb --root-owner-group --build "$tp_repackage" "$tp_output/tahtapilot_${TP_VERSION}_amd64.deb"
rm -rf "$tp_repackage"
printf 'Built %s\n' "$tp_output/tahtapilot_${TP_VERSION}_amd64.deb"
