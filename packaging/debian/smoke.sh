#!/usr/bin/env bash
# Verify one package in a clean pardus/yirmiuc:23.5 container.
set -euo pipefail

source /etc/os-release
if [[ "$ID" != pardus || "$(uname -m)" != x86_64 || "$(id -u)" != 0 ]]; then
  printf '%s\n' 'A clean Pardus 23 amd64 container is required.' >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
export TP_VERSION="${TP_VERSION:-0.0.0-dev}"
export TP_COMMIT="${TP_COMMIT:-0000000000000000000000000000000000000000}"
tp_source="/pkg/tahtapilot_${TP_VERSION}_amd64.deb"
test -f "$tp_source"
cp "$tp_source" /tmp/
cd /tmp
tp_deb="./tahtapilot_${TP_VERSION}_amd64.deb"

# P-13: use the official consistent mirror for the test container only.
sed -i 's|http://depo.pardus.org.tr|https://ulakbimdepo2.pardus.org.tr|g' /etc/apt/sources.list
printf '%s\n' 'deb http://depo.etap.org.tr/etap yirmiuc main contrib non-free non-free-firmware' \
  > /etc/apt/sources.list.d/tahtapilot-etap.list
apt-get update

test "$(dpkg-deb -f "$tp_deb" Package)" = tahtapilot
test "$(dpkg-deb -f "$tp_deb" Version)" = "$TP_VERSION"
test "$(dpkg-deb -f "$tp_deb" Conflicts)" = tahta-pilot-sahne
test "$(dpkg-deb -f "$tp_deb" Replaces)" = tahta-pilot-sahne

# D92: a board that still has the old field app must take the package without errors.
tp_old=$(mktemp -d /tmp/tahtapilot-old.XXXXXX)
mkdir -p "$tp_old/DEBIAN" "$tp_old/usr/bin"
printf '#!/bin/sh\n' > "$tp_old/usr/bin/tahtapilot-sahne"
chmod 0755 "$tp_old/usr/bin/tahtapilot-sahne"
printf '%s\n' 'Package: tahta-pilot-sahne' 'Version: 0.0.2' 'Architecture: amd64' \
  'Maintainer: Taylan, Arya, Melinda' 'Description: old field app' > "$tp_old/DEBIAN/control"
dpkg-deb --root-owner-group --build "$tp_old" /tmp/tahta-pilot-sahne_0.0.2_amd64.deb
dpkg -i /tmp/tahta-pilot-sahne_0.0.2_amd64.deb
rm -rf "$tp_old"

apt-get -o Acquire::Retries=3 install -y "$tp_deb"
test "$(dpkg-query -W -f='${db:Status-Status}' tahta-pilot-sahne 2>/dev/null || true)" != installed
test "$(dpkg-query -S /usr/bin/tahtapilot-sahne | cut -d: -f1)" = tahtapilot

test "$(dpkg-query -W -f='${Version}' tahtapilot)" = "$TP_VERSION"
for tp_dep in libwebkit2gtk-4.1-0 gstreamer1.0-plugins-good gstreamer1.0-libav gstreamer1.0-tools \
  libreoffice-writer libreoffice-impress libreoffice-calc adduser; do
  test "$(dpkg-query -W -f='${Status}' "$tp_dep")" = 'install ok installed'
done
command -v gst-launch-1.0 >/dev/null

for tp_exe in tahtapilotd tahtapilot-update tp-netprobe; do
  test -f "/opt/tahtapilot/bin/$tp_exe"
  test "$(stat -c %a "/opt/tahtapilot/bin/$tp_exe")" = 755
done

for tp_unit in tahtapilotd.service tahtapilot-update.service \
  tahtapilot-update.timer tahtapilot-update.path \
  tahtapilot-system-update.service tahtapilot-system-update.timer; do
  test -f "/lib/systemd/system/$tp_unit"
  test "$(stat -c %a "/lib/systemd/system/$tp_unit")" = 644
