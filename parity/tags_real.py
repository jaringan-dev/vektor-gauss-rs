"""Prepares the inputs of every ticker-session in an sql/parity_tags_20s.sql export for tests/real_tags.rs.
Usage: tags_real.py EXPORT.tsv OUT.json

This script does what the SQL of `compute_day` does (which month-end rows were available, the free-float rule, the
disclosure counts, per-ticker slicing); the Rust test does the arithmetic and compares with what production STORED
(`signal_components`, `signal_log`). The output holds feed data: keep it out of the repository."""
import collections, json, sys
from datetime import date, datetime, timedelta

KSEI_LAG = 7
FF_AGE = 75
REF_JUMP = 0.02


def unesc(v):
    if "\\" not in v:
        return v
    out, i = [], 0
    while i < len(v):
        if v[i] == "\\" and i + 1 < len(v):
            out.append({"t": "\t", "n": "\n", "r": "\r", "\\": "\\"}.get(v[i + 1], v[i + 1]))
            i += 2
        else:
            out.append(v[i])
            i += 1
    return "".join(out)


def read(path):
    parts, name = collections.defaultdict(list), None
    with open(path) as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("#") and line[1:].isalpha():
                name = line[1:]
            else:
                parts[name].append([None if v == "\\N" else unesc(v) for v in line.split("\t")])
    assert name == "end", "export is truncated"
    return parts


def fl(v):
    return None if v is None else float(v)


def d(s):
    return date.fromisoformat(s)


X = read(sys.argv[1])
s_lo, smax, d_lo = [d(x) for x in X["window"][0][0].split(" ")]
CAL = sorted(d(r[0]) for r in X["cal"])
IHSG = {r[0]: float(r[1]) for r in X["ihsg"] if r[1] is not None}

BARS = collections.defaultdict(dict)  # ticker -> iso date -> [close, prev, high, low, volume, value, fbuy, fsell, nonreg, freq, bid, offer, tradable, listed, tier]
for r in X["price"]:
    BARS[r[1]][r[0]] = [fl(v) for v in r[2:16]] + [int(r[16]) if r[16] is not None else 0]

SESSIONS = [c for c in CAL if c >= s_lo]
CORP = collections.defaultdict(list)
for t, ex, ratio, notes in X["corp"]:
    CORP[t].append(d(ex))
FSUM = collections.defaultdict(dict)
for t, sd, v in X["fsum"]:
    FSUM[t][sd] = float(v)
FLOWS = collections.defaultdict(list)  # (iso date, ticker)
for sd, t, code, sf, net, buy, freq, sell in X["flows"]:
    FLOWS[(sd, t)].append(dict(code=code, sf=sf, net=fl(net), buy=fl(buy), freq=fl(freq), sell=fl(sell)))
LEVELS = collections.defaultdict(list)
for sd, t, side, code, val in X["levels"]:
    LEVELS[(sd, t)].append(dict(side=side, code=code, val=fl(val)))
INV = collections.defaultdict(lambda: collections.defaultdict(list))  # ticker -> code -> [(date, cum)]
for sd, t, code, cum in X["inv"]:
    INV[t][code].append((sd, fl(cum)))
OWN = collections.defaultdict(list)
for t, me, detail, li, lin, ft, sp, fetched in X["ownership"]:
    OWN[t].append(dict(month_end=d(me), detail=json.loads(detail) if detail else None, li=fl(li), lin=fl(lin), ft=fl(ft),
                       sp=fl(sp), fetched=datetime.fromisoformat(fetched)))
FF = collections.defaultdict(list)
for t, me, shares, consistent, first in X["freefloat"]:
    FF[t].append((d(me), fl(shares), consistent == "t", datetime.fromisoformat(first) if first else None))
DFIL = collections.defaultdict(list)
for t, fd in X["dfil"]:
    DFIL[t].append(d(fd))
DHOLD = collections.defaultdict(list)
for fd, t, ins, direction, b, a, purpose, ttype in X["dhold"]:
    DHOLD[(fd, t)].append(dict(is_insider=ins == "t", direction=direction, shares_before=fl(b), shares_after=fl(a),
                               purpose=purpose, transaction_type=ttype))
STORED = {(r[0], r[1]): r[2:] for r in X["stored"]}
TAGS = collections.defaultdict(list)
for sd, t, tag in X["tags"]:
    TAGS[(sd, t)].append(tag)

