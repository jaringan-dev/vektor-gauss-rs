"""An independent reference of V2-ALGORITHMS.md section C, written from the text in plain Python, and random series for
tests/ta_parity.rs. Usage: ta_gen.py OUT.json [N] [SEED]. No production code is involved: section C is new."""
import json, math, random, sys

OUT = sys.argv[1]
N = int(sys.argv[2]) if len(sys.argv) > 2 else 400
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 3)


def ema(v, n):
    if len(v) < 3 * n:
        return None
    k = 2 / (n + 1)
    e = sum(v[:n]) / n
    for x in v[n:]:
        e = x * k + e * (1 - k)
    return e


def bbw(c, end):  # window of 20 closes ending before index `end`
    if end < 20:
        return None
    w = c[end - 20:end]
    m = sum(w) / 20
    sd = math.sqrt(sum((x - m) ** 2 for x in w) / 20)
    return None if m == 0 else 4 * sd / m


def pct(v, q):
    s = sorted(v)
    pos = q * (len(s) - 1)
    lo, hi = math.floor(pos), math.ceil(pos)
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)


def squeeze(c, i):
    now = bbw(c, i + 1)
    if now is None or i < 60:
        return None
    prior = [bbw(c, j + 1) for j in range(i - 60, i)]
    if any(p is None for p in prior):
        return None
    return now <= pct(prior, 0.10)


def indicators(bars):
    c = [b["close"] for b in bars]
    n = len(c)
    o = {}
    o["ema20"], o["ema50"] = ema(c, 20), ema(c, 50)
    trs = []
    for i in range(1, n):
        h, l, pc = bars[i]["high"], bars[i]["low"], c[i - 1]
        trs.append(max(h - l, abs(h - pc), abs(l - pc)))
    o["atr14_ta"] = sum(trs[-14:]) / len(trs[-14:]) if len(trs) >= 10 else None
    if o["ema20"] is not None and o["ema50"] is not None:
        o["trend"] = "UP" if c[-1] > o["ema20"] > o["ema50"] else "DOWN" if c[-1] < o["ema20"] < o["ema50"] else "SIDE"
    else:
        o["trend"] = None
    o["bbw20"] = bbw(c, n)
    o["squeeze"] = squeeze(c, n - 1)
    if n >= 85:
        sq = [squeeze(c, n - 1 - k) for k in range(1, 6)]
        o["squeeze_recent"] = any(sq)
    else:
        o["squeeze_recent"] = None
    if n > 20:
        prior = bars[n - 21:n - 1]
        o["r20"], o["s20"] = max(b["high"] for b in prior), min(b["low"] for b in prior)
        o["breakout"] = c[-1] > o["r20"]
    else:
        o["r20"] = o["s20"] = o["breakout"] = None
    if o["ema20"] is not None and o["atr14_ta"] and o["atr14_ta"] > 0:
        o["extension"] = (c[-1] - o["ema20"]) / o["atr14_ta"]
        o["overextended"] = o["extension"] >= 3.0
    else:
        o["extension"] = o["overextended"] = None
    if n > 20:
        w = bars[n - 21:]
        vols = [b["volume"] for b in w[1:]]
        mean_all = sum(vols) / 20
        up = [w[i]["volume"] for i in range(1, 21) if w[i]["close"] > w[i - 1]["close"]]
        dn = [w[i]["volume"] for i in range(1, 21) if w[i]["close"] < w[i - 1]["close"]]
        o["up_vol_ratio"] = (sum(up) / len(up)) / mean_all if up and mean_all > 0 else None
        o["down_vol_ratio"] = (sum(dn) / len(dn)) / mean_all if dn and mean_all > 0 else None
    else:
        o["up_vol_ratio"] = o["down_vol_ratio"] = None
    return o


cases = []
for _ in range(N):
    n = rnd.choice([5, 15, 21, 40, 60, 80, 84, 85, 100, 150, 151, 200, 260])
    price, bars = rnd.choice([50.0, 400.0, 3000.0]), []
    vol_regime = rnd.choice([0.002, 0.01, 0.03])
    squeezy = rnd.random() < 0.5
    for i in range(n):
        sigma = vol_regime * (0.1 if squeezy and 60 < i < n - 3 else 1.0)
        price *= 1 + rnd.gauss(0.0005, sigma)
        if squeezy and i == n - 2 and rnd.random() < 0.7:
            price *= 1.06
        span = abs(price * rnd.uniform(0.002, 0.03))
        bars.append(dict(close=price, high=price + span * rnd.random(), low=price - span * rnd.random(),
                         volume=float(rnd.randint(100, 10000))))
    for b in bars:
        b["high"] = max(b["high"], b["close"])
        b["low"] = min(b["low"], b["close"])
    cases.append(dict(bars=bars, expect=indicators(bars)))

json.dump(cases, open(OUT, "w"), separators=(",", ":"))
from collections import Counter
print(N, "cases;", {k: sum(1 for c in cases if c["expect"][k] is True) for k in ("squeeze", "squeeze_recent", "breakout", "overextended")},
      Counter(c["expect"]["trend"] for c in cases))
