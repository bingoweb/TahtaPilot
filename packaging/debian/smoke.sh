#!/usr/bin/env bash
# Verify one package in a clean pardus/yirmiuc:23.5 container.
# Exit 75: the Pardus or ETAP servers could not be used, so nothing was tested (D150).
# Exit 76: the earlier release in /pkg/old does not install, so no upgrade was tested.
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

# Everything the test installs is fetched here, so that a server that does not
# answer (75) is never taken for a fault of the package, nor the other way round.
tp_unreachable() {
  printf '%s\n' 'SMOKE SKIPPED: the package servers could not be used.' >&2
  exit 75
}
tp_previous_broken() {
  printf '%s\n' 'SMOKE SKIPPED: the earlier release does not install.' >&2
  exit 76
}
# One deadline for every download, well inside the limit CI puts on the run.
tp_deadline=$((SECONDS + 900))
tp_in_time() {
  local left=$((tp_deadline - SECONDS))
  timeout "$((left > 0 ? left : 1))" "$@"
}
rm -f /etc/apt/apt.conf.d/docker-clean
printf '%s\n' 'APT::Keep-Downloaded-Packages "true";' 'Acquire::Retries "3";' \
  'Acquire::http::Timeout "30";' 'Acquire::https::Timeout "30";' > /etc/apt/apt.conf.d/90-smoke
tp_in_time apt-get -o APT::Update::Error-Mode=any update || tp_unreachable
tp_fetch() {
  # What cannot be resolved is a fault; what cannot be downloaded is the server's.
  apt-get -s install "$@"
  tp_in_time apt-get -y --download-only install "$@" || tp_unreachable
}
# One release per run, so the log names the upgrade path it tested.
test "$(find /pkg/old -maxdepth 1 -name 'tahtapilot_*_amd64.deb' 2>/dev/null | wc -l)" -le 1
tp_previous=$(find /pkg/old -maxdepth 1 -name 'tahtapilot_*_amd64.deb' 2>/dev/null || true)
if [[ -n "$tp_previous" ]]; then
  apt-get -s install "$tp_previous" || tp_previous_broken
  tp_fetch "$tp_previous"
fi
tp_fetch "$tp_deb"
tp_fetch --no-install-recommends python3 systemd

test "$(dpkg-deb -f "$tp_deb" Package)" = tahtapilot
# Every directory the package names is world-readable (./ included: it is /).
test -z "$(dpkg-deb -c "$tp_deb" | awk '$1 ~ /^d/ && $1 != "drwxr-xr-x"')"
test "$(dpkg-deb -f "$tp_deb" Version)" = "$TP_VERSION"
test "$(dpkg-deb -f "$tp_deb" Conflicts)" = tahta-pilot-sahne
test "$(dpkg-deb -f "$tp_deb" Replaces)" = tahta-pilot-sahne
test "$(dpkg-deb -f "$tp_deb" Recommends)" = \
  'x11vnc, bubblewrap (>= 0.8.0-2+deb12u1), etherwake, ethtool, fuse3, nftables, p7zip-full, xz-utils, zip, zstd'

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

# With an earlier release in /pkg/old (a Tauri-built one, or since 5.9b one
# with the Go fallback updater), upgrade from it the way the updater does
# (it keeps changed conffiles).
if [[ -n "$tp_previous" ]]; then
  printf 'Upgrading from %s\n' "$(dpkg-deb -f "$tp_previous" Version)"
  apt-get -o Acquire::Retries=3 install -y "$tp_previous" || tp_previous_broken
  test "$(dpkg-query -W -f='${Version}' tahtapilot)" = "$(dpkg-deb -f "$tp_previous" Version)"
  apt-get -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold \
    -y install --allow-downgrades "$tp_deb" < /dev/null
  test -z "$(find /etc /usr/share/applications -name '*.dpkg-*' 2>/dev/null)"
  test ! -e /usr/share/applications/tahtapilot-sahne.desktop
