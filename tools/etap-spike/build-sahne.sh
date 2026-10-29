#!/usr/bin/env bash
# Run inside node:26.11.1-bookworm-slim with /src read-only and /out writable.
set -euo pipefail

if [[ "${1:-}" == "--help" ]]; then
  printf '%s\n' 'Build the Phase 0 Sahne deb in a Debian 12 amd64 container.' \
    'Mount the repository read-only at /src, output at /out, and a Linux cache volume at /cache.'
  exit 0
fi
if [[ $# -ne 0 ]]; then
  printf '%s\n' 'Unexpected arguments; use --help.' >&2
  exit 2
fi

source /etc/os-release
if [[ "$ID" != debian || "$VERSION_ID" != 12 || "$(uname -m)" != x86_64 ]]; then
  printf '%s\n' 'Debian 12 amd64 is required.' >&2
  exit 1
fi
if [[ "$(id -u)" != 0 ]] || ! command -v node >/dev/null; then
  printf '%s\n' 'Use the documented Node/Debian container, with root inside the container.' >&2
  exit 1
fi

tp_source=/src
tp_output=/out
node "$tp_source/packaging/debian/server-key.mjs" --check
tp_rust_version=1.99.0
tp_pnpm_version=12.10.1
export DEBIAN_FRONTEND=noninteractive
export RUSTUP_HOME=/cache/rustup
export CARGO_HOME=/cache/cargo
export CARGO_TARGET_DIR=/cache/target
export RUSTUP_TOOLCHAIN="$tp_rust_version"
export PNPM_HOME=/cache/pnpm
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export PATH="$CARGO_HOME/bin:$PNPM_HOME/bin:$PNPM_HOME:$PATH"
mkdir -p "$tp_output" /cache

# Keep all generated files on Linux; never reuse Windows node_modules or target.
apt-get update
apt-get install --yes --no-install-recommends \
  ca-certificates curl xz-utils openssl git file build-essential pkg-config \
  libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/tahtapilot-rustup.sh
  sh /tmp/tahtapilot-rustup.sh -y --profile minimal --default-toolchain "$tp_rust_version" --no-modify-path
fi
rustup toolchain install "$tp_rust_version" --profile minimal

if ! command -v pnpm >/dev/null || [[ "$(pnpm --version)" != "$tp_pnpm_version" ]]; then
  curl --proto '=https' --tlsv1.2 -fsSL https://get.pnpm.io/install.sh -o /tmp/tahtapilot-pnpm.sh
  PNPM_VERSION="$tp_pnpm_version" SHELL=/bin/bash sh /tmp/tahtapilot-pnpm.sh
fi

tp_work=$(mktemp -d /tmp/tahtapilot-sahne.XXXXXX)
tar -C "$tp_source" --exclude=.git --exclude=node_modules --exclude=target \
  --exclude=dist --exclude=var --exclude='.env*' -cf - . | tar -C "$tp_work" -xf -
cd "$tp_work"
pnpm install --frozen-lockfile
tp_bundle_version=0.0.0
if [[ "${TP_FIELD_TESTS:-0}" == 1 ]]; then
  tp_bundle_version=0.0.3
  export VITE_ETAP_SPIKE=1
  export VITE_FIELD_TESTS=1
  node tools/etap-spike/saha/prepare.mjs config
  mkdir -p apps/sahne/src-tauri/field-resources/content
  for tp_fixture in ornek.docx ornek.pptx ornek-h264.mp4 ornek-vp9.webm ornek.mp3; do
    install -m 644 "$tp_source/tools/etap-spike/fixtures/content/$tp_fixture" "apps/sahne/src-tauri/field-resources/content/$tp_fixture"
  done
  install -m 755 "$tp_source/tools/etap-spike/dist/field-tests/tp-netprobe" apps/sahne/src-tauri/field-resources/tp-netprobe
  pnpm --filter @tahtapilot/sahne tauri build --bundles deb --features field-tests --config src-tauri/field-resources/tauri.saha.json -- --locked
else
  pnpm --filter @tahtapilot/sahne tauri build --bundles deb -- --locked
fi

shopt -s nullglob
tp_packages=("$CARGO_TARGET_DIR"/release/bundle/deb/*_"$tp_bundle_version"_amd64.deb)
if [[ ${#tp_packages[@]} -ne 1 ]]; then
  printf '%s\n' 'Expected exactly one Sahne deb after the build.' >&2
  exit 1
fi
tp_name=$(basename "${tp_packages[0]}")
install -m 644 "${tp_packages[0]}" "$tp_output/$tp_name"
(cd "$tp_output" && sha256sum "$tp_name" > "$tp_name.sha256")
{
  cat /etc/os-release
  node --version
  pnpm --version
  rustc --version
  cargo --version
  printf 'VITE_ETAP_SPIKE=%s\n' "${VITE_ETAP_SPIKE:-0}"
  printf 'VITE_FIELD_TESTS=%s\n' "${VITE_FIELD_TESTS:-0}"
  dpkg-deb --field "$tp_output/$tp_name" Package Version Architecture Depends
} > "$tp_output/build-info.txt"
printf 'Built Debian 12 amd64 package: %s/%s\n' "$tp_output" "$tp_name"
