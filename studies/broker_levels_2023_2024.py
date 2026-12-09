# Study of broker_levels, 2023-2024 ONLY (2025+ is sealed and dropped at load time). Input: broker_levels_full.tsv.gz (sql/broker_levels_full.sql) and freq_prices_1100s.tsv.gz (sql/freq_prices_1100s.sql) in VG_DATA_DIR..
import gzip, io, os, sys, pandas as pd, numpy as np
DATA = os.environ.get("VG_DATA_DIR", os.path.expanduser("~/vg-data"))   # data lives outside the repo: see data/README.md
CUT = "2024-12-31"
def section(path, name, end_names, cols, usecols=None):
    # find line range of a section in a gz TSV
    with gzip.open(path, "rt") as f:
        lines = []
        on = False
        for ln in f:
            if ln.startswith("#"):
                if on: break
                on = ln.strip() == "#" + name
                continue
            if on: lines.append(ln)
    return pd.read_csv(io.StringIO("".join(lines)), sep="\t", header=None, names=cols, na_values=["\\N"])
# levels: stream, drop sealed years early
rows = []
with gzip.open(f"{DATA}/broker_levels_full.tsv.gz", "rt") as f:
    on = False
    for ln in f:
        if ln[0] == "#":
            on = ln.strip() == "#levels"
            if ln.startswith("#end"): break
            continue
        if on:
            if ln[:10] > CUT: break           # file is ordered by session_date: stop at the sealed period
            rows.append(ln)
lv = pd.read_csv(io.StringIO("".join(rows)), sep="\t", header=None, names=["d","ticker","side","rank","code","val","vol","freq","avgp"], na_values=["\\N"], dtype={"d":str})
print("level rows 2023-2024:", len(lv), "sessions:", lv.d.nunique(), lv.d.min(), lv.d.max())
# day value from the price export (only dates <= CUT kept)
pr = []
with gzip.open(f"{DATA}/freq_prices_1100s.tsv.gz", "rt") as f:
    on = False
    for ln in f:
        if ln[0] == "#":
            on = ln.strip() == "#price"; continue
        if on:
            p = ln.split("\t")
            if p[0] <= CUT: pr.append((p[0], p[1], None if p[7]=="\\N" else float(p[7])))
dv = pd.DataFrame(pr, columns=["d","ticker","value"])
# stored bpi3 for validation
st = []
with gzip.open(f"{DATA}/freq_prices_1100s.tsv.gz", "rt") as f:
    on = False
    for ln in f:
        if ln[0] == "#":
            on = ln.strip() == "#flow"; continue
        if on:
            p = ln.rstrip("\n").split("\t")
            if p[0] <= CUT: st.append((p[0], p[1], float(p[2]), int(float(p[3]))))
stored = pd.DataFrame(st, columns=["d","ticker","bpi3_st","ov_st"])

g = lv.sort_values(["d","ticker","side","rank"])
rungs = g.groupby(["d","ticker","side"]).size().unstack("side").fillna(0).astype(int)
print("\n== rungs per side per ticker-day (ladder depth)")
print(rungs.describe(percentiles=[.01,.05,.5,.95]).round(1).to_string())
print("share of ticker-days with exactly the max depth per side:", (rungs.B==rungs.B.max()).mean().round(3), (rungs.S==rungs.S.max()).mean().round(3), "max", rungs.B.max(), rungs.S.max())

def top(side, n):
    x = g[(g.side==side)&(g["rank"]<=n)].groupby(["d","ticker"]).val.sum()
    return x
cb3, cs3 = top("B",3), top("S",3)
cb_all = g[g.side=="B"].groupby(["d","ticker"]).val.sum()
cs_all = g[g.side=="S"].groupby(["d","ticker"]).val.sum()
df = pd.concat({"cb3":cb3,"cs3":cs3,"cb_all":cb_all,"cs_all":cs_all}, axis=1).reset_index().merge(dv, on=["d","ticker"], how="left")
df["bpi3"] = (df.cb3 - df.cs3) / df.value
df["cov_b"] = df.cb_all / df.value; df["cov_s"] = df.cs_all / df.value
ok = df.value.gt(0)
print("\n== coverage: ladder sum / day value (all ranks kept)")
print(df.loc[ok, ["cov_b","cov_s"]].describe(percentiles=[.05,.25,.5,.75,.95]).round(3).to_string())
print("ticker-days without a price row/value:", int((~ok).sum()), "of", len(df))
# overlap3
def top3set(side):
    t = g[(g.side==side)&(g["rank"]<=3)]
    return t.groupby(["d","ticker"]).code.apply(set)
ob, os_ = top3set("B"), top3set("S")
ov = pd.concat({"b":ob,"s":os_}, axis=1).dropna()
ov["ov"] = [len(a & b) for a,b in zip(ov.b, ov.s)]
df = df.merge(ov["ov"].reset_index(), on=["d","ticker"], how="left")
# parity with stored (is the stored bpi3 the same as day-level recomputation?)
m = df.merge(stored, on=["d","ticker"], how="inner")
print("\n== recomputed daily BPI vs stored bpi3 (2023-2024), tickers in both:", len(m))
diff = (m.bpi3 - m.bpi3_st).abs()
print("abs diff percentiles:", diff.quantile([.5,.9,.99,1.0]).round(6).to_dict(), " exact-match share (<1e-9):", (diff<1e-9).mean().round(4))
print("overlap equal share:", (m.ov==m.ov_st).mean().round(4))

LIQ = df.value >= 5e9
print("\n== daily bpi3 distribution (recomputed), by year; all vs liquid>=Rp5B")
df["y"] = df.d.str[:4]
for lab, sel in [("all", ok), ("liquid", ok & LIQ)]:
    q = df[sel].groupby("y").bpi3.describe(percentiles=[.05,.2,.5,.8,.95]).round(3)
    print("--", lab); print(q[["count","mean","5%","20%","50%","80%","95%"]].to_string())
print("\nshare with bpi3 >= 0.10 and overlap3 < 2 (flow 'accumulating' if daily), by year, liquid only")
a = df[ok & LIQ & df.ov.notna()]
print(a.assign(hi=(a.bpi3>=0.10)&(a.ov<2)).groupby("y").hi.agg(["mean","sum","count"]).round(4).to_string())
print("\noverlap3 distribution (liquid):", a.ov.value_counts(normalize=True).sort_index().round(3).to_dict())
print("\n== stability by quarter: P80 of bpi3 (liquid)")
df["q"] = df.d.str[:4] + "Q" + ((df.d.str[5:7].astype(int)-1)//3+1).astype(str)
print(df[ok & LIQ].groupby("q").bpi3.quantile(.8).round(3).to_dict())
