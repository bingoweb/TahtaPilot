# Runs on a board as root, through the lab: lets the owner's computer in by SSH.
export DEBIAN_FRONTEND=noninteractive
# The TahtaPilot package brings both. Without its SSH settings the server would
# listen to the classroom's network.
if [ ! -x /opt/tahtapilot/bin/tahtapilot-yonetim ] ||
  ! grep -qx "ListenAddress 127.0.0.1" /etc/ssh/sshd_config.d/tahtapilot.conf 2>/dev/null; then
  echo "TP:eksik surum"
  exit 3
fi
missing() {
  for p in openssh-server x11vnc ffmpeg netcat-openbsd pulseaudio-utils; do
    [ "$(dpkg-query -W -f='${db:Status-Status}' "$p" 2>/dev/null)" = installed ] || printf ' %s' "$p"
  done
}
# Not `tahtapilot-hazirlik`: the package ships a unit of that name (the morning
# preparation, card 5.23), and systemd refuses a transient unit with its name.
unit=tahtapilot-kurulum
log=/run/$unit.log
working() { systemctl is-active --quiet $unit.service; }
need=$(missing)
if [ -n "$need" ] && ! working; then
  case "$need" in *openssh-server*) touch /run/$unit.ssh ;; esac
  # A unit of its own that writes to a file: neither the end of this command
  # nor a pipe without a reader may stop dpkg halfway.
  systemd-run --quiet --collect --unit=$unit -p StandardOutput=file:$log -p StandardError=file:$log \
    --setenv=DEBIAN_FRONTEND=noninteractive /bin/sh -c "
    dpkg --configure -a
    apt-get -q -o DPkg::Lock::Timeout=600 update
    apt-get -q -y -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confold --no-remove install $need"
fi
# The board ends this command after 300 seconds; the computer asks again.
tries=0
while working; do
  tries=$((tries + 1))
  if [ $tries -gt 85 ]; then
    echo "TP:eksik suruyor"
    exit 7
  fi
  sleep 3
done
if [ -n "$(missing)" ]; then
  tail -n 15 $log 2>/dev/null
  echo "TP:eksik paket"
  exit 4
fi
mkdir -p /run/sshd
# No key goes in while the server would be open to the network.
listens=$(sshd -T 2>/dev/null | grep -i '^listenaddress ')
if [ -z "$listens" ] || echo "$listens" | grep -qvF -e ' 127.0.0.1:22' -e ' [::1]:22' ||
  systemctl is-active --quiet ssh.socket; then
  # A server that came with this preparation does not stay open either.
  [ ! -e /run/$unit.ssh ] || systemctl disable --quiet --now ssh.socket ssh.service
  echo "TP:eksik acik"
  exit 5
fi
systemctl enable --quiet ssh.service
systemctl restart ssh.service || exit 6
keys=/root/.ssh/authorized_keys
key='@KEY@'
install -d -m 700 /root/.ssh
touch "$keys"
chmod 600 "$keys"
if ! grep -qF "$key" "$keys"; then
  [ -z "$(tail -c 1 "$keys")" ] || echo >> "$keys"
  echo "$key tahta-ekrani" >> "$keys"
fi
systemctl start tahtapilot-vnc.socket
echo "TP:anahtar $(cat /etc/ssh/ssh_host_ed25519_key.pub)"