done
test -f /etc/xdg/autostart/tahtapilot-sahne.desktop
test -f /usr/share/applications/tahtapilot-sahne.desktop
test -s /usr/share/tahtapilot/release-key.pub
test -f /usr/lib/tahtapilot/board.env
grep -Eq '^TP_SERVER_PUBKEY=[A-Za-z0-9_-]{43}$' /usr/lib/tahtapilot/board.env
# D93: the package reaches the live server, and the menu and autostart entry start the shell.
grep -qx 'TP_SERVER_URLS=https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev' /usr/lib/tahtapilot/board.env
test -z "$(grep 'ornek' /usr/lib/tahtapilot/board.env || true)"
for tp_entry in /etc/xdg/autostart/tahtapilot-sahne.desktop /usr/share/applications/tahtapilot-sahne.desktop; do
  tp_exec=$(sed -n 's/^Exec=//p' "$tp_entry")
  test -x "$tp_exec"
  test -f "/usr/share/icons/hicolor/128x128/apps/$(sed -n 's/^Icon=//p' "$tp_entry").png"
done
test "$(dpkg-query -L tahtapilot | grep -c '^/usr/share/applications/.*\.desktop$')" = 1
for tp_fixture in ornek.docx ornek-h264.mp4 ornek.mp3; do
  test -s "/usr/share/tahtapilot/selftest/$tp_fixture"
done

tp_version_line=$(/opt/tahtapilot/bin/tahtapilotd --version)
[[ "$tp_version_line" == "$TP_VERSION ("*")" ]]

apt-get -o Acquire::Retries=3 install -y --no-install-recommends python3-minimal systemd
python3 - "$TP_VERSION" "$TP_COMMIT" "$tp_version_line" <<'PY'
import datetime
import json
import pathlib
import sys

row = json.loads(pathlib.Path('/usr/share/tahtapilot/build.json').read_text())
assert row['version'] == sys.argv[1]
assert row['commit'] == sys.argv[2]
assert sys.argv[3] == f"{row['version']} ({row['codename']})"
assert datetime.datetime.fromisoformat(row['builtAt'].replace('Z', '+00:00')).tzinfo is not None
PY

systemd-analyze verify \
  /lib/systemd/system/tahtapilotd.service \
  /lib/systemd/system/tahtapilot-update.service \
  /lib/systemd/system/tahtapilot-update.timer \
  /lib/systemd/system/tahtapilot-update.path \
  /lib/systemd/system/tahtapilot-system-update.service \
  /lib/systemd/system/tahtapilot-system-update.timer

while IFS= read -r tp_path; do
  if [[ "$tp_path" == /etc/* && -f "$tp_path" && "$tp_path" != /etc/xdg/autostart/tahtapilot-sahne.desktop ]]; then
    printf 'Unexpected packaged /etc file: %s\n' "$tp_path" >&2
    exit 1
  fi
done < <(dpkg-query -L tahtapilot)

tp_conffiles=$(dpkg-query --showformat='${Conffiles}\n' --show tahtapilot)
if [[ -n "$tp_conffiles" ]]; then
  while IFS= read -r tp_conf; do
    [[ -z "$tp_conf" || "$tp_conf" =~ ^[[:space:]]*/etc/xdg/autostart/tahtapilot-sahne.desktop[[:space:]] ]]
  done <<< "$tp_conffiles"
fi

tp_shell=$(dpkg-query -L tahtapilot | grep -E '^/usr/bin/[^/]+$' | head -n 1)
test -n "$tp_shell"
grep -aq 'sahin-sevin-logo' "$tp_shell"

tp_repack=$(mktemp -d /tmp/tahtapilot-smoke.XXXXXX)
dpkg-deb -R "$tp_deb" "$tp_repack"
printf '\n# changed during smoke upgrade\n' >> "$tp_repack/usr/lib/tahtapilot/board.env"
dpkg-deb --root-owner-group --build "$tp_repack" /tmp/tahtapilot-changed.deb
apt-get -o Acquire::Retries=3 -o DPkg::Lock::Timeout=600 \
  -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold \
  -y install --reinstall /tmp/tahtapilot-changed.deb < /dev/null
grep -q 'changed during smoke upgrade' /usr/lib/tahtapilot/board.env
test "$(dpkg-query -W -f='${Version}' tahtapilot)" = "$TP_VERSION"

printf '%s\n' 'SMOKE OK'