else
  apt-get -o Acquire::Retries=3 install -y "$tp_deb"
fi
test "$(dpkg-query -W -f='${db:Status-Status}' tahta-pilot-sahne 2>/dev/null || true)" != installed
# D146: exercise the installed maintainer script with a recorded systemctl.
tp_stub=$(mktemp -d /tmp/tahtapilot-systemctl.XXXXXX)
cat > "$tp_stub/systemctl" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >> "$TP_SYSTEMCTL_LOG"
EOF
cat > "$tp_stub/loginctl" <<'EOF'
#!/bin/sh
exit 0
EOF
chmod +x "$tp_stub/systemctl" "$tp_stub/loginctl"
test ! -e /run/systemd/system
mkdir -p /run/systemd/system
export TP_SYSTEMCTL_LOG="$tp_stub/calls"
PATH="$tp_stub:$PATH" /var/lib/dpkg/info/tahtapilot.postinst abort-upgrade 9.9.9
printf '%s\n' 'daemon-reload' 'start tahtapilot-root.socket' 'start tahtapilot-vnc.socket' > "$tp_stub/expected"
diff -u "$tp_stub/expected" "$TP_SYSTEMCTL_LOG"
: > "$TP_SYSTEMCTL_LOG"
PATH="$tp_stub:$PATH" /var/lib/dpkg/info/tahtapilot.postinst configure 9.9.9
grep -Fxq 'enable --now tahtapilot-root.socket' "$TP_SYSTEMCTL_LOG"
grep -Fxq 'enable --now tahtapilot-vnc.socket' "$TP_SYSTEMCTL_LOG"
grep -Fxq 'enable tahtapilot-uyku.service tahtapilot-uyku-acilis.service' "$TP_SYSTEMCTL_LOG"
grep -Fxq 'start tahtapilot-uyku-acilis.service' "$TP_SYSTEMCTL_LOG"
# ADR 0061: what that service does, on a board that can sleep.
printf '#!/bin/sh\necho "s \\"yes\\""\n' > "$tp_stub/busctl"
chmod +x "$tp_stub/busctl"
PATH="$tp_stub:$PATH" /opt/tahtapilot/bin/tahtapilot-gorev sleep boot
grep -Fxq 'kill --kill-whom=main --signal=HUP systemd-logind.service' "$TP_SYSTEMCTL_LOG"
grep -qx 'AllowSuspend=yes' /etc/systemd/sleep.conf.d/90-tahtapilot-uyku.conf
grep -qx 'HandlePowerKey=suspend' /etc/systemd/logind.conf.d/90-tahtapilot-uyku.conf
test "$(stat -c %a /etc/systemd/logind.conf.d/90-tahtapilot-uyku.conf)" = 644
rm /etc/systemd/sleep.conf.d/90-tahtapilot-uyku.conf /etc/systemd/logind.conf.d/90-tahtapilot-uyku.conf
rmdir /run/systemd/system
rm -rf "$tp_stub"
unset TP_SYSTEMCTL_LOG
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
  /opt/tahtapilot/bin/tahtapilot-gorev /opt/tahtapilot/bin/tahtapilot-yonetim /usr/bin/tahtapilot-masaustu; do
  test -f "$tp_exe"
  test "$(stat -c %a "$tp_exe")" = 755
done
# The Rust service and agent run on this system's libraries.
for tp_exe in /opt/tahtapilot/bin/tahtapilotd /usr/bin/tahtapilot-masaustu /opt/tahtapilot/bin/tahtapilot-update \
  /opt/tahtapilot/bin/tahtapilot-gorev /opt/tahtapilot/bin/tahtapilot-yonetim; do
  test -z "$(ldd "$tp_exe" | grep 'not found' || true)"
