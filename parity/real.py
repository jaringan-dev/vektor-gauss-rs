"""Compare Rust, Python and the stored production values on exported market rows. Run from this folder:
    PYTHONPATH=<vektor-gauss-idx>/src python3 real.py <export.tsv>

The export is psql text output: sections marked '#price', '#flows', '#levels', '#done', '#stored', '#end', with
\\N for NULL. It holds feed data: keep it out of the repository.
"""

import collections
import sys
from datetime import date
from decimal import Decimal

from compare import expected, matches, run_rust
from vg.engine import scoring as sc


def read(path):
    parts, name = collections.defaultdict(list), None
    with open(path) as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("#"):
                name = line[1:]
            else:
                parts[name].append([None if v == "\\N" else v for v in line.split("\t")])
    assert name == "end", "export is truncated"
    return parts


def dec(v):
    return None if v is None else Decimal(v)


class Cur:
    def __init__(self, price, flows, levels, done):
        self.rows, self.sql = (price, flows, levels, done), ""

    def execute(self, sql, params=None):
        self.sql = sql

    def fetchone(self):
        return None if self.rows[0] is None else (self.rows[0],)

    def fetchall(self):
        return self.rows[1 if "broker_flows" in self.sql else 2 if "broker_levels" in self.sql else 3]


def stored_values(day, case):
    """The 11 scoring columns Python would store for this ticker-day (SCORING_COLUMNS order)."""
    s = sc.score_ticker(Cur(*case[1:]), "X", day)
    b, a, d = s.bandar, s.aggressor, s.divergence
    return [b and b.bpi3, b and b.bpi5, b and b.overlap3, a and a.haka_share, a and a.ratio, a and a.coverage,
            d and d.retail[0], d and d.retail[1], d and d.foreign_institutions[0], d and d.foreign_institutions[1],
            d and d.state]


def agrees(stored, computed):
    """The database rounds to the column's scale, so compare at the number of decimals it kept."""
    if stored is None or computed is None:
        return stored is None and computed is None
    if isinstance(computed, str):
        return stored == computed
    places = -Decimal(stored).as_tuple().exponent
    return abs(Decimal(repr(float(computed))) - Decimal(stored)) <= Decimal(1).scaleb(-places)


def main():
    parts = read(sys.argv[1])
    rows = {k: collections.defaultdict(list) for k in ("flows", "levels", "done")}
    for r in parts["flows"]:
        rows["flows"][r[0], r[1]].append((r[2], dec(r[3]), dec(r[4]), dec(r[5])))
    for r in parts["levels"]:
        rows["levels"][r[0], r[1]].append((r[2], r[3], dec(r[4])))
    for r in parts["done"]:
        rows["done"][r[0], r[1]].append((r[2], dec(r[3]), dec(r[4]), dec(r[5])))
    price = {(r[0], r[1]): dec(r[2]) for r in parts["price"]}
    keys = sorted(price.keys() | rows["flows"].keys() | rows["levels"].keys() | rows["done"].keys())
    cases = [(date.fromisoformat(k[0]), price.get(k), rows["flows"].get(k, []), rows["levels"].get(k, []),
              rows["done"].get(k, [])) for k in keys]

    stats, bad = collections.Counter(), []
    for key, case, got in zip(keys, cases, run_rust(cases)):
        want = expected(case)
        stats["bandar"] += "nobandar" not in want
        stats["aggressor"] += "noaggr" not in want
        stats["divergence"] += "nodiv" not in want
        if not matches(case, want, got):
            bad.append((key, want, got))
    days = sorted({k[0] for k in keys})
    print(f"sesi={len(days)} ({days[0]} s/d {days[-1]}) saham-hari={len(cases)}")
    print(f"Rust vs Python: beda={len(bad)}  terhitung: {dict(stats)}")
    for b in bad[:3]:
        print(b)

    # Python on today's rows against what the nightly run stored, only where it stored something
    columns = sc.SCORING_COLUMNS
    by_key = dict(zip(keys, cases))
    checked, diff = 0, collections.defaultdict(list)
    for r in parts["stored"]:
        key, stored = (r[0], r[1]), r[2:]
        if key not in by_key or all(v is None for v in stored):
            continue
        checked += 1
        for col, old, new in zip(columns, stored, stored_values(by_key[key][0], by_key[key])):
            if not agrees(old, new):
                diff[col].append((key, old, new))
    print(f"Python vs nilai tersimpan: saham-hari dicek={checked}")
    for col in columns:
        if diff[col]:
            per_day = collections.Counter(k[0] for k, _, _ in diff[col])
            print(f"  {col}: beda={len(diff[col])} tanggal={dict(sorted(per_day.items()))} contoh={diff[col][0]}")
    if not any(diff.values()):
        print("  semua kolom sama")


if __name__ == "__main__":
    main()
