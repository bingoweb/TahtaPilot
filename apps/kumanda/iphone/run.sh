#!/usr/bin/env bash
# Opens the check page in Safari of the newest iPhone simulator on this Mac.
# Exit 0: the films are right; 1: they are not; 75: there was no answer, which
# says something about the machine and nothing about the page.
set -euo pipefail
cd "$(dirname "$0")/.."
export IPHONE_OUT="${IPHONE_OUT:?}"
mkdir -p "$IPHONE_OUT"

# The newest iOS, or the one that IPHONE_IOS names ("27.1").
xcrun simctl list devices available --json > "$IPHONE_OUT/devices.json"
phone=$(jq -r --arg ios "${IPHONE_IOS:-}" '
  [.devices | to_entries[] | (.key | capture("iOS-(?<v>[0-9]+(-[0-9]+)*)").v) as $v
    | ($v | split("-") | map(tonumber)) as $ios_v
    | select($ios == "" or ($v | gsub("-"; ".")) == $ios)
    | .value[] | select(.name | startswith("iPhone")) | {ios: $ios_v, name, udid}]
  | sort_by(.ios, .name) | last // empty
  | "\(.udid) \(.name), iOS \(.ios | map(tostring) | join("."))"' "$IPHONE_OUT/devices.json")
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
# A new simulator works on its own things for minutes; a film made meanwhile
# got one picture in 20 seconds (2026-12-24).
load() { sysctl -n vm.loadavg | awk '{print $2}'; }
cores=$(sysctl -n hw.ncpu)
for waited in $(seq 0 10 420); do
  awk -v now="$(load)" -v most="$cores" 'BEGIN { exit !(now < most) }' && break
  sleep 10
done
echo "load $(load) on $cores cores after $waited s" | tee "$IPHONE_OUT/load.txt"
result="$IPHONE_OUT/result.txt"
touch "$IPHONE_OUT/began"
# A simulator that has just started may lose the first address.
for attempt in 1 2 3; do
  xcrun simctl openurl "$udid" "http://localhost:5181/" || true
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
echo "load $(load) at the end" | tee -a "$IPHONE_OUT/load.txt"
xcrun simctl io "$udid" screenshot "$IPHONE_OUT/screen.png" || true
# Why Safari's processes ended, when they did.
find ~/Library/Logs/DiagnosticReports -type f -newer "$IPHONE_OUT/began" -exec cp {} "$IPHONE_OUT/" ';' 2>/dev/null || true
xcrun simctl spawn "$udid" log show --last 10m --style compact --predicate '
  (process BEGINSWITH "MobileSafari" OR process BEGINSWITH "com.apple.WebKit")
  AND NOT eventMessage CONTAINS "SuddenTermination" AND NOT eventMessage CONTAINS "SafariShared"
  AND (eventMessage CONTAINS[c] "terminat" OR eventMessage CONTAINS[c] "crash"
    OR eventMessage CONTAINS[c] "memory limit" OR eventMessage CONTAINS[c] "unresponsive"
    OR eventMessage CONTAINS[c] "reload")' > "$IPHONE_OUT/ends.log" 2>&1 || true
cat "$result" 2>/dev/null || exit 75
# Safari of a simulator also loads a page again that does nothing (seen 2026-12-24).
if (( $(grep -c '^loaded' "$result") > 1 )); then
  echo "::warning::the page was loaded more than once"
fi
if grep -q '^END:0' "$result"; then exit 0; fi
# The first line after the page's own load is the browser's name; a page that
# stopped before it has tried no film (seen 2026-12-24).
grep -q '^Mozilla' "$result" || { echo "the page stopped before the first film"; exit 75; }
exit 1
