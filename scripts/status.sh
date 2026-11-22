#!/usr/bin/env bash
# System resources for the follow-up report (read-only). Alerts: memory < 1 GB, disk > 90 %, load > cores, orphans.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cores=$(nproc)
echo "Ressources système — $(date '+%Y-%m-%d %H:%M')"
read -r l1 l5 l15 _ < /proc/loadavg
echo "  CPU     : charge $l1 / $l5 / $l15 (1/5/15 min) sur $cores cœurs"
free -m | awk '/^Mem:/  {printf "  Mémoire : %d / %d Mo utilisés, %d Mo disponibles\n", $3, $2, $7}
               /^Swap:/ {printf "  Swap    : %d / %d Mo\n", $3, $2}'
df -h "$ROOT" | awk 'NR==2 {printf "  Disque  : %s / %s utilisés (%s), %s libres\n", $3, $2, $5, $4}'
[ -d "$ROOT/target" ] && echo "  target/ : $(du -sh "$ROOT/target" 2>/dev/null | cut -f1)"
for p in cargo rustc blastem Xvfb docker; do n=$(pgrep -c -x "$p"); echo "  $(printf '%-8s' "$p"): ${n:-0} processus"; done
orph=$(ps -eo pid,ppid,etimes,comm | awk '$4=="blastem" && $2==1 && $3>600 {n++} END {print n+0}')
echo "  Orphelins blastem (> 10 min, parent init) : $orph"
alerts=()
avail=$(free -m | awk '/^Mem:/ {print $7}'); [ "$avail" -lt 1024 ] && alerts+=("mémoire disponible < 1 Go")
use=$(df "$ROOT" | awk 'NR==2 {gsub("%","",$5); print $5}'); [ "$use" -gt 90 ] && alerts+=("disque à $use %")
awk -v l="$l5" -v c="$cores" 'BEGIN {exit !(l > c)}' && alerts+=("charge 5 min $l5 > $cores cœurs")
[ "$orph" -gt 0 ] && alerts+=("$orph BlastEm orphelins")
if [ ${#alerts[@]} -eq 0 ]; then echo "  Alertes : aucune"; else printf '  ALERTE : %s\n' "${alerts[@]}"; fi
