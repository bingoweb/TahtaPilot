# The same facts as the board's program tells, read in another way. Only reads.
# Every line: a name, a tab, the value.
export LC_ALL=C
say() { printf '%s\t%s\n' "$1" "$2"; }
# Several may be logged in; the one on the screen is meant.
for s in $(loginctl show-seat seat0 -p ActiveSession --value) $(loginctl show-seat seat0 -p Sessions --value); do
	[ "$(loginctl show-session "$s" -p Class --value)" = user ] && user=$(loginctl show-session "$s" -p Name --value) && break
done
id=$(id -u "$user")
# The desktop's own folders of programs, not the login's.
dirs=$(tr '\0' '\n' <"/proc/$(pgrep -u "$id" -x cinnamon | head -1)/environ" | sed -n 's/^XDG_DATA_DIRS=//p')
as() {
	runuser -u "$user" -- env XDG_RUNTIME_DIR="/run/user/$id" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$id/bus" \
		XDG_CURRENT_DESKTOP=X-Cinnamon XDG_DATA_DIRS="$dirs" LC_ALL=tr_TR.UTF-8 "$@"
}

received=0 sent=0
for card in /sys/class/net/*; do
	[ -e "$card/device" ] || continue
	received=$((received + $(cat "$card/statistics/rx_bytes")))
	sent=$((sent + $(cat "$card/statistics/tx_bytes")))
done
say received $received
say sent $sent
say memory "$(free -b | awk '/^Mem:/ { print $2, $7 }')"
say disk "$(df -B1 --output=size,used,avail,pcent / | tail -1 | tr -d % | xargs)"
for zone in /sys/class/thermal/thermal_zone*; do
	[ "$(cat "$zone/type")" = x86_pkg_temp ] && say heat $(($(cat "$zone/temp") / 1000))
done
say up $(($(date +%s) - $(awk '/^btime/ { print $2 }' /proc/stat)))
say clock "$(date +%s)"
say zone "$(readlink -f /etc/localtime | sed 's|.*/zoneinfo/||')"
say name "$(cat /proc/sys/kernel/hostname)"
say volume "$(as wpctl get-volume @DEFAULT_AUDIO_SINK@ | awk '{ printf "%.0f", $2 * 100 }')"
say programs "$(as python3 -c '
from gi.repository import Gio
print(" ".join(sorted(a.get_id() for a in Gio.AppInfo.get_all() if a.should_show())))')"

manager="org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager"
units() {
	busctl --json=short call $manager ListUnitsByPatterns asas "$2" $3 1 "$1"
}
units '*.service' 0 '' | python3 -c '
import json, sys
all = json.load(sys.stdin)["data"][0]
print("running", " ".join(sorted(u[0] for u in all if u[4] == "running")), sep="\t")
print("failed", " ".join(sorted(u[0] for u in all if u[3] == "failed")), sep="\t")'
units '*.timer' 0 '' | python3 -c '
import json, subprocess, sys, time
ago = time.time() - time.clock_gettime(time.CLOCK_MONOTONIC)
for u in json.load(sys.stdin)["data"][0]:
    if u[3] != "active":
        continue
    def get(part):
        ask = ["busctl", "get-property", "org.freedesktop.systemd1", u[6], "org.freedesktop.systemd1.Timer", part]
        return int(subprocess.check_output(ask, text=True).split()[1]) / 1e6
    # One that counts from something else tells its time since the start.
    since = get("NextElapseUSecMonotonic")
    times = [t for t in (get("NextElapseUSecRealtime"), since and since + ago) if t]
    last = int(get("LastTriggerUSec"))
    print(f"timer {u[0]}\t{last} {int(min(times, default=0))}")'
ps -eo pid=,rss=,comm= --sort=-rss | head -5 | while read -r pid rss name; do
	say "process $pid" "$rss $name"
done
ip -json address | python3 -c '
import json, sys
for card in json.load(sys.stdin):
    for a in card.get("addr_info", []):
        if a["family"] == "inet" and card["ifname"].startswith(("e", "w")):
            print("address " + card["ifname"], a["local"] + "/" + str(a["prefixlen"]), sep="\t")'
say gateway "$(ip route show default | awk '{ print $3; exit }')"
for disk in /sys/block/*; do
	[ -e "$disk/device" ] && [ "$(cat "$disk/size")" -gt 0 ] || continue
	name=${disk##*/}
	well=$(smartctl -H "/dev/$name" | grep -c 'PASSED\|: OK')
	hours=$(smartctl -A "/dev/$name" | awk '/^Power On Hours/ { gsub(/[.,]/, "", $4); print $4 }')
	say "disk /dev/$name" "$(($(cat "$disk/size") * 512)) $well $hours"
done
getent passwd | awk -F: '$3 >= 1000 && $3 < 60000 { print $1 }' | while read -r who; do
	say "account $who" "$(passwd -S "$who" | awk '{ print $2 }') $(id -nG "$who" | tr ' ' '\n' | grep -cx sudo)"
done
say updates "$(apt list --upgradable 2>/dev/null | awk -F/ '/\[upgradable/ { print $1 }' | sort | xargs)"
say version "$(dpkg -s tahtapilot | awk '/^Version:/ { print $2 }')"
# Today's journal: what was changed from afar, who logged in, what failed.
say today "$(date -d 'today 0:00' +%s)"
today() { journalctl --since today --quiet --no-pager --output=cat "$@"; }
say remote "$(today -t tahtapilot-yonetim | grep -c '^did ')"
say logins "$(today -t lightdm | grep -v greeter | grep -c 'session): session opened')"
say failures "$(today _PID=1 | grep -c ': Failed with result')"
say plugged "$(today -k | grep '^usb .*: Product: ' | grep -vic hub)"