done
# 5.9b: the Go fallback updater and its units are gone.
test ! -e /opt/tahtapilot/bin/tahtapilot-update-go
test ! -e /opt/tahtapilot/bin/tp-netprobe
test ! -e /lib/systemd/system/tahtapilot-update-go.service
test ! -e /lib/systemd/system/tahtapilot-system-update-go.service
if grep -q '^OnFailure=' /lib/systemd/system/tahtapilot-update.service /lib/systemd/system/tahtapilot-system-update.service; then
  exit 1
fi
set +e
/opt/tahtapilot/bin/tahtapilot-update --wrong 2>/dev/null
tp_usage=$?
set -e
test "$tp_usage" = 2
grep -qx 'TimeoutStartSec=75min' /lib/systemd/system/tahtapilot-update.service
test "$(/usr/bin/tahtapilot-masaustu --version)" = "tahtapilot-masaustu $TP_VERSION"

for tp_unit in tahtapilotd.service tahtapilot-update.service \
  tahtapilot-update.timer tahtapilot-update.path \
  tahtapilot-system-update.service tahtapilot-system-update.timer \
  tahtapilot-root.socket tahtapilot-root@.service tahtapilot-vnc.socket tahtapilot-vnc@.service \
  tahtapilot-temizlik.service tahtapilot-temizlik.timer tahtapilot-hazirlik.service tahtapilot-hazirlik.timer \
  tahtapilot-kapanma.service tahtapilot-kapanma.timer tahtapilot-duvar.service \
  tahtapilot-uyku.service tahtapilot-uyku-acilis.service; do
  test -f "/lib/systemd/system/$tp_unit"
  test "$(stat -c %a "/lib/systemd/system/$tp_unit")" = 644
done
test -f /etc/xdg/autostart/tahtapilot-sahne.desktop
test -f /lib/udev/rules.d/90-tahtapilot-uyandirma.rules
# ADR 0061: a changed button is no file of the package.
test "$(sed -n 's/^Exec=//p' /etc/xdg/autostart/tahtapilot-dugme.desktop)" = '/opt/tahtapilot/bin/tahtapilot-gorev button'
test -z "$(find /etc/systemd /usr/lib/systemd -name '90-tahtapilot-uyku*')"
test -x /usr/sbin/ethtool
test -x /usr/sbin/etherwake
# A video that is still coming is shown through it (ADR 0057).
command -v fusermount3 >/dev/null
test -s /usr/share/tahtapilot/release-key.pub
test -f /usr/lib/tahtapilot/board.env
grep -Eq '^TP_SERVER_PUBKEY=[A-Za-z0-9_-]{43}$' /usr/lib/tahtapilot/board.env
# D93: the package reaches the live server; the autostart entry starts the agent, the menu runs its shortcuts.
grep -qx 'TP_SERVER_URLS=https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev,https://tahtapilot-edge.fly.dev' /usr/lib/tahtapilot/board.env
test -z "$(grep 'ornek' /usr/lib/tahtapilot/board.env || true)"
test "$(sed -n 's/^Exec=//p' /etc/xdg/autostart/tahtapilot-sahne.desktop)" = /usr/bin/tahtapilot-masaustu
for tp_word in baglan birak unut; do
  tp_entry="/usr/share/applications/tahtapilot-$tp_word.desktop"
  test "$(sed -n 's/^Exec=//p' "$tp_entry")" = "/usr/bin/tahtapilot-masaustu $tp_word"
  test "$(sed -n 's/^Icon=//p' "$tp_entry")" = "tahtapilot-$tp_word"
  test -s "/usr/share/icons/hicolor/scalable/apps/tahtapilot-$tp_word.svg"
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
  /lib/systemd/system/tahtapilot-root.socket \
  /lib/systemd/system/tahtapilot-vnc.socket \
  /lib/systemd/system/tahtapilot-vnc@.service \
  /lib/systemd/system/tahtapilot-temizlik.service \
  /lib/systemd/system/tahtapilot-temizlik.timer \
  /lib/systemd/system/tahtapilot-hazirlik.service \
  /lib/systemd/system/tahtapilot-hazirlik.timer \
  /lib/systemd/system/tahtapilot-kapanma.service \
  /lib/systemd/system/tahtapilot-kapanma.timer \
  /lib/systemd/system/tahtapilot-duvar.service \
  /lib/systemd/system/tahtapilot-uyku.service \
  /lib/systemd/system/tahtapilot-uyku-acilis.service
