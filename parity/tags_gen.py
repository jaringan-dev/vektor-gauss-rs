"""Writes crates/vg-core/tests/fixtures/tags_parity.json: random cases run through the PRODUCTION Python
`_components` + `_classify` (vektor-gauss-idx, read only, no database). Run with PYTHONPATH=<idx>/src and a venv that has
the production dependencies. Usage: tags_gen.py OUT.json [N] [SEED]"""
import json, random, sys
from datetime import date, timedelta

import vg.engine as E

OUT = sys.argv[1]
N = int(sys.argv[2]) if len(sys.argv) > 2 else 600
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 7)

BAR_FIELDS = ["close", "prev", "high", "low", "volume", "value", "fbuy", "fsell", "nonreg_value", "frequency",
              "bid_volume", "offer_volume", "tradable_shares", "listed_shares"]
EXT_FLOAT = ["foreign_float2_5d", "bkr_foreign_net_d0", "bkr_foreign_net_lo", "bkr_foreign_net_hi",
             "bkr_foreign_inst_net", "bkr_dom_retail_net", "bkr_cr1", "bkr_top_buyer_ticket", "bpi3",
             "retail_net_lo", "finst_net_lo", "ksei_inst_d3m", "ksei_indiv_d3m", "ksei2_inst_d3m", "ksei2_indiv_d3m",
             "foreign_float_5d_override"]
TRENDS = ["nodata", "up", "down", "flat"]
OUT_FLOAT = ["close", "atr14", "price_chg_5d", "nff_d0", "nff_w1", "nff_w2", "nff_w3", "nff_w4", "vol_surge",
             "rs_ihsg_5d", "rs_ihsg_10d", "rs_ihsg_20d", "nonreg_ratio", "avg_ticket", "avg_ticket_z", "bid_offer_imb",
             "float_ratio", "foreign_float_5d", "foreign_net_shares_5d", "day_value"]
OUT_INT = ["foreign_consistency_10d"]


def maybe(p, v):
    return None if rnd.random() < p else v


def make_bar(d, base, tier_zero_bias):
    px = base * rnd.uniform(0.97, 1.03)
    vol = rnd.choice([0, 0, None]) if rnd.random() < 0.06 else rnd.randint(1, 5_000_000) * 100
    val = None if vol in (None, 0) and rnd.random() < 0.5 else (vol or 0) * px
    hi, lo = px * rnd.uniform(1.0, 1.04), px * rnd.uniform(0.96, 1.0)
    if vol == 0 and rnd.random() < 0.7:
        hi = lo = 0.0
    b = dict(close=maybe(0.03, px), prev=maybe(0.05, px * rnd.uniform(0.99, 1.01)), high=maybe(0.03, hi),
             low=maybe(0.03, lo), volume=vol, value=val,
             fbuy=maybe(0.08, rnd.random() * (vol or 1) * 0.5), fsell=maybe(0.08, rnd.random() * (vol or 1) * 0.5),
             nonreg_value=maybe(0.1, (val or 0) * rnd.choice([0.0, 0.05, 0.3])),
             frequency=maybe(0.1, float(rnd.randint(5, 2000))), bid_volume=maybe(0.2, rnd.randint(0, 10**6) * 1.0),
             offer_volume=maybe(0.2, rnd.randint(0, 10**6) * 1.0),
             tradable_shares=maybe(0.15, rnd.choice([1e9, 5e8, 2e10])), listed_shares=maybe(0.15, rnd.choice([1e9, 2e10])),
             source_tier=0 if rnd.random() < tier_zero_bias else rnd.choice([1, 3]))
    return b


