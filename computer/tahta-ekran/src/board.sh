# What the management panel needs from the board. It arrives on the standard
# input of `bash -s`, as root, and runs only while the panel is open; nothing
# of it stays on the board.
#
# Out: one report a line, its name, a tab and its text in base64.
# In: one command a line, after the script: a name and at most one argument
# without spaces.

D=/run/tahtapilot-is      # the running or last installation
T=/run/tahtapilot-depo.$$ # Pardus' catalogue of programs
CATALOGUE=https://apps.pardus.org.tr/api/v3/apps/
TASKS=/opt/tahtapilot/bin/tahtapilot-gorev
APT="apt-get -q -y -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -o APT::Status-Fd=1"

say() { printf '%s\t%s\n' "$1" "$(base64 -w0)"; }

# The sessions of a class on the screen's seat: user, or greeter.
sessions() {
  local s
  for s in $(loginctl show-seat seat0 -p Sessions --value); do
    [ "$(loginctl show-session "$s" -p Class --value)" != "$1" ] || echo "$s"
  done
}

# Whose session is on the screen; $u is empty when nobody is logged in. A
# locked board shows the login screen over the session.
who() {
  local s
  s=$(sessions user | head -n 1) u=
  [ -n "$s" ] || return 1
  u=$(loginctl show-session "$s" -p Name --value) && i=$(id -u "$u")
  [ "$(loginctl show-session "$s" -p Active --value)" = yes ]
}

# Asks the desktop itself; the answer is percent-encoded JSON.
desktop() {
  runuser -u "$u" -- env "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$i/bus" timeout 5 \
    gdbus call --session --dest org.Cinnamon --object-path /org/Cinnamon --method org.Cinnamon.Eval \
    "(() => { const C = imports.gi.Cinnamon, all = C.AppSystem.get_default(),
      now = global.get_current_time(),
      wins = global.get_window_actors().map(a => a.meta_window)
        .filter(w => !w.is_skip_taskbar() && [0, 3, 4].includes(w.get_window_type())),
      win = n => wins.filter(w => w.get_stable_sequence() === n);
      return encodeURIComponent(JSON.stringify($1)).replace(/'/g, '%27'); })()" 2>&1
}

quick() {
  local a b c d e rest t x y open=
  read -r a b c d e rest </proc/stat
  {
    echo "cpu $((b + c + d + e)) $e ${rest}"
    read -r t <"$heat" && echo "temp $t"
    while read -r x y rest; do
      case $x in MemTotal: | MemAvailable:) echo "$x $y" ;; esac
    done </proc/meminfo
    df -B1 --output=size,avail / | { read -r; read -r x y; echo "disk $x $y"; }
    read -r x rest </proc/uptime && echo "up ${x%.*}"
  } | say durum
  if who; then
    open=1
    desktop "wins.map(w => { const a = C.WindowTracker.get_default().get_window_app(w);
      return [w.get_stable_sequence(), a ? a.get_name() : w.get_wm_class(), w.get_title()]; })" | say acik
  elif [ -n "$u" ]; then
    echo kilitli | say acik
  else
    echo oturum | say acik
  fi
  if [ -e $D/is ]; then
    local running code=-
    running=$(systemctl is-active tahtapilot-is)
    # Any other word, or none, may be systemd updating itself.
    case $running in inactive | failed) code=255 ;; esac
    [ ! -e $D/sonuc ] || code=$(<$D/sonuc)
    {
      cat $D/is
      echo "$code"
      if [ "$code" = - ]; then
        grep -aE '^(dl|pm)status:' $D/cikti 2>/dev/null | tail -n 1
      elif [ "$code" != 0 ]; then
        tail -n 20 $D/hata
      fi
    } | say is
  fi
  # Empty while the board's package is older than the scheduled tasks.
  t=$($TASKS status)
  [ "$t" = "$tasks" ] || { tasks=$t && echo "$t" | say gorev; }
  [ -n "$listed" ] || [ -z "$open" ] || programs
  if [ -e $T ] && [ ! -e $T.adlar ]; then
    { gunzip -c $T 2>/dev/null || cat $T; } | grep -o '"[a-z0-9][a-z0-9.+-]*": {"desktop"' | cut -d'"' -f2 >$T.adlar
    say depo <$T
    packages
  elif [ -e $T.yok ]; then
    rm -f $T.yok
    echo | say depo
  fi
}

# Which programs of the catalogue this board can install, and which it has.
packages() {
  [ -s $T.adlar ] || return 0
  LC_ALL=C xargs apt-cache policy <$T.adlar 2>/dev/null |
    awk '/^[^ ]/ { n = $1; sub(":$", "", n) }
      $1 == "Installed:" { has = $2 != "(none)" }
      $1 == "Candidate:" && $2 != "(none)" { print n, has + 0 }' | say paketler
}

