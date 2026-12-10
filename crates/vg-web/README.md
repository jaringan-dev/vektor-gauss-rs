# vg-web

Local, read-only pages for Vektor Gauss v2 (stage 5, first slice). Not deployed anywhere; see D-021.

```
local/vg web [PORT]     # http://127.0.0.1:8088/ ; needs VG_RO_URL (role vg_rec_ro, from local/.env)
```

| Path | Shows |
|---|---|
| `/` | latest session: counts of arms A, B, C and the B setups with zone and stop |
| `/stock/{TICKER}?date=YYYY-MM-DD` | flow state, bpi3/overlap3, trend, arms, D.3 zone, technical indicators, 20-session flow history with ACCUMULATING streak, top 10 buyers and sellers, last 20 closes |
| `/eval` | counts only; **never a return figure** |
| `/health` | last recorder runs, latest session |

Rules: binds only 127.0.0.1 or [::1] (anything else exits with code 2); GET only; every dynamic value is escaped by `esc()`;
ticker must match `^[A-Z0-9][A-Z0-9.-]{0,11}$`; no authentication, so it must not be put on the VPS before one exists.
Not a port of the 39 Python routes. The broker names come from the local table `local_broker_names`, which production does not have.
