#!/bin/sh
for key in model serial; do
  case "$key" in
    model) file=/sys/class/dmi/id/product_name ;;
    serial) file=/sys/class/dmi/id/product_serial ;;
  esac
  value=$(cat "$file" 2>/dev/null || true)
  printf 'TP:%s %s\n' "$key" "$value"
done
address=$(ip -4 -o address show scope global 2>/dev/null | awk 'NR == 1 { split($4, a, "/"); print a[1] }')
printf 'TP:address %s\n' "$address"