programs() {
  local files found
  found=$(desktop "all.get_all().filter(a => a.get_app_info() && a.get_app_info().should_show())
    .map(a => [a.get_id(), a.get_name(), a.get_app_info().get_filename() || ''])")
  [ "${found:0:5}" = "(true" ] || return 0
  listed=1
  echo "$found" | say kurulu
  mapfile -t files < <(find /usr/share/applications /usr/local/share/applications -name '*.desktop' 2>/dev/null)
  LC_ALL=C dpkg-query -S "${files[@]}" 2>/dev/null | say sahip
}

updates() {
  {
    echo "tahtapilot $(dpkg-query -W -f '${Version}' tahtapilot)"
    echo "bekleyen $(LC_ALL=C apt-get -s upgrade --with-new-pkgs | grep -c ^Inst)"
    echo "denetim $(date -r /var/lib/apt/lists/partial '+%-d %-m %H.%M')"
    [ ! -e /run/reboot-required ] || echo "yeniden 1"
  } | say guncelleme
}

idle() { [ "$(systemctl is-active tahtapilot-is)" = inactive ]; }

# Goes on when this connection ends: a half installed package would be left
# otherwise.
job() {
  idle || return 0
  rm -rf $D && mkdir -m 700 $D && echo "$1 $2" >$D/is
  systemd-run -q --collect --unit=tahtapilot-is -E DEBIAN_FRONTEND=noninteractive -E LC_ALL=C.UTF-8 \
    -p StandardOutput=file:$D/cikti -p StandardError=file:$D/hata \
    sh -c "dpkg --configure -a; $3; echo \$? >$D/y; mv $D/y $D/sonuc"
}

act() {
  case $1 in
    kapat) desktop "win($2).map(w => w.delete(now))" >/dev/null ;;
    zorla) desktop "win($2).map(w => w.kill())" >/dev/null ;;
    ac) desktop "all.lookup_app(decodeURIComponent('$2')).open_new_window(-1)" >/dev/null ;;
    # As its own menu does: ETAP locks with lightdm, by a setting.
    kilitle) desktop "imports.misc.util.spawnCommandLine('cinnamon-screensaver-command --lock')" >/dev/null ;;
    kilitac)
      loginctl activate "$(sessions user | head -n 1)" && sleep 1
      # The login screen would stay behind, with its own X server.
      for s in $(sessions greeter); do loginctl terminate-session "$s"; done
      ;;
    # Never in the middle of an installation.
    yeniden) ! idle || systemctl reboot ;;
    kapan) ! idle || systemctl poweroff ;;
    plan) { echo "$2"; LC_ALL=C apt-get -s remove "$2" 2>/dev/null | sed -n 's/^Remv \([^ ]*\).*/\1/p'; } | say plan ;;
    kur) job kur "$2" "$APT install $2 || { $APT update && $APT install $2; }" ;;
    kaldir) job kaldir "$2" "$APT remove $2" ;;
    guncelle) job guncelle - "$APT update && $APT upgrade --with-new-pkgs && apt-get clean" ;;
    goruldu)
      # Not under an installation that began meanwhile.
      ! idle || rm -rf $D
      packages
      updates
      listed=
      # The desktop learns of new programs a moment later.
      again=2
      ;;
    gorevayar) printf '%b' "${2//%/\\x}" | $TASKS set ;;
    gorev)
      # Told again in any case: it may be over, or never have begun.
      tasks=-
      systemd-run -q --collect --unit="tahtapilot-gorev-$2" $TASKS "$2" --now
      ;;
    depo)
      (
        curl -sf -m 60 -o $T.y "$CATALOGUE" && rm -f $T.adlar && mv $T.y $T || : >$T.yok
        # The panel may be closed by now.
        kill -0 $$ || rm -f $T $T.*
      ) &
      ;;
  esac
}

main() {
  exec 3<&0 </dev/null 2>/dev/null
  trap 'rm -f $T $T.*' EXIT
  local h what arg got n=0
  again=0 listed= tasks=- heat=/sys/class/thermal/thermal_zone0/temp
  for h in /sys/class/hwmon/hwmon*; do
    case $(<"$h/name") in coretemp | k10temp) heat=$h/temp1_input ;; esac
  done
  quick
  updates
  while :; do
    read -r -t 3 -u 3 what arg
    got=$?
    if ((got == 0)); then
      act "$what" "$arg"
      # What a click changed shows a moment later.
      sleep 0.4
    elif ((got < 129)); then
      exit 0
    else
      ((again > 0 && --again == 0)) && listed=
      ((++n % 200 == 0)) && updates
    fi
    quick
  done
}

main
exit
