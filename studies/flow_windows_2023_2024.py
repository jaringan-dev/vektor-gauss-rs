"""Flow measures over 1, 3 and 5 sessions for every ticker-day of 2023-2024, using the PRODUCTION `window_score` (read only import).
Output (TSV, no header): date, ticker, bpi_1, ov_1, bpi_3, ov_3, bpi_5, ov_5 ; empty cell = None (not enough sessions with data).
2025 and later are sealed: dropped at load time. Usage (venv with the production dependencies):
    PYTHONPATH=<vektor-gauss-idx>/src python3 flow_windows_2023_2024.py OUT.tsv
Inputs in VG_DATA_DIR (default ~/vg-data): broker_levels_full.tsv.gz and freq_prices_1100s.tsv.gz."""
import gzip, os, sys
from collections import defaultdict
from datetime import date
from vg.web.bpi_window import window_score

DATA = os.environ.get("VG_DATA_DIR", os.path.expanduser("~/vg-data"))
SEALED_FROM = "2025-01-01"
WINDOWS = [(1, 1), (3, 2), (5, 4)]          # (sessions, min sessions with data); 5/4 are the production defaults
d2 = lambda s: date.fromisoformat(s)

cal, value, section = [], {}, None
with gzip.open(f"{DATA}/freq_prices_1100s.tsv.gz", "rt") as f:
    for ln in f:
        if ln[0] == "#": section = ln.strip()[1:]; continue
        p = ln.rstrip("\n").split("\t")
        if p[0] >= SEALED_FROM: continue
        if section == "cal": cal.append(d2(p[0]))
        elif section == "price" and p[7] != "\\N": value[(p[0], p[1])] = float(p[7])
cal.sort(); idx = {d: i for i, d in enumerate(cal)}

lad = defaultdict(lambda: defaultdict(lambda: ([], [])))     # ticker -> date -> (buys, sells)
n = 0
with gzip.open(f"{DATA}/broker_levels_full.tsv.gz", "rt") as f:
    on = False
    for ln in f:
        if ln[0] == "#":
            on = ln.strip() == "#levels"; continue
        if not on: continue
        if ln[:10] >= SEALED_FROM: break                      # ordered by session_date
        p = ln.split("\t")
        d = d2(p[0]); (lad[p[1]][d][0] if p[2] == "B" else lad[p[1]][d][1]).append((p[4], float(p[5]))); n += 1
print("ladder rows loaded (before the seal):", n, "tickers:", len(lad), file=sys.stderr)

fmt = lambda v: "" if v is None else repr(v)
out = open(sys.argv[1], "w")
rows = 0
for t, days in lad.items():
    for d in sorted(days):
        i = idx.get(d)
        if i is None: continue
        cells = []
        for n_w, min_d in WINDOWS:
            win = {}
            for j in range(max(0, i - n_w + 1), i + 1):
                dj = cal[j]
                if dj in days:
                    b, s = days[dj]; win[dj] = (b, s, value.get((dj.isoformat(), t)))
            w = window_score(win, n_window=n_w, min_days=min_d)
            cells += [fmt(w.bpi3), "" if w.overlap3 is None else str(w.overlap3)]
        out.write("\t".join([d.isoformat(), t] + cells) + "\n"); rows += 1
out.close(); print("rows written:", rows, file=sys.stderr)
