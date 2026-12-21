#!/bin/sh
timeout 15 sh -c '
  d=$(mktemp -d) || exit 1
  trap '"'"'rm -rf "$d"'"'"' EXIT
  trap "exit 1" TERM
  mkfifo "$d/in" "$d/out" || exit 1
  /opt/tahtapilot/bin/tahtapilot-yonetim <"$d/in" >"$d/out" &
  pid=$!
  exec 3>"$d/in"
  printf "%s\n" '"'"'{"id":1,"do":"show.message","with":{"text":"Bu tahta “Tahta ekranı” programında görünüyor. Kod: @KOD@","stays":false}}'"'"' >&3
  while IFS= read -r line; do
    case "$line" in
      *'"'"'"id":1'"'"'*|*'"'"'"id": 1'"'"'*) printf "%s\n" "$line"; break ;;
    esac
  done <"$d/out"
  exec 3>&-
  wait "$pid" 2>/dev/null || true
'
