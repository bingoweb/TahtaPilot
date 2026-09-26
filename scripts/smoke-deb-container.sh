#!/usr/bin/env sh
set -eu

DEB="${1:-/work/artifacts/tahtapilot_0.1.0_amd64.deb}"

test -f "$DEB" || { echo "Paket bulunamadı: $DEB" >&2; exit 1; }

apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq curl "$DEB" >/tmp/tahtapilot-apt.log

echo "=== PACKAGE ==="
dpkg-query -W -f='${Status} ${Version}\n' tahtapilot

echo "=== DESKTOP NATIVE DEPS ==="
missing="$(ldd /opt/tahtapilot/desktop/TahtaPilot.Desktop | grep 'not found' || true)"
if [ -n "$missing" ]; then
    echo "$missing" >&2
    exit 1
fi
echo "none missing"

echo "=== GATEWAY HEALTH ==="
/opt/tahtapilot/gateway/TahtaPilot.Gateway >/tmp/tahtapilot-gateway.log 2>&1 &
pid=$!
cleanup() {
    kill "$pid" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

healthy=0
i=0
while [ "$i" -lt 10 ]; do
    if curl -fsS http://127.0.0.1:7147/health >/tmp/tahtapilot-health.json 2>/dev/null; then
        healthy=1
        break
    fi
    i=$((i + 1))
    sleep 0.5
done

if [ "$healthy" -ne 1 ]; then
    cat /tmp/tahtapilot-gateway.log >&2 || true
    exit 1
fi

cat /tmp/tahtapilot-health.json
echo

kill "$pid"
wait "$pid" || true
trap - EXIT INT TERM

echo "=== PACKAGE FILES ==="
test -x /usr/bin/tahtapilot
test -f /usr/lib/systemd/system/tahtapilot-gateway.service
test -f /etc/xdg/autostart/tahtapilot.desktop
test -f /etc/tahtapilot/relay.env
echo "installed-files-ok"

