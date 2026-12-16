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
# Every directory the package names is world-readable (./ included: it is /).
test -z "$(dpkg-deb -c "$tp_deb" | awk '$1 ~ /^d/ && $1 != "drwxr-xr-x"')"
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

# Faz 5.7: with the last Tauri-built release in /pkg/old, upgrade from it the
# way the updater does (it keeps changed conffiles).
tp_previous=$(find /pkg/old -maxdepth 1 -name 'tahtapilot_*_amd64.deb' 2>/dev/null | head -n 1 || true)
if [[ -n "$tp_previous" ]]; then
  apt-get -o Acquire::Retries=3 install -y "$tp_previous"
  test -x /usr/bin/tahtapilot-sahne
  apt-get -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold \
    -y install "$tp_deb" < /dev/null
  test -z "$(find /etc /usr/share/applications -name '*.dpkg-*' 2>/dev/null)"
  test ! -e /usr/share/applications/tahtapilot-sahne.desktop
else
  apt-get -o Acquire::Retries=3 install -y "$tp_deb"
fi
test "$(dpkg-query -W -f='${db:Status-Status}' tahta-pilot-sahne 2>/dev/null || true)" != installed
# Faz 5.7: the old shell's binary went with the old field app; nothing ships it.
test ! -e /usr/bin/tahtapilot-sahne

test "$(dpkg-query -W -f='${Version}' tahtapilot)" = "$TP_VERSION"
for tp_dep in adduser procps libglib2.0-bin pulseaudio-utils xdg-utils; do
  test "$(dpkg-query -W -f='${Status}' "$tp_dep")" = 'install ok installed'
done
for tp_tool in pkill gio pactl xdg-mime; do
  command -v "$tp_tool" >/dev/null
done
# No browser engine, media framework or office suite comes with the package.
test -z "$(dpkg-deb -f "$tp_deb" Depends | grep -Ei 'webkit|gstreamer|libreoffice' || true)"

for tp_exe in /opt/tahtapilot/bin/tahtapilotd /opt/tahtapilot/bin/tahtapilot-update \
  /opt/tahtapilot/bin/tahtapilot-update-go /opt/tahtapilot/bin/tp-netprobe /usr/bin/tahtapilot-masaustu; do
  test -f "$tp_exe"
  test "$(stat -c %a "$tp_exe")" = 755
done
# The Rust service and agent run on this system's libraries.
for tp_exe in /opt/tahtapilot/bin/tahtapilotd /usr/bin/tahtapilot-masaustu /opt/tahtapilot/bin/tahtapilot-update; do
  ! ldd "$tp_exe" | grep -q 'not found'
done
# Faz 5.8: the Rust updater is the one the units run; the Go one is the fallback.
tp_ldd=$(ldd /opt/tahtapilot/bin/tahtapilot-update-go 2>&1 || true)
[[ "$tp_ldd" == *'not a dynamic executable'* ]]
set +e
/opt/tahtapilot/bin/tahtapilot-update --wrong 2>/dev/null
tp_usage=$?
set -e
test "$tp_usage" = 2
grep -qx 'OnFailure=tahtapilot-update-go.service' /lib/systemd/system/tahtapilot-update.service
grep -qx 'OnFailure=tahtapilot-system-update-go.service' /lib/systemd/system/tahtapilot-system-update.service
command -v flock >/dev/null
grep -q '^ExecStart=/usr/bin/flock -n -E 0 /run/lock/tahtapilot-update.lock ' /lib/systemd/system/tahtapilot-update-go.service
grep -q '^ExecStart=/usr/bin/flock -n -E 0 /run/lock/tahtapilot-system-update.lock ' /lib/systemd/system/tahtapilot-system-update-go.service
grep -qx 'TimeoutStartSec=1h' /lib/systemd/system/tahtapilot-update.service
test "$(/usr/bin/tahtapilot-masaustu --version)" = "tahtapilot-masaustu $TP_VERSION"

for tp_unit in tahtapilotd.service tahtapilot-update.service \
  tahtapilot-update.timer tahtapilot-update.path \
  tahtapilot-system-update.service tahtapilot-system-update.timer \
  tahtapilot-update-go.service tahtapilot-system-update-go.service; do
  test -f "/lib/systemd/system/$tp_unit"
  test "$(stat -c %a "/lib/systemd/system/$tp_unit")" = 644
done
test -f /etc/xdg/autostart/tahtapilot-sahne.desktop
test -s /usr/share/tahtapilot/release-key.pub
test -f /usr/lib/tahtapilot/board.env
grep -Eq '^TP_SERVER_PUBKEY=[A-Za-z0-9_-]{43}$' /usr/lib/tahtapilot/board.env
# D93: the package reaches the live server; the autostart entry starts the agent, the menu runs its shortcuts.
grep -qx 'TP_SERVER_URLS=https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev' /usr/lib/tahtapilot/board.env
test -z "$(grep 'ornek' /usr/lib/tahtapilot/board.env || true)"
test "$(sed -n 's/^Exec=//p' /etc/xdg/autostart/tahtapilot-sahne.desktop)" = /usr/bin/tahtapilot-masaustu
for tp_word in baglan birak unut; do
  tp_entry="/usr/share/applications/tahtapilot-$tp_word.desktop"
  test "$(sed -n 's/^Exec=//p' "$tp_entry")" = "/usr/bin/tahtapilot-masaustu $tp_word"
  grep -q '^Icon=' "$tp_entry"
done
test "$(dpkg-query -L tahtapilot | grep -c '^/usr/share/applications/.*\.desktop$')" = 3
test ! -e /usr/share/tahtapilot/selftest

tp_version_line=$(/opt/tahtapilot/bin/tahtapilotd --version)
[[ "$tp_version_line" == "$TP_VERSION ("*")" ]]

apt-get -o Acquire::Retries=3 install -y --no-install-recommends python3 systemd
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
  /lib/systemd/system/tahtapilot-system-update.timer \
  /lib/systemd/system/tahtapilot-update-go.service \
  /lib/systemd/system/tahtapilot-system-update-go.service

while IFS= read -r tp_path; do
  if [[ "$tp_path" == /etc/* && -f "$tp_path" && "$tp_path" != /etc/xdg/autostart/tahtapilot-sahne.desktop ]]; then
    printf 'Unexpected packaged /etc file: %s\n' "$tp_path" >&2
    exit 1
  fi
done < <(dpkg-query -L tahtapilot)

# No conffiles: the Tauri package had none, so dpkg could not replace the
# autostart entry in place under the updater's --force-confold.
test -z "$(dpkg-query --showformat='${Conffiles}' --show tahtapilot)"
test -z "$(dpkg-deb --ctrl-tarfile "$tp_deb" | tar -t | grep conffiles || true)"

test "$(dpkg-query -L tahtapilot | grep -E '^/usr/bin/[^/]+$')" = /usr/bin/tahtapilot-masaustu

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
