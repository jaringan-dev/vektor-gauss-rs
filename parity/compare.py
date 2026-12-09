"""Compare vg-core with the Python scoring on random inputs. Run from this folder after `cargo build --release`:
    PYTHONPATH=<vektor-gauss-idx>/src python3 compare.py <cases> <seed>      (needs psycopg installed; no database is used)
"""
import random, subprocess, sys, math, collections
from datetime import date
from vg.engine import scoring as sc

FOREIGN = ["AK","KZ","YU","ML","DB","RX","ZP","BK","BB","DR","MS","CG","CS","AI","DP"]
RETAIL = ["YP","XL","XC","PD","AG","CP"]
CODES = FOREIGN + RETAIL + [f"Q{i}" for i in range(40)]
DAYS = [date(2023,1,1), date(2023,1,2), date(2023,10,10), date(2023,10,11), date(2026,11,5)]

class Cur:
    def __init__(s, price, flows, levels, done): s.t=(price,flows,levels,done); s.q=""
    def execute(s, sql, params=None): s.q=sql
    def fetchone(s): return None if s.t[0] is None else (s.t[0],)
    def fetchall(s):
        return s.t[1] if "FROM broker_flows" in s.q else s.t[2] if "FROM broker_levels" in s.q else s.t[3]

def val(rng, scale, missing=0.06):
    r = rng.random()
    if r < missing: return None
    if r < missing + 0.03: return 0.0
    if scale == "tie": return float(rng.randint(1,4) * 1_000_000)
    if scale == "frac": return rng.random() * 1e9
    return float(rng.randint(1, 5_000) * 1_000_000)

def case(rng):
    scale = rng.choice(["int","int","tie","frac"])
    day = rng.choice(DAYS)
    n_b = rng.choice([0,1,3,8,24,25,25,30]); n_s = rng.choice([0,1,3,8,24,25,25,30])
    levels = [("B",c,val(rng,scale)) for c in rng.sample(CODES,n_b)] + [("S",c,val(rng,scale)) for c in rng.sample(CODES,n_s)]
    rng.shuffle(levels)
    flows=[]
    for c in rng.sample(CODES, rng.choice([0,1,5,20])):
        b, s = val(rng,scale), val(rng,scale)
        flows.append((c,b,s,None if b is None or s is None else b-s))
    done=[(rng.choice(["RG","RG","NG","TN"]), val(rng,"int"), val(rng,"int",0.2), val(rng,"int",0.2)) for _ in range(rng.choice([0,1,4,12]))]
    total = sum(v for *_, v in levels if v) or 1e9
    price = rng.choice([None, 0.0, total*0.05, total*0.5, total, total*3, total*3, total*40])
    return day, price, flows, levels, done

def t(v): return "-" if v is None else repr(float(v))

def expected(c):
    day, price, flows, levels, done = c
    s = sc.score_ticker(Cur(price, flows, levels, done), "X", day)
    o=[]
    b=s.bandar
    o += ["nobandar"] if b is None else [b.day_value,b.cr3_buy,b.cr5_buy,b.cr3_sell,b.cr5_sell,b.bpi3,b.bpi5,b.top_buyer,b.top_seller,b.overlap3,b.n_buy_rungs,b.n_sell_rungs]
    n=s.net_buyers
    o += ["nonet"] if n is None else [n.cr1,n.cr3,n.cr5,n.n_net_buyers,n.total_net_buying]
    a=s.aggressor
    o += ["noaggr"] if a is None else [a.qty,a.haka_qty,a.haki_qty,a.unclassified_qty,a.haka_share,a.ratio,a.coverage,a.price_levels]
    d=s.divergence
    o += ["nodiv"] if d is None else [*d.retail,*d.foreign_institutions,*d.other,*d.gap,d.state]
    o += [(s.missing.get(k) or "-").replace(" ","_") for k in ("net_buyers","bandar","aggressor","divergence")]
    return o

def same(want, got, scale):
    if want is None: return got == "-"
    if isinstance(want, str): return want == got
    if isinstance(want, int): return got == str(want)
    try: g = float(got)
    except ValueError: return False
    # relative 1e-9; the second term only absorbs rounding noise around zero for fractional inputs
    return math.isclose(want, g, rel_tol=1e-9, abs_tol=1e-9 * scale)

def run_rust(cases):
    """Feed the cases to the Rust binary; one list of fields per case."""
    lines = []
    for day, price, flows, levels, done in cases:
        lines.append(f"C {day.year} {day.month} {day.day} {t(price)}")
        lines += [f"F {c} {t(b)} {t(s)} {t(n)}" for c, b, s, n in flows]
        lines += [f"L {s} {c} {t(v)}" for s, c, v in levels]
        lines += [f"D {b} {t(q)} {t(h)} {t(k)}" for b, q, h, k in done]
        lines.append("E")
    out = subprocess.run(["target/release/parity"], input="\n".join(lines) + "\n", capture_output=True, text=True, check=True)
    got = [line.split(" ") for line in out.stdout.splitlines()]
    assert len(got) == len(cases)
    return got


def matches(case_, want, got):
    mag = max([abs(float(v)) for *_, v in case_[3] if v] or [1.0])
    near_zero = lambda w: mag if abs(w if isinstance(w, float) else 0) < 1e-6 * mag else 0
    return len(want) == len(got) and all(same(w, g, near_zero(w)) for w, g in zip(want, got))


def main():
    rng = random.Random(int(sys.argv[2]))
    cases = [case(rng) for _ in range(int(sys.argv[1]))]
    bad = []
    stats = collections.Counter()
    for i, (c, got) in enumerate(zip(cases, run_rust(cases))):
        want = expected(c)
        if not matches(c, want, got):
            bad.append((i, want, got))
        stats["bandar"] += "nobandar" not in want
        stats["aggressor"] += "noaggr" not in want
        stats["divergence"] += "nodiv" not in want
        for st in ("retail_buying_institutions_selling", "retail_selling_institutions_buying", "both_buying",
                   "both_selling", "indeterminate"):
            stats[st] += st in want
    print(f"kasus={len(cases)} beda={len(bad)}", dict(stats))
    for b in bad[:3]:
        print(b)


if __name__ == "__main__":
    main()