cases = []
for i in range(N):
    n = rnd.choice([1, 3, 6, 11, 16, 21, 26, 26, 26, 26])
    start = date(2026, 6, 1) + timedelta(days=rnd.randint(0, 120))
    cal = []
    d = start
    while len(cal) < n:
        if d.weekday() < 5:
            cal.append(d)
        d += timedelta(days=1)
    base = rnd.choice([50.0, 300.0, 2500.0])
    trend = rnd.choice([-0.01, 0.0, 0.01])
    bars = {}
    for j, d in enumerate(cal):
        if j < n - 1 and rnd.random() < 0.04:
            continue
        b = make_bar(d, base * (1 + trend) ** j, 0.8)
        if rnd.random() < 0.03:  # reference-price reset (split/bonus)
            b["prev"] = (b["close"] or base) * rnd.choice([0.5, 2.0, 0.1])
            b["source_tier"] = 0
        bars[d] = b
    if rnd.random() < 0.1:
        bars.pop(cal[-1], None)
    ihsg = {d: 7000 * (1 + 0.001 * k) for k, d in enumerate(cal) if rnd.random() < 0.95}
    if rnd.random() < 0.05 and cal:
        ihsg[cal[0]] = 0.0
    share_change = rnd.random() < 0.08
    ext = {k: maybe(0.5, rnd.uniform(-0.25, 0.25)) for k in EXT_FLOAT}
    ext["bkr_top_buyer_ticket"] = maybe(0.4, rnd.choice([0, 1e7, 8e7]))
    ext["bkr_cr1"] = maybe(0.4, rnd.uniform(0, 0.8))
    ext["bpi3"] = maybe(0.4, rnd.uniform(-0.3, 0.4))
    ext["bkr_foreign_net_lo"] = maybe(0.4, rnd.uniform(-0.3, 0.2) * 1e9)
    ext["bkr_foreign_net_hi"] = None if ext["bkr_foreign_net_lo"] is None else ext["bkr_foreign_net_lo"] + rnd.uniform(0, 0.2) * 1e9
    ext["bkr_foreign_net_d0"] = maybe(0.4, rnd.uniform(-0.3, 0.3) * 1e9)
    ext["bkr_foreign_inst_net"] = maybe(0.4, rnd.uniform(-0.1, 0.3) * 1e9)
    ext["bkr_dom_retail_net"] = maybe(0.4, rnd.uniform(-0.1, 0.3) * 1e9)
    ext["retail_net_lo"] = maybe(0.4, rnd.uniform(-0.1, 0.3) * 1e9)
    ext["finst_net_lo"] = maybe(0.4, rnd.uniform(-0.1, 0.3) * 1e9)
    ext["foreign_float2_5d"] = maybe(0.5, rnd.uniform(-0.01, 0.03))
    ext["ksei_inst_d3m"] = maybe(0.5, rnd.uniform(-0.02, 0.02))
    ext["ksei_indiv_d3m"] = maybe(0.5, rnd.uniform(-0.02, 0.02))
    ext["ksei2_inst_d3m"] = maybe(0.5, rnd.uniform(-0.02, 0.02))
    ext["ksei2_indiv_d3m"] = maybe(0.5, rnd.uniform(-0.02, 0.02))
    del ext["foreign_float_5d_override"]
    ext["bpi_overlap3"] = maybe(0.3, rnd.randint(0, 3))
    ext["disclosure_5d"] = maybe(0.3, rnd.randint(0, 8))
    ext["disclosure_20d"] = maybe(0.3, rnd.randint(0, 12))
    ext["bkr_top_buyer_inv_rising"] = rnd.choice([None, True, False])
    for f in ["insider_akum", "insider_dist", "substantial_akum", "substantial_dist", "insider2_akum", "insider2_dist",
              "substantial2_akum", "substantial2_dist"]:
        ext[f] = rnd.random() < 0.08
    for f in ["ksei_foreign_trend_3m", "ksei2_foreign_trend"]:
        ext[f] = rnd.choice(TRENDS)

    pybars = {d: E._Bar(d=d, **b) for d, b in bars.items()}
    c = E._components("X", cal, pybars, ihsg, share_change)
    exp = None
    if c is not None:
        for k, v in ext.items():
            setattr(c, k, v)
        tags = E._classify(c)
        exp = {k: getattr(c, k) for k in OUT_FLOAT + OUT_INT}
        exp.update(tags=tags, quadrant=c.quadrant, data_flags=list(c.data_flags))
    cases.append(dict(
        cal=[d.isoformat() for d in cal],
        bars={d.isoformat(): b for d, b in bars.items()},
        ihsg={d.isoformat(): v for d, v in ihsg.items()},
        share_change=share_change, ext=ext, expect=exp))

json.dump(cases, open(OUT, "w"), separators=(",", ":"))
used = [c for c in cases if c["expect"]]
from collections import Counter
t = Counter(x for c in used for x in c["expect"]["tags"])
print(len(cases), "cases,", len(used), "traded;", len(t), "distinct tags fired:", dict(t))
