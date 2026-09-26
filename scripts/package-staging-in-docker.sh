#!/usr/bin/env sh
set -eu

VERSION="${1:-0.1.0}"
SOURCE="/work/artifacts/staging/tahtapilot"
STAGING="/tmp/tahtapilot"
DEB="/tmp/tahtapilot_${VERSION}_amd64.deb"
OUTPUT="/work/artifacts/tahtapilot_${VERSION}_amd64.deb"

test -d "$SOURCE" || { echo "Staging bulunamadı: $SOURCE" >&2; exit 1; }

rm -rf "$STAGING" "$DEB"
cp -a "$SOURCE" "$STAGING"

# Docker Desktop's Windows bind mount exposes permissive modes. Normalize the
# package tree inside the Linux container before dpkg-deb inspects it.
find "$STAGING" -type d -exec chmod 755 {} +
find "$STAGING" -type f -exec chmod 644 {} +

# Normalize text files that must use Unix line endings.
find "$STAGING/DEBIAN" -type f -exec sed -i 's/\r$//' {} +
sed -i 's/\r$//' \
  "$STAGING/usr/bin/tahtapilot" \
  "$STAGING/usr/lib/systemd/system/tahtapilot-gateway.service" \
  "$STAGING/usr/share/applications/tahtapilot.desktop" \
  "$STAGING/etc/xdg/autostart/tahtapilot.desktop" \
  "$STAGING/etc/tahtapilot/relay.env"

chmod 755 \
  "$STAGING/DEBIAN/postinst" \
  "$STAGING/DEBIAN/prerm" \
  "$STAGING/DEBIAN/postrm" \
  "$STAGING/usr/bin/tahtapilot" \
  "$STAGING/opt/tahtapilot/desktop/TahtaPilot.Desktop" \
  "$STAGING/opt/tahtapilot/gateway/TahtaPilot.Gateway"

dpkg-deb --root-owner-group --build "$STAGING" "$DEB"
cp "$DEB" "$OUTPUT"

echo "=== TahtaPilot Debian package ==="
dpkg-deb --field "$DEB" Package Version Architecture Description
echo "Size: $(du -h "$DEB" | cut -f1)"
echo "Output: $OUTPUT"