STORED_COLS = ["close", "atr14", "price_chg_5d", "nff_d0", "nff_w1", "nff_w2", "nff_w3", "nff_w4", "foreign_consistency_10d",
               "vol_surge", "rs_ihsg_5d", "rs_ihsg_10d", "rs_ihsg_20d", "nonreg_ratio", "ksei_foreign_trend_3m",
               "ksei_retail_trend_3m", "quadrant", "data_flags", "ksei_foreign_d3m", "ksei_inst_d3m", "ksei_indiv_d3m",
               "avg_ticket", "avg_ticket_z", "bid_offer_imb", "float_ratio", "foreign_float_5d", "disclosure_5d",
               "disclosure_20d", "bkr_foreign_net_d0", "bkr_foreign_net_5d", "bkr_cr3", "bkr_foreign_inst_net",
               "bkr_dom_retail_net", "bkr_cr1", "bkr_top_buyer", "bkr_foreign_net_lo", "bkr_foreign_net_hi", "bpi3", "bpi5",
               "bpi_overlap3", "aggr_haka_share", "aggr_ratio", "aggr_coverage", "retail_net_lo", "retail_net_hi",
               "finst_net_lo", "finst_net_hi", "retail_div_state"]
TEXT = {"ksei_foreign_trend_3m", "ksei_retail_trend_3m", "quadrant", "data_flags", "bkr_top_buyer", "retail_div_state"}


def rust_detail(det):
    try:
        loc, fgn = det["local"], det["foreign"]
        return dict(local_total=float(loc["TOTAL"]), foreign_total=float(fgn["TOTAL"]), local_id=float(loc.get("ID", 0.0)))
    except (TypeError, KeyError, ValueError):
        return None


def ksei_row(o):
    det = o["detail"]
    return dict(detail=rust_detail(det) if det is not None else None, local_individual=o["li"], local_institution=o["lin"],
                foreign_total=o["ft"], scripless_pct=o["sp"])


def free_float(t, s):
    """The SQL of `_free_float`, over the exported rows (bars start at d_lo; see the limits in the report)."""
    cutoff = datetime.combine(s + timedelta(days=1), datetime.min.time()) + timedelta(hours=8)
    c = [r for r in FF[t] if r[2] and r[0] < s and r[0] >= s - timedelta(days=FF_AGE) and r[3] is not None and r[3] <= cutoff]
    if not c:
        return None
    me, shares = max(c, key=lambda r: r[0])[:2]
    if not shares or shares <= 0:
        return None
    dates = sorted(x for x in BARS[t] if me - timedelta(days=10) < d(x) <= s)
    pc = None
    for x in dates:
        b = BARS[t][x]
        if d(x) > me and b[14] == 0 and pc and pc > 0 and b[1] and b[1] > 0 and abs(b[1] / pc - 1) > REF_JUMP:
            return None
        pc = b[0]
    return shares


cases = []
for s in SESSIONS:
    si = s.isoformat()
    cal = [c for c in CAL if c <= s][-26:]
    cali = [c.isoformat() for c in cal]
    lo5 = cal[-5] if len(cal) >= 5 else cal[0]
    lo20 = cal[-20] if len(cal) >= 20 else cal[0]
    for t, bars in BARS.items():
        if si not in bars:
            continue
        own = sorted((o for o in OWN[t] if o["month_end"] <= s), key=lambda o: o["month_end"], reverse=True)
        v1 = own[:4]
        cutoff = datetime.combine(s + timedelta(days=1), datetime.min.time()) + timedelta(hours=8)
        v2 = [o for o in own if o["month_end"] + timedelta(days=KSEI_LAG) <= s or o["fetched"].replace(tzinfo=None) <= cutoff][:4]
        key = (si, t)
        inv = {code: [c for dd, c in sorted(v) if dd in cali and c is not None] for code, v in INV[t].items()}
        stored = STORED.get(key)
        cases.append(dict(
            s=si, t=t, cal=cali,
            share_change=any(cal[0] < ex <= s for ex in CORP[t]),
            ksei1=[ksei_row(o) for o in v1], ksei2=[ksei_row(o) for o in v2],
            ff=free_float(t, s),
            d5=sum(1 for fd in DFIL[t] if fd >= lo5 and fd <= s), d20=sum(1 for fd in DFIL[t] if fd >= lo20 and fd <= s),
            hold=DHOLD.get(key, []),
            fsum={k: v for k, v in FSUM[t].items() if k in cali},
            rows=FLOWS.get(key, []), levels=LEVELS.get(key, []), inv=inv,
            stored=None if stored is None else dict(zip(STORED_COLS, stored)),
            tags=TAGS.get(key, [])))

json.dump(dict(window=[str(s_lo), str(smax), str(d_lo)], ihsg=IHSG, bars=BARS, cases=cases), open(sys.argv[2], "w"), separators=(",", ":"))
n_stored = sum(1 for c in cases if c["stored"])
print(f"{len(SESSIONS)} sessions, {len(cases)} ticker-sessions, {n_stored} with stored components, "
      f"{sum(len(c['tags']) for c in cases)} stored tags")
