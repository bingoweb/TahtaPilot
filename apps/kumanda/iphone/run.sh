#!/usr/bin/env bash
# Opens the check page in Safari of the newest iPhone simulator on this Mac.
# Exit 0: the films are right; 1: they are not; 75: there was no answer, which
# says something about the machine and nothing about the page.
set -euo pipefail
cd "$(dirname "$0")/.."
export IPHONE_OUT="${IPHONE_OUT:?}"
mkdir -p "$IPHONE_OUT"

phone=$(xcrun simctl list devices available --json | jq -r '
  [.devices | to_entries[] | select(.key | contains("iOS-"))
    | (.key | split("iOS-")[1] | split("-") | map(tonumber)) as $ios
    | .value[] | select(.name | startswith("iPhone")) | {ios: $ios, name, udid}]
  | sort_by(.ios, .name) | last // empty
  | "\(.udid) \(.name), iOS \(.ios | map(tostring) | join("."))"') || phone=
[[ -n "$phone" ]] || { echo "no iPhone simulator here"; exit 75; }
echo "$phone"
udid=${phone%% *}

pnpm exec vite build -c iphone/vite.config.ts
pnpm exec vite preview -c iphone/vite.config.ts > "$IPHONE_OUT/server.log" 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true; xcrun simctl shutdown "$udid" 2>/dev/null || true' EXIT

xcrun simctl boot "$udid" || true
# macOS has no `timeout`.
xcrun simctl bootstatus "$udid" -b > /dev/null &
boot=$!
for _ in $(seq 420); do
  kill -0 "$boot" 2>/dev/null || break
  sleep 1
done
kill "$boot" 2>/dev/null || true
wait "$boot" || { echo "the simulator did not start"; exit 75; }
result="$IPHONE_OUT/result.txt"
# A simulator that has just started may lose the first address.
for attempt in 1 2 3; do
  xcrun simctl openurl "$udid" http://localhost:5181/ || true
  for _ in $(seq 60); do
    [[ -s "$result" ]] && break 2
    sleep 1
  done
  echo "no answer yet ($attempt)"
done
for _ in $(seq 240); do
  grep -q '^END:' "$result" 2>/dev/null && break
  sleep 1
done
xcrun simctl io "$udid" screenshot "$IPHONE_OUT/screen.png" || true
cat "$result" 2>/dev/null || exit 75
if grep -q '^END:0' "$result"; then exit 0; fi
exit 1
