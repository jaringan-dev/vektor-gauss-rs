#!/usr/bin/env bash
# Live progress of local/export_v1.py: one bar per table being exported, speed and a rough ETA. Ctrl-C only stops the display, never the export.
#   local/export_progress.sh [DIR ...]      (default: ~/vg-data/v1 and v1d*; refreshes every 5 s; ends when the export ends)
# The bar compares the compressed bytes received so far with a ROUGH expected size (measured on earlier exports); it is an estimate, the
# line "received" is exact. Reads only local files.
DIRS=("$@"); [ ${#DIRS[@]} -gt 0 ] || DIRS=($HOME/vg-data/v1 $HOME/vg-data/v1d*)
declare -A EXPECT=( [broker_levels]=365 [broker_flows_full]=130 [broker_flows]=300 [trade_lots_daily]=45 [price_bars]=83 )   # MB, compressed, rough
bar() { local p=$1 w=30 f; ((p>100)) && p=100; f=$((p*w/100)); printf '[%s%s] %3d%%' "$(printf '#%.0s' $(seq 1 $f 2>/dev/null))" "$(printf '.%.0s' $(seq 1 $((w-f)) 2>/dev/null))" "$p"; }
declare -A last; spin='|/-\'; i=0
while :; do
  running=$(pgrep -f 'export_v1[.]py --out' | wc -l)
  clear
  echo "Ekspor data v1  $(date +%T)   proses aktif: $running   ${spin:i++%4:1}"
  echo
  for d in "${DIRS[@]}"; do
    [ -d "$d" ] || continue
    for f in "$d"/*.tsv.gz.part; do
      [ -e "$f" ] || continue
      t=$(basename "$f" .tsv.gz.part); sz=$(stat -c%s "$f"); mb=$((sz/1000000)); e=${EXPECT[$t]:-100}
      rate=0; [ -n "${last[$t]}" ] && rate=$(( (sz-${last[$t]})/5000 )); last[$t]=$sz
      eta="-"; if ((rate>0)); then left=$(( (e*1000-sz/1000)/rate )); ((left<0)) && left=0; eta="$((left/60)) mnt"; fi
      printf '%-18s %s  %5d MB diterima  %5d KB/s  sisa ~%s\n' "$t" "$(bar $((sz*100/(e*1000000))))" "$mb" "$rate" "$eta"
    done
    for m in "$d"/MANIFEST.tsv; do [ -e "$m" ] && awk -F'\t' 'NR>1 && $1!="table"{printf "SELESAI  %-18s %12s baris %8.1f MB\n",$1,$2,$3/1e6}' "$m"; done
  done
  echo; echo "(bar = perkiraan kasar; angka 'diterima' pasti. Ctrl-C hanya menutup tampilan ini.)"
  [ "$running" -eq 0 ] && { echo; echo "Tidak ada proses ekspor yang berjalan."; break; }
  sleep 5
done
