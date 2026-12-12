# vg-web

Read-only pages for Vektor Gauss v2 (stage 5). Runs locally on a sandbox database (D-021) and on the VPS behind an ssh tunnel, loopback only, no login screen (D-022; `deploy/vg-web-v2.service`, `local/vg-tunnel`).

```
local/vg web [PORT]     # http://127.0.0.1:8088/ ; needs VG_RO_URL (role vg_rec_ro, from local/.env)
```

| Path | Shows |
|---|---|
| `/go?q=` , `/search?q=` | the search box: a stock code opens the stock, other text lists stocks whose code starts with it or whose name contains it (text reduced to letters, digits, space `. & -`) |
| `/help` | what each page answers and a plain-words glossary (broker flow, setups, evidence, data) |
| `/setups?date=&arm=a\|b\|c` | tickers of the arm with status, flow, trend, zone (D.3), 1R and 2R levels |
| `/system?tab=status\|coverage` (`days=30\|60\|120\|250`) | rows of the latest session and recorder runs; coverage per day and source with the codes absent from a partial or gap cell (`/health` redirects here) |
| `/screener?tab=&date=&h=` | foreign flow (IDX accounts) and foreign/retail broker flow, 1 session or the 5 before it |
| `/screener?tab=setup&date=&status=&state=&trend=&liquid=&sort=` | every traded stock with flow state, trend, setup status and arms, filtered; the default tab |
| `/screener?tab=movers&date=&board=&liquid=&reg=` | the five daily price and activity rankings of a session; `/movers` redirects here |
| `/brokers?tab=stalker&broker=&window=&foreign=` | one broker, newest N sessions: stocks it bought and sold the most, net (complete stock-days only) |
| `/brokers?tab=inventory&ticker=&range=&unit=&investor=` | running net of the 5 biggest net-buying and 5 net-selling brokers of one stock |
| `/market?tab=summary\|sectors\|indices\|calendar\|groups` | the session in numbers and events, sector rotation, every index, the exchange calendar, business groups; `/today`, `/rotation`, `/indices`, `/calendar`, `/groups` redirect here |
| `/brokers?tab=retail&sort=` | retail brokers' net per stock over the last 15 sessions, both sides; `/retail-flow` redirects here |
| `/brokers?date=&min=` | stocks where one broker bought or sold over half of the day's value (same rules as production `dominant.py`, parity checked) |
| `/go?q=TICKER` | search box target, redirects to `/stock/TICKER` |
| `/` | market line (as on `/market`), arm A/B/C counts, B setups, the 10 largest arm A by day value; warns when no broker flow is stored for the session |
| `/stock/{TICKER}?date=YYYY-MM-DD&tab=overview\|flow\|evidence\|ownership\|season` (`n=60\|120\|250`, `years=5\|10\|12\|15`, `of=index`) | ownership (KSEI by month, holder counts, holders above 1%) and weekday/month seasonality; flow state, bpi3/overlap3, trend, arms, D.3 zone, price chart (close, EMA20, EMA50, adjusted) and technical indicators with definitions, flow history over `n` sessions with a bpi3 chart and ACCUMULATING streak, transaction chart (foreign, retail, institution, Sultan overlay; production `txchart.py` rules, complete tables only, up to the session shown) and broker inventory, top 10 buyers and sellers, last 20 closes |
| `/eval?tab=forward\|sealed\|patterns` | forward record of A/B/C against the minimum sample (300 B signals, 60 days), the sealed test, and where production pattern evidence lives; counts only, **never a return figure** |

Rules: binds only 127.0.0.1 or [::1] (anything else exits with code 2); GET only; every dynamic value is escaped by `esc()`;
ticker must match `^[A-Z0-9][A-Z0-9.-]{0,11}$`; no authentication, so it must not be put on the VPS before one exists.
Not a port of the 39 Python routes. The broker names come from the local table `local_broker_names`, which production does not have.

## Di VPS (terpasang 2026-12-12)

Akses lewat terowongan ssh (D-022). Server hanya mendengar di `127.0.0.1:8088`; Caddy tidak diubah. Pemasangan, tiap langkah dengan izin pemilik:

1. `psql -f sql/v2_web_role.sql` sebagai `postgres`, lalu pasang kata sandi `vg_web_ro` lewat stdin.
2. Buat `/home/ubuntu/.vg-web.env` (mode 600) berisi `VG_RO_URL` untuk role itu.
3. `cargo build --release -p vg-web --target x86_64-unknown-linux-musl`, salin biner ke `/home/ubuntu/vg-web/vg-web`.
4. Salin `deploy/vg-web-v2.service` ke `/etc/systemd/system/` lalu `systemctl enable --now vg-web-v2` (nama `vg-web` sudah dipakai dashboard Python).
5. Periksa: `ss -ltn` hanya menunjukkan `127.0.0.1:8088`; `/eval` tanpa angka return.

Membuka dari laptop: `local/vg-tunnel` lalu `http://127.0.0.1:18088/`. Server melarang `ssh -L`, jadi skrip itu memakai `socat` dan `ssh ... nc` lewat login biasa; pengaturan ssh server tidak diubah. Kunci ssh adalah satu-satunya autentikasi.

Tab Pipeline (System): lokal `local/vg load-pipeline`; di VPS jalankan dulu `sql/v2_web_role_pipeline.sql` sebagai `postgres` (izin baca `run_log` dan `feed_call_log`), dengan izin pemilik.

Every table sorts in the browser when a column heading is clicked (rows shown only; nothing is fetched).

Environment: `VG_WEB_CACHE=0` turns off the in-memory cache of the computed session (one session, 10 minutes, about 90 MB; keyed by the session and three row counts); `VG_WEB_TRACE=1` prints every query of 50 ms or more and one line per page to stderr.
