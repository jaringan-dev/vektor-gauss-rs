#!/usr/bin/env bash
# The evaluation code of vg-record must measure exactly like the frozen examples/final_test.rs. Both run on the same exploration range
# (2023-2024, BEFORE the sealed period; neither loads data from 2025 on) and every table row must be identical.
# Usage: parity/eval_vs_final_test.sh [FROM TO]    (default 2023-01-02 2024-12-31; export: sql/freq_prices_1100s.sql)
set -euo pipefail
cd "$(dirname "$0")/.."
from="${1:-2023-01-02}"; to="${2:-2024-12-31}"
data="${VG_DATA_DIR:-$HOME/vg-data}/freq_prices_1100s.tsv.gz"
a=$(zcat "$data" | cargo run -q --release -p vg-record -- eval --explore --tsv - --from "$from" --to "$to" 2>/dev/null | grep '^| ' | sed 's/ *| */|/g')
b=$(zcat "$data" | cargo run -q --release -p vg-core --example final_test -- - "$from" "$to" 2>/dev/null | grep '^| ' | sed 's/ *| */|/g')
[ -n "$a" ] || { echo "no output from vg-record"; exit 1; }
if [ "$a" = "$b" ]; then echo "PARITY OK ($(echo "$a" | wc -l) table rows identical, $from .. $to)"; else echo "PARITY FAILED"; diff <(echo "$a") <(echo "$b") || true; exit 1; fi