# The firewall (ADR 0033) has no rules until the owner switches it on.
test ! -e /etc/tahtapilot/duvar.nft
# The scheduled tasks stay off until the owner turns them on.
test -z "$(find /etc/systemd/system -name 'tahtapilot-temizlik*' -o -name 'tahtapilot-hazirlik*' -o -name 'tahtapilot-kapanma*')"
# The management screen's side (ADR 0025): it answers and ends with its input.
(printf '%s\n' '{"id":1,"do":"files.list","with":{"path":"/opt/tahtapilot"}}'; sleep 2) \
  | timeout 20 /opt/tahtapilot/bin/tahtapilot-yonetim | grep '"id":1,"ok":.*"name":"bin"' >/dev/null
/opt/tahtapilot/bin/tahtapilot-gorev status | python3 -c '
import json, sys
s = json.load(sys.stdin)["settings"]
assert not s["clean"]["on"] and not s["prepare"]["on"], s'
grep -qx 'SocketGroup=tahtapilot' /lib/systemd/system/tahtapilot-root.socket
grep -qx 'SocketMode=0660' /lib/systemd/system/tahtapilot-root.socket
# The remote desktop is reachable by root alone, through SSH, never a port;
# apt brought x11vnc along as recommended.
test -x /usr/bin/x11vnc
grep -qx 'ListenStream=/run/tahtapilot-vnc.sock' /lib/systemd/system/tahtapilot-vnc.socket
grep -qx 'SocketMode=0600' /lib/systemd/system/tahtapilot-vnc.socket
test "$(grep -c SocketGroup /lib/systemd/system/tahtapilot-vnc.socket)" = 0

# The root helper answers one command over its socket, as tahtapilotd asks it.
python3 - <<'PY'
import json
import socket
import subprocess

mine, theirs = socket.socketpair()
helper = subprocess.Popen(['/opt/tahtapilot/bin/tahtapilot-root'], stdin=theirs, stdout=theirs)
theirs.close()
mine.sendall(json.dumps({'cmd': 'id -u; echo err >&2; exit 4', 'timeoutS': 10}).encode())
mine.shutdown(socket.SHUT_WR)
raw = b''
while chunk := mine.recv(65536):
    raw += chunk
assert helper.wait(timeout=20) == 0
answer = json.loads(raw)
assert answer['exit'] == 4 and answer['stdout'] == '0\n' and answer['stderr'] == 'err\n', answer

# Through a listening socket, as systemd hands it over: the service user is
# let in, any other user is refused before a command runs.
import os
import pwd

path = '/tmp/tahtapilot-root-smoke.sock'
server = socket.socket(socket.AF_UNIX)
server.bind(path)
os.chmod(path, 0o777)
server.listen(1)
client = '''
import json, socket, sys
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.sendall(json.dumps({"cmd": "id -u", "timeoutS": 5}).encode())
s.shutdown(socket.SHUT_WR)
raw = b""
while chunk := s.recv(65536):
    raw += chunk
sys.stdout.write(raw.decode())
'''
for user, allowed in (('tahtapilot', True), ('nobody', False)):
    uid = pwd.getpwnam(user).pw_uid
    asker = subprocess.Popen(['setpriv', f'--reuid={uid}', f'--regid={pwd.getpwnam(user).pw_gid}',
                              '--clear-groups', 'python3', '-c', client, path], stdout=subprocess.PIPE)
    conn, _ = server.accept()
    helper = subprocess.Popen(['/opt/tahtapilot/bin/tahtapilot-root'], stdin=conn, stdout=conn)
    conn.close()
    status = helper.wait(timeout=20)
    out, _ = asker.communicate(timeout=20)
    if allowed:
        assert status == 0 and json.loads(out)['stdout'] == '0\n', (user, status, out)
    else:
        assert status == 1 and out == b'', (user, status, out)
