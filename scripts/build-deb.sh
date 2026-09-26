#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-0.1.0}"
ARTIFACTS="$ROOT/artifacts"
PUBLISH="$ARTIFACTS/publish/linux-x64"
STAGING="$ARTIFACTS/staging/tahtapilot"
DEB="$ARTIFACTS/tahtapilot_${VERSION}_amd64.deb"

command -v pnpm >/dev/null || { echo "pnpm bulunamadı" >&2; exit 1; }
command -v dotnet >/dev/null || { echo "dotnet bulunamadı" >&2; exit 1; }
command -v dpkg-deb >/dev/null || { echo "dpkg-deb bulunamadı" >&2; exit 1; }

rm -rf "$PUBLISH" "$STAGING" "$DEB"
mkdir -p "$PUBLISH/desktop" "$PUBLISH/gateway" "$STAGING"

cd "$ROOT"
pnpm install --frozen-lockfile
pnpm gateway:assets

dotnet publish src/TahtaPilot.Desktop/TahtaPilot.Desktop.csproj \
  -c Release -r linux-x64 --self-contained true \
  -p:DebugType=None -p:DebugSymbols=false \
  -o "$PUBLISH/desktop"

dotnet publish src/TahtaPilot.Gateway/TahtaPilot.Gateway.csproj \
  -c Release -r linux-x64 --self-contained true \
  -p:DebugType=None -p:DebugSymbols=false \
  -o "$PUBLISH/gateway"

install -d \
  "$STAGING/DEBIAN" \
  "$STAGING/opt/tahtapilot/desktop" \
  "$STAGING/opt/tahtapilot/gateway" \
  "$STAGING/usr/bin" \
  "$STAGING/usr/lib/systemd/system" \
  "$STAGING/usr/share/applications" \
  "$STAGING/etc/xdg/autostart" \
  "$STAGING/etc/tahtapilot" \
  "$STAGING/usr/share/icons/hicolor/256x256/apps"

cp -a "$PUBLISH/desktop/." "$STAGING/opt/tahtapilot/desktop/"
cp -a "$PUBLISH/gateway/." "$STAGING/opt/tahtapilot/gateway/"

sed "s/@VERSION@/$VERSION/g" packaging/linux/control > "$STAGING/DEBIAN/control"
install -m 755 packaging/linux/postinst "$STAGING/DEBIAN/postinst"
install -m 755 packaging/linux/prerm "$STAGING/DEBIAN/prerm"
install -m 755 packaging/linux/postrm "$STAGING/DEBIAN/postrm"
install -m 755 packaging/linux/tahtapilot-launcher "$STAGING/usr/bin/tahtapilot"
install -m 644 packaging/linux/tahtapilot-gateway.service "$STAGING/usr/lib/systemd/system/tahtapilot-gateway.service"
install -m 644 packaging/linux/tahtapilot.desktop "$STAGING/usr/share/applications/tahtapilot.desktop"
install -m 644 packaging/linux/tahtapilot.desktop "$STAGING/etc/xdg/autostart/tahtapilot.desktop"
install -m 644 packaging/linux/relay.env "$STAGING/etc/tahtapilot/relay.env"
install -m 644 src/TahtaPilot.Desktop/Assets/tahtapilot-256.png "$STAGING/usr/share/icons/hicolor/256x256/apps/tahtapilot.png"

printf '%s\n' '/etc/tahtapilot/relay.env' > "$STAGING/DEBIAN/conffiles"

chmod +x "$STAGING/opt/tahtapilot/desktop/TahtaPilot.Desktop"
chmod +x "$STAGING/opt/tahtapilot/gateway/TahtaPilot.Gateway"

dpkg-deb --root-owner-group --build "$STAGING" "$DEB"
echo "Paket hazır: $DEB"

