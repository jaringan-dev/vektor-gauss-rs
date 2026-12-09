# Independent check of the universe r5 (liquid ticker-days, 2023-01-02..2024-12-19): raw prices, pandas, no vg-core.
import gzip, io, pandas as pd, numpy as np
cal, rows, sec = [], [], None
with gzip.open("/home/thinkpad/vg-data/freq_prices_1100s.tsv.gz","rt") as f:
    for ln in f:
        if ln[0]=="#": sec=ln.strip()[1:]; continue
        p=ln.rstrip("\n").split("\t")
        if p[0]>="2025-01-01": continue
        if sec=="cal": cal.append(p[0])
        elif sec=="price": rows.append((p[0],p[1],*(None if x=="\\N" else float(x) for x in p[2:8]),int(p[8])))
df=pd.DataFrame(rows,columns=["d","t","close","prev","high","low","vol","val","tier"])
cal=sorted(cal); ix={d:i for i,d in enumerate(cal)}
df["i"]=df.d.map(ix); df=df.sort_values(["t","i"])
df["vwap"]=df.val/df.vol
g=df.set_index(["t","i"])
res=[]
for t,sub in df.groupby("t"):
    s=sub.set_index("i")
    for i,r in s.iterrows():
        if not(cal[i]>="2023-01-02" and i+5<len(cal)) or not(r.val>=5e9) or not(r.vol>0): continue
        a=s.vwap.get(i+1); b=s.close.get(i+5)
        if a is None or b is None or not np.isfinite(a) or not np.isfinite(b) or a<=0: continue
        # reference-price resets in (i+1 .. i+5]: skip these here, the Rust side adjusts them
        reset=any((s.tier.get(j,1)==0) and s.prev.get(j) and s.close.get(j-1) and abs(s.prev.get(j)/s.close.get(j-1)-1)>0.02 for j in range(i+2,i+6))
        res.append((b/a-1,reset))
x=pd.DataFrame(res,columns=["r","reset"])
print("liquid ticker-days with outcome:",len(x)," with a reset inside the window:",int(x.reset.sum()))
y=x[~x.reset].r
print("mean r5 (no reset in window): %.4f%%  median %.4f%%  n=%d"%(y.mean()*100,y.median()*100,len(y)))
print("mean r5 (all, unadjusted):    %.4f%%"%(x.r.mean()*100))
