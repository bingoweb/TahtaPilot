#!/usr/bin/env bash
# Runs inside tahtapilot/etap23:dev as the unprivileged "ogretmen" user.
# Measures what the board's own software can open: office -> PDF conversion
# with the board's LibreOffice, and GStreamer (WebKitGTK media backend) decoding.
# Usage (from the repo root):
#   docker run --rm -v "$PWD/tools/etap-spike/fixtures/content:/fixtures:ro" \
#     -v "$PWD/tools/etap-docker/check.sh:/check.sh:ro" tahtapilot/etap23:dev \
#     su ogretmen -c 'bash /check.sh /fixtures'
set -u
in="${1:-/fixtures}"
work="$(mktemp -d)"
profile="file://$work/lo-profile"
echo "os: $(. /etc/os-release; echo "$PRETTY_NAME")"
echo "libreoffice: $(soffice --version 2>/dev/null | head -1)"
echo "webkit: $(dpkg-query -W -f='${Version}' libwebkit2gtk-4.1-0 2>/dev/null)"

for f in "$in"/*.docx "$in"/*.pptx "$in"/*.xlsx "$in"/*.odt "$in"/*.odp; do
  [ -e "$f" ] || continue
  start=$(date +%s%N)
  timeout 120 soffice -env:UserInstallation="$profile" --headless --norestore --nolockcheck \
    --convert-to pdf --outdir "$work" "$f" >/dev/null 2>&1
  code=$?
  ms=$(( ($(date +%s%N) - start) / 1000000 ))
  pdf="$work/$(basename "${f%.*}").pdf"
  if [ $code -eq 0 ] && head -c 5 "$pdf" 2>/dev/null | grep -q '%PDF-'; then
    pages=$(grep -a -c '/Type */Page[^s]' "$pdf")
    echo "convert $(basename "$f"): ok ${ms} ms, pages=$pages, bytes=$(stat -c %s "$pdf")"
  else
    echo "convert $(basename "$f"): FAILED code=$code ${ms} ms"
  fi
done

for f in "$in"/*.mp4 "$in"/*.webm "$in"/*.mp3 "$in"/*.m4a; do
  [ -e "$f" ] || continue
  if timeout 60 gst-launch-1.0 -q filesrc location="$f" ! decodebin ! fakesink sync=false >/dev/null 2>&1; then
    echo "decode $(basename "$f"): ok"
  else
    echo "decode $(basename "$f"): FAILED"
  fi
done
rm -rf "$work"
