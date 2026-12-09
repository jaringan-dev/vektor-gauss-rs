"""Writes crates/vg-core/tests/fixtures/loaders_parity.json: random inputs through the PRODUCTION Python loaders' pure
logic, with a fake cursor that returns the rows (no database): `_ksei_metrics`, `ksei2_from_rows`,
`direction2_from_rows`, `_broker_metrics`. Usage (PYTHONPATH=<idx>/src, venv with the production dependencies):
loaders_gen.py OUT.json [N] [SEED]"""
import json, random, sys
from datetime import date, timedelta

import vg.engine as E

OUT = sys.argv[1]
N = int(sys.argv[2]) if len(sys.argv) > 2 else 600
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 5)
CODES = ["AK", "KZ", "YU", "ML", "DB", "CG", "CS", "MS", "YP", "XL", "XC", "PD", "AG", "CP", "BK", "CC", "NI", "LG", "SQ"]


def maybe(p, v):
    return None if rnd.random() < p else v


class Cur:
    def __init__(self, handler):
        self.h, self.res = handler, []

    def execute(self, sql, params=None):
        self.res = self.h(" ".join(sql.split()), params)

    def fetchall(self):
        return self.res

    def fetchone(self):
        return self.res[0] if self.res else None


# ---- KSEI -----------------------------------------------------------------
def ksei_row():
    if rnd.random() < 0.7:
        lt, ft = rnd.uniform(1e8, 9e9), rnd.uniform(1e7, 5e9)
        indiv = rnd.uniform(0, lt) if rnd.random() < 0.95 else None
        det = {"local": {"TOTAL": lt}, "foreign": {"TOTAL": ft}}
        if indiv is not None:
            det["local"]["ID"] = indiv
        if rnd.random() < 0.1:
            det = rnd.choice([{"local": {"TOTAL": lt}}, None, {"local": {"TOTAL": None}, "foreign": {"TOTAL": ft}}])
        sp = maybe(0.3, rnd.choice([0.4, 0.42, 0.45, 0.455, 0.46, 0.5, 0.9, 1.0]))
        if det and sp is not None:
            det["scripless_pct"] = sp
    else:
        det, sp = None, maybe(0.3, rnd.choice([0.4, 0.45, 0.455, 0.46, 1.0]))
    return dict(detail=det, li=maybe(0.1, rnd.uniform(0, 5e9)), lin=maybe(0.1, rnd.uniform(0, 5e9)),
                ft=maybe(0.1, rnd.uniform(0, 5e9)), sp=sp if det is None else (det or {}).get("scripless_pct") if det else sp)


def rust_ksei(r):
    d = r["detail"]
    ok = None
    if d is not None:
        try:
            lt, ft = float(d["local"]["TOTAL"]), float(d["foreign"]["TOTAL"])
            ok = dict(local_total=lt, foreign_total=ft, local_id=float(d["local"].get("ID", 0.0)))
        except (TypeError, KeyError, ValueError):
            ok = None
    return dict(detail=ok, local_individual=r["li"], local_institution=r["lin"], foreign_total=r["ft"], scripless_pct=r["sp"])


ksei_cases = []
for _ in range(N):
    n = rnd.choice([0, 1, 2, 3, 4, 4, 4])
    rows = [ksei_row() for _ in range(n)]
    # v1 query returns up to 4 rows (detail, li, lin, ft)
    c = Cur(lambda sql, p: [(r["detail"], r["li"], r["lin"], r["ft"]) for r in rows])
    s = E._ksei_metrics(c, "X", date(2026, 12, 1))
    exp1 = dict(foreign_pct=s.foreign_pct, inst_pct=s.inst_pct, indiv_pct=s.indiv_pct, foreign_d3m=s.foreign_d3m,
                inst_d3m=s.inst_d3m, indiv_d3m=s.indiv_d3m, foreign_trend=s.foreign_trend, retail_trend=s.retail_trend)
    t2, i2, d2 = E.ksei2_from_rows([(r["detail"], r["li"], r["lin"], r["ft"], r["sp"]) for r in rows])
    ksei_cases.append(dict(rows=[rust_ksei(r) for r in rows], v1=exp1, v2=dict(trend=t2, inst=i2, indiv=d2)))

# ---- disclosure -----------------------------------------------------------
PURPOSES = [None, "", "Investasi", "Trading", "jual beli saham", "Repo saham", "Reverse Repo", "pinjam saham", "Gadai", "eksekusi jaminan",
            "Hibah", "warisan", "Restrukturisasi grup", "Pelaksanaan MESOP", "ESOP", "exercise warrant", "Buyback", "Divestasi",
            "pelaksanaan opsi", "pemindahan kelompok usaha", "Lainnya"]
