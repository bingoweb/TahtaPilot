#!/usr/bin/env bash
# Build one Pardus board package inside debian:bookworm-slim.
# It holds only the Rust programs of board/: the service (tahtapilotd), the
# desktop agent (tahtapilot-masaustu), the updater, the root helper and the
# scheduled tasks.
set -euo pipefail

source /etc/os-release
if [[ "$ID" != debian || "$VERSION_ID" != 12 || "$(uname -m)" != x86_64 || "$(id -u)" != 0 ]]; then
  printf '%s\n' 'The Debian 12 amd64 build container must run as root.' >&2
  exit 1
fi

tp_source=/src
tp_output=/out

export TP_VERSION="${TP_VERSION:-0.0.0-dev}"
export TP_COMMIT="${TP_COMMIT:-0000000000000000000000000000000000000000}"
if [[ "$TP_VERSION" != 0.0.0-dev && ! "$TP_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  printf '%s\n' 'TP_VERSION must be A.B.C or the default 0.0.0-dev.' >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
export RUSTUP_HOME=/cache/rustup
export CARGO_HOME=/cache/cargo
export CARGO_TARGET_DIR=/cache/board-target
export RUSTUP_TOOLCHAIN=1.100.1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export PATH="$CARGO_HOME/bin:$PATH"
mkdir -p "$tp_output" /cache

# The downloaded .deb files stay in the build cache, so a release does not
# fetch the same libraries from Debian every time.
rm -f /etc/apt/apt.conf.d/docker-clean
mkdir -p /cache/apt/archives/partial
tp_apt_cache=(-o Dir::Cache::Archives=/cache/apt/archives -o APT::Keep-Downloaded-Packages=true)
apt-get update
apt-get "${tp_apt_cache[@]}" install --yes --no-install-recommends \
  ca-certificates curl xz-utils git file build-essential pkg-config cmake
apt-get "${tp_apt_cache[@]}" autoclean

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/tahtapilot-rustup.sh
  sh /tmp/tahtapilot-rustup.sh -y --profile minimal --default-toolchain "$RUSTUP_TOOLCHAIN" --no-modify-path
fi
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal

# The repository's own tool checks the packaged server key before the long
# build and writes board.env after it.
cargo build --release --locked --manifest-path "$tp_source/tools/tp-arac/Cargo.toml" --target-dir /cache/arac-target
tp_arac() { (cd "$tp_source" && /cache/arac-target/release/tp-arac "$@"); }
tp_arac server-key --check

tp_work=$(mktemp -d /tmp/tahtapilot-package.XXXXXX)
tp_root=$(mktemp -d /tmp/tahtapilot-root.XXXXXX)
trap 'rm -rf "$tp_work" "$tp_root"' EXIT
# mktemp makes 0700; the package's ./ entry would carry that onto /.
chmod 755 "$tp_root"
tar -C "$tp_source" --exclude=.git --exclude=node_modules --exclude=target \
  --exclude=dist --exclude=var --exclude='.env*' -cf - board packaging | tar -C "$tp_work" -xf -
cd "$tp_work"

# Rust: the service, the desktop agent and the updater. TP_VERSION is compiled
# in; the updater's health check waits for the service to report it.
cargo build --release --locked --manifest-path board/Cargo.toml -p tahtapilotd -p tahtapilot-masaustu -p tahtapilot-update -p tahtapilot-root -p tahtapilot-gorev -p tahtapilot-yonetim

install -d -m 755 "$tp_root/opt/tahtapilot/bin" "$tp_root/usr/bin" "$tp_root/lib/systemd/system" \
  "$tp_root/etc/xdg/autostart" "$tp_root/usr/share/applications" "$tp_root/usr/lib/tahtapilot" \
  "$tp_root/usr/share/tahtapilot" "$tp_root/DEBIAN"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilotd" "$tp_root/opt/tahtapilot/bin/tahtapilotd"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-masaustu" "$tp_root/usr/bin/tahtapilot-masaustu"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-update" "$tp_root/opt/tahtapilot/bin/tahtapilot-update"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-root" "$tp_root/opt/tahtapilot/bin/tahtapilot-root"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-gorev" "$tp_root/opt/tahtapilot/bin/tahtapilot-gorev"
install -m 755 "$CARGO_TARGET_DIR/release/tahtapilot-yonetim" "$tp_root/opt/tahtapilot/bin/tahtapilot-yonetim"

for tp_unit in tahtapilotd.service tahtapilot-update.service tahtapilot-update.timer \
  tahtapilot-update.path tahtapilot-system-update.service tahtapilot-system-update.timer \
  tahtapilot-root.socket tahtapilot-root@.service tahtapilot-vnc.socket tahtapilot-vnc@.service \
  tahtapilot-temizlik.service tahtapilot-temizlik.timer tahtapilot-hazirlik.service tahtapilot-hazirlik.timer \
  tahtapilot-kapanma.service tahtapilot-kapanma.timer tahtapilot-duvar.service \
  tahtapilot-uyku.service tahtapilot-uyku-acilis.service; do
  install -m 644 "packaging/debian/$tp_unit" "$tp_root/lib/systemd/system/$tp_unit"
done
# The agent starts at login. The file keeps the old shell's name and, like the
# Tauri package's copy, is no conffile: dpkg overwrites it on upgrade, and the
# old package overwrites it back on rollback, whatever the updater's conffile
# options say.
install -m 644 board/tahtapilot-masaustu/menu/tahtapilot-masaustu.desktop \
  "$tp_root/etc/xdg/autostart/tahtapilot-sahne.desktop"
# Each account's power button does what the board can (ADR 0061).
install -m 644 packaging/debian/tahtapilot-dugme.desktop "$tp_root/etc/xdg/autostart/tahtapilot-dugme.desktop"
for tp_entry in baglan birak unut; do
  install -m 644 "board/tahtapilot-masaustu/menu/tahtapilot-$tp_entry.desktop" \
    "$tp_root/usr/share/applications/tahtapilot-$tp_entry.desktop"
  # ADR 0022: the menu entries carry their own icons, not stock ones.
  install -D -m 644 "board/tahtapilot-masaustu/menu/icons/tahtapilot-$tp_entry.svg" \
    "$tp_root/usr/share/icons/hicolor/scalable/apps/tahtapilot-$tp_entry.svg"
done
# The board's SSH server listens on loopback only; the tunnel reaches it.
install -D -m 644 packaging/debian/sshd-tahtapilot.conf "$tp_root/etc/ssh/sshd_config.d/tahtapilot.conf"
# No needrestart window over a lesson after an automatic install.
install -D -m 644 packaging/debian/needrestart-tahtapilot.conf "$tp_root/etc/needrestart/conf.d/tahtapilot.conf"
# A network that gives no address holds up no start (D183).
install -D -m 644 packaging/debian/networkmanager-bekleme.conf \
  "$tp_root/lib/systemd/system/NetworkManager-wait-online.service.d/50-tahtapilot.conf"
# The network cards listen for the packet that switches the board on.
install -D -m 644 packaging/debian/tahtapilot-uyandirma.rules "$tp_root/lib/udev/rules.d/90-tahtapilot-uyandirma.rules"
tp_arac server-key "$tp_root/usr/lib/tahtapilot/board.env"
chmod 644 "$tp_root/usr/lib/tahtapilot/board.env"
install -m 644 packaging/debian/release-key.pub "$tp_root/usr/share/tahtapilot/release-key.pub"

tp_version_line=$("$tp_root/opt/tahtapilot/bin/tahtapilotd" --version)
tp_codename="${tp_version_line#"$TP_VERSION ("}"
tp_codename="${tp_codename%)}"
if [[ "$tp_version_line" != "$TP_VERSION ($tp_codename)" || -z "$tp_codename" ]]; then
  printf 'Unexpected service version line: %s\n' "$tp_version_line" >&2
  exit 1
fi
if [[ "$tp_codename" == *[\"\\]* || ! "$TP_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then
  printf '%s\n' 'The codename or TP_COMMIT does not fit build.json.' >&2
  exit 1
fi
printf '{"version":"%s","codename":"%s","commit":"%s","builtAt":"%s"}\n' \
  "$TP_VERSION" "$tp_codename" "$TP_COMMIT" "$(date -u +%Y-%m-%dT%H:%M:%S.%3NZ)" \
  > "$tp_root/usr/share/tahtapilot/build.json"
chmod 644 "$tp_root/usr/share/tahtapilot/build.json"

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
Recommends: x11vnc, bubblewrap (>= 0.8.0-2+deb12u1), etherwake, ethtool, fuse3, nftables, p7zip-full, xz-utils, zip, zstd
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
