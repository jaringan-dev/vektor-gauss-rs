#!/usr/bin/env bash
# Parity of the recorder with the frequency count: both read the same export and must give the same totals of arms A, B, C and days with B.
# Usage: parity/record_vs_freq_count.sh [DAYS]   (default 938 = every session with stored flow since 2023-01-02; export: sql/freq_prices_1100s.sql)
set -euo pipefail
cd "$(dirname "$0")/.."
days="${1:-938}"
data="${VG_DATA_DIR:-$HOME/vg-data}/freq_prices_1100s.tsv.gz"
a=$(zcat "$data" | cargo run -q --release -p vg-record -- parity --tsv - --last "$days" | awk -F'\t' 'NR>1{a+=$2;b+=$3;c+=$4;if($3>0)d++}END{print a, b, c, d+0}')
b=$(zcat "$data" | cargo run -q --release -p vg-core --example freq_count -- - "$days" 2>/dev/null | awk -F'|' '
  /\| A flow only/{a=$3+0} /\| B PRIME/{b=$3+0; z=$7+0} /\| C technical only/{c=$3+0} END{print a, b, c, '"$days"'-z}')
echo "vg-record : A B C days_with_B = $a"
echo "freq_count: A B C days_with_B = $b"
[ "$a" = "$b" ] && echo "PARITY OK" || { echo "PARITY FAILED"; exit 1; }