disc_cases = []
for _ in range(N):
    rows = []
    for _ in range(rnd.randint(0, 6)):
        b = maybe(0.2, float(rnd.randint(1, 1000)))
        a = maybe(0.2, float(rnd.randint(1, 1000)))
        rows.append((rnd.choice(["AAA", "BBB", "CCC"]), rnd.random() < 0.5, rnd.choice([None, "buy", "sell", "other"]), b, a,
                     rnd.choice(PURPOSES), rnd.choice([None, "Pembelian", "Penjualan", "Hibah", "Repo"])))
    out = E.direction2_from_rows(rows)
    disc_cases.append(dict(
        rows=[dict(ticker=t, is_insider=i, direction=d, shares_before=b, shares_after=a, purpose=p, transaction_type=tt)
              for t, i, d, b, a, p, tt in rows],
        expect={k: dict(insider_akum=v.get("insider2_akum", False), insider_dist=v.get("insider2_dist", False),
                        substantial_akum=v.get("substantial2_akum", False), substantial_dist=v.get("substantial2_dist", False))
                for k, v in out.items()}))

# ---- broker metrics -------------------------------------------------------
broker_cases = []
for _ in range(N):
    n = rnd.choice([1, 3, 6, 11, 26])
    d = date(2026, 10, 1) + timedelta(days=rnd.randint(0, 40))
    cal = []
    while len(cal) < n:
        if d.weekday() < 5:
            cal.append(d)
        d += timedelta(days=1)
    # old sessions (before CG/CS/DB... dormant dates)? use a rare early window too
    if rnd.random() < 0.05:
        cal = [date(2022, 12, 28) + timedelta(days=i) for i in range(n)]
    d0 = cal[-1]
    day_rows = {}
    for dd in cal:
        if dd == d0 and rnd.random() < 0.1:
            continue
        if dd != d0 and rnd.random() < 0.3:
            continue
        rs = []
        for code in rnd.sample(CODES, rnd.randint(1, 12)):
            buy, sell = rnd.uniform(0, 5e9), rnd.uniform(0, 5e9)
            if rnd.random() < 0.3:  # ties in net, to exercise the ordering
                buy, sell = rnd.choice([1e9, 2e9]), 0.0
            rs.append(dict(code=code if rnd.random() < 0.95 else code.lower(), sf=rnd.choice(["F", "D", "D", None]),
                           net=maybe(0.05, buy - sell), buy=maybe(0.05, buy), freq=maybe(0.1, float(rnd.randint(1, 3000))),
                           sell=maybe(0.05, sell)))
        day_rows[dd] = rs
    levels = []
    if d0 in day_rows and rnd.random() < 0.7:
        full = rnd.random() < 0.5
        for side in "BS":
            for code in rnd.sample(CODES, rnd.randint(1, len(CODES)) if not full else len(CODES)):
                levels.append((side, code, maybe(0.05, rnd.uniform(0, 8e9))))
    inv = {c: [maybe(0.1, rnd.uniform(-1e9, 1e9)) for _ in range(rnd.randint(0, 6))] for c in CODES}

    def handler(sql, p):
        if "GROUP BY session_date" in sql:
            out = []
            for dd, rs in day_rows.items():
                out.append((dd, sum((r["net"] or 0.0) for r in rs if r["sf"] == "F")))
            return out
        if "FROM broker_flows" in sql:
            return [(r["code"], r["sf"], r["net"], r["buy"], r["freq"], r["sell"]) for r in day_rows.get(d0, [])]
        if "FROM broker_levels" in sql:
            return levels
        if "FROM broker_inventory" in sql:
            return [(v,) for v in inv.get(p[1], [])]
        raise AssertionError(sql)

    snap = E._broker_metrics(Cur(handler), "X", cal)
    by_date = {dd: sum((r["net"] or 0.0) for r in rs if r["sf"] == "F") for dd, rs in day_rows.items()}
    broker_cases.append(dict(
        cal=[x.isoformat() for x in cal],
        by_date={k.isoformat(): v for k, v in by_date.items()},
        rows=[dict(code=r["code"], sf=r["sf"], net=r["net"], buy=r["buy"], freq=r["freq"], sell=r["sell"]) for r in day_rows.get(d0, [])],
        levels=[dict(side=s, code=c, val=v) for s, c, v in levels],
        inv={c: [x for x in v if x is not None] for c, v in inv.items()},
        expect=dict(foreign_net_d0=snap.foreign_net_d0, foreign_net_5d=snap.foreign_net_5d, cr3=snap.cr3, has_d0=snap.has_d0,
                    foreign_inst_net=snap.foreign_inst_net, dom_retail_net=snap.dom_retail_net, cr1=snap.cr1,
                    top_buyer=snap.top_buyer, top_buyer_ticket=snap.top_buyer_ticket,
                    top_buyer_inv_rising=snap.top_buyer_inv_rising, foreign_net_lo=snap.foreign_net_lo,
                    foreign_net_hi=snap.foreign_net_hi)))

json.dump(dict(ksei=ksei_cases, disclosure=disc_cases, broker=broker_cases), open(OUT, "w"), separators=(",", ":"))
from collections import Counter
print("ksei trends", Counter(c["v1"]["foreign_trend"] for c in ksei_cases), Counter(c["v2"]["trend"] for c in ksei_cases))
print("disclosure tickers with flags", sum(1 for c in disc_cases if c["expect"]), "of", len(disc_cases))
print("broker: has_d0", sum(c["expect"]["has_d0"] for c in broker_cases), "bounds", sum(c["expect"]["foreign_net_lo"] is not None for c in broker_cases),
      "inv_rising", Counter(c["expect"]["top_buyer_inv_rising"] for c in broker_cases))