os.unlink(path)
PY

# D170: the updater asks the network as the service's account, never as root;
# a firewall may let only that one out. systemd makes the folder at the first start.
install -d -m 1777 /run/lock
test -d /var/lib/tahtapilot || install -d -o tahtapilot -g tahtapilot /var/lib/tahtapilot
timeout 180 python3 - <<'PY'
import http.server
import os
import pathlib
import pwd
import subprocess
import threading

asked = []


class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        port = f':{self.client_address[1]:04X}'
        rows = [r.split() for r in pathlib.Path('/proc/net/tcp').read_text().splitlines()[1:]]
        asked.append((self.path, [int(r[7]) for r in rows if r[1].endswith(port)]))
        self.send_error(404)

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
env = dict(os.environ, TP_SERVER_URLS=f'http://127.0.0.1:{server.server_port}',
           TP_UPDATE_REPO='bingoweb/none')
subprocess.run(['/opt/tahtapilot/bin/tahtapilot-update'], env=env, timeout=150, check=False)
assert asked == [('/v1/update/manifest.json', [pwd.getpwnam('tahtapilot').pw_uid])], asked
PY

while IFS= read -r tp_path; do
  if [[ "$tp_path" == /etc/* && -f "$tp_path" && "$tp_path" != /etc/xdg/autostart/tahtapilot-sahne.desktop && "$tp_path" != /etc/xdg/autostart/tahtapilot-dugme.desktop && "$tp_path" != /etc/ssh/sshd_config.d/tahtapilot.conf && "$tp_path" != /etc/needrestart/conf.d/tahtapilot.conf ]]; then
    printf 'Unexpected packaged /etc file: %s\n' "$tp_path" >&2
    exit 1
  fi
done < <(dpkg-query -L tahtapilot)

# The SSH drop-in (ADR 0023): loopback only, keys only.
tp_sshd=/etc/ssh/sshd_config.d/tahtapilot.conf
test "$(stat -c %a "$tp_sshd")" = 644
grep -qx 'ListenAddress 127.0.0.1' "$tp_sshd"
grep -qx 'PasswordAuthentication no' "$tp_sshd"
test "$(grep -c '^ListenAddress' "$tp_sshd")" = 2

# needrestart reads its drop-ins as Perl, this way; ours turns its window off.
tp_needrestart=/etc/needrestart/conf.d/tahtapilot.conf
test "$(stat -c %a "$tp_needrestart")" = 644
perl -e 'my $fn = shift; our %nrconf = (sendnotify => 1); eval do { local (@ARGV, $/) = $fn; <> }; die $@ if $@; exit $nrconf{sendnotify}' "$tp_needrestart"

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

# The firewall goes with the package (ADR 0033): nobody could open it again.
mkdir -p /etc/tahtapilot
: > /etc/tahtapilot/duvar.nft
# So do the rules of the browsers (ADR 0034).
mkdir -p /etc/firefox/policies /etc/opt/chrome/policies/managed
printf '%s\n' '{' '  "firefox": true' '}' > /etc/tahtapilot/tarayici.json
echo '[]' > /etc/tahtapilot/senaryolar.json
: > /etc/firefox/policies/policies.json
: > /etc/opt/chrome/policies/managed/tahtapilot.json
dpkg --remove tahtapilot
test ! -e /etc/tahtapilot/duvar.nft
test ! -e /etc/tahtapilot/tarayici.json
test ! -e /etc/tahtapilot/senaryolar.json
test ! -e /etc/firefox/policies/policies.json
test ! -e /etc/opt/chrome/policies/managed/tahtapilot.json

printf '%s\n' 'SMOKE OK'
