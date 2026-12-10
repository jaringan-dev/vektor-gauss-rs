# local

Run the project on this laptop against a **local Postgres database** (`vg_rs_local`). A sandbox: nothing produced here is forward evidence
(the evidence is only what the VPS recorder writes; `docs/DECISIONS.md` D-019, D-021). The owner's other local database `vg_local` is not touched.

```
local/vg init               # database, tables (sql/local_tables.sql), schema v2, roles; credentials go to local/.env (git-ignored)
local/vg load               # ~/vg-data exports -> database (3 to 4 minutes, 14 million broker rows); then compares counts with the files
local/vg sync               # new sessions from the VPS, READ ONLY over ssh (sql/local_sync.sql, role vg_ro); sync --from D replaces sessions >= D
local/vg record 2026-12-09  # vg-record against the local database (--dry-run to print only)
local/vg load-v1 price_bars # one table of the full v1 export (~/vg-data/v1, see docs/spec/V1-DATA.md) -> database
local/vg load-market        # tables of the Market page and the Stock tabs Ownership and Seasonality (incl. KSEI, registry, above-1% holders) from the v1 export
local/vg status | check | psql
```

Needs: Postgres on this machine (the login user a superuser), `~/vg-data` (see `data/MANIFEST.tsv`), `ssh` access to the VPS for `sync`, `cargo`.
Local rows in `v2.setup_snapshot` carry `evidence = 'forward'` because the trigger uses the laptop clock; ignore that label here.
`local/.env` holds generated passwords and the ssh options; it is never committed.

Full v1 source export: `python3 local/export_v1.py` (read only on the VPS, hours); progress bar: `local/export_progress.sh`.

Verified on 2026-12-10: local `record` for 2026-12-09 equals the VPS rows (834 tickers, md5 of all fields identical), and the B setups of
2026-11-27, 11-30 and 12-02 (AVIA, ITMG, FPNI) have the same zones as the VPS dry-run.
