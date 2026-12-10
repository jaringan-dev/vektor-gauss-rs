#!/usr/bin/env python3
"""Export every SOURCE table of Vektor Gauss v1 (data fetched from arjum, IDX and KSEI) from the VPS, READ ONLY, for backtests.

  python3 local/export_v1.py [--out DIR] [--only t1,t2] [--list]

For each table: SELECT * in a REPEATABLE READ READ ONLY transaction as role vg_ro (nothing is written on the VPS), streamed over ssh into
DIR/<table>.tsv.gz (PostgreSQL COPY text format, \\N = NULL, same column order as <table>.schema.tsv). The row count is taken in the same
transaction and compared with the lines received. DIR/MANIFEST.tsv lists table, rows, bytes, sha256, source, time. Derived v1 tables (signals,
returns, paper trades, run logs, ...) are NOT exported: they are recomputed by v2. Output stays outside git (default ~/vg-data/v1).
"""
import argparse, gzip, hashlib, os, subprocess, sys, time

SSH = ["ssh", "-i", os.path.expanduser("~/.ssh/vg_helipod"), "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=30", "-o", "ServerAliveCountMax=20", "ubuntu@vektorgauss.biz.id"]
PSQL = "sudo -n -u postgres psql -X -q -At -v ON_ERROR_STOP=1 -d vektorgauss"

# table -> source. arjum = the paid feed (stock.arjum.com, X-API-Key), idx = idx.co.id, ksei = KSEI files (directly or through the IDX publication).
TABLES = {
    # arjum feed
    "broker_levels": "arjum", "broker_flows": "arjum", "broker_flows_full": "arjum", "broker_inventory": "arjum",
    "trade_tape": "arjum", "trade_flow_1m": "arjum", "trade_lots_daily": "arjum", "done_by_price": "arjum",
    "feed_movers_daily": "arjum", "feed_screener_daily": "arjum", "feed_call_log": "arjum",
    "market_cap_daily": "arjum", "financial_statements": "arjum", "financial_no_data": "arjum",
    "insider_trades": "arjum", "insider_fetch_state": "arjum",
    # idx.co.id
    "price_bars": "idx", "index_bars": "idx", "tickers": "idx", "ticker_profile_history": "idx", "trading_calendar": "idx",
    "corp_events": "idx", "corp_actions": "idx", "adj_factor": "idx", "price_adj": "idx", "trading_halts": "idx", "hsc_events": "idx",
    "margin_securities": "idx", "free_float_monthly": "idx", "disclosure_filings": "ksei", "disclosure_holdings": "ksei",
    "holders_1pct": "ksei", "ownership_monthly": "ksei",
    # lineage of the raw files
    "raw_artifacts": "lineage",
}


def run(sql_text, sink):
    p = subprocess.Popen(SSH + [PSQL], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    p.stdin.write(sql_text.encode()); p.stdin.close()
    for chunk in iter(lambda: p.stdout.read(1 << 20), b""):
        sink(chunk)
    err = p.stderr.read().decode()
    if p.wait() != 0:
        raise RuntimeError(err.strip()[-400:])


def export(table, out):
    pre = "BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;\nSET LOCAL ROLE vg_ro;\nSET LOCAL statement_timeout = '8h';  -- the VPS disk reads ~1.5 MB/s in total; a 30 min limit cut the big tables (10 Dec 2026)\n"
    schema = []
    run(pre + f"SELECT column_name || E'\\t' || data_type FROM information_schema.columns WHERE table_schema='public' AND table_name='{table}' ORDER BY ordinal_position;\nROLLBACK;\n",
        lambda c: schema.append(c))
    open(f"{out}/{table}.schema.tsv", "wb").write(b"".join(schema))
    state = {"head": b"", "rows_expected": None, "lines": 0, "tail": b""}
    path = f"{out}/{table}.tsv.gz.part"
    h = hashlib.sha256()
    with open(path, "wb") as raw:
        gz = gzip.GzipFile(fileobj=raw, mode="wb", compresslevel=6, mtime=0)
        def sink(chunk):
            if state["rows_expected"] is None:
                state["head"] += chunk
                if b"\n" not in state["head"]:
                    return
                first, chunk = state["head"].split(b"\n", 1)
                assert first.startswith(b"#rows "), first[:60]
                state["rows_expected"] = int(first[6:])
            state["lines"] += chunk.count(b"\n")
            gz.write(chunk)
        try:
            run(pre + f"SELECT '#rows ' || count(*) FROM {table};\nCOPY {table} TO STDOUT;\nROLLBACK;\n", sink)
        finally:
            gz.close()
    if state["lines"] != state["rows_expected"]:
        raise RuntimeError(f"{table}: received {state['lines']} lines, expected {state['rows_expected']} rows")
    final = f"{out}/{table}.tsv.gz"
    os.replace(path, final)
    for b in iter(lambda f=open(final, "rb"): f.read(1 << 20), b""):
        h.update(b)
    return state["lines"], os.path.getsize(final), h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.expanduser("~/vg-data/v1"))
    ap.add_argument("--only", default="")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for t, s in TABLES.items():
            print(s, t)
        return
    os.makedirs(a.out, exist_ok=True)
    want = [t for t in TABLES if not a.only or t in a.only.split(",")]
    manifest = f"{a.out}/MANIFEST.tsv"
    done = {}
    if os.path.exists(manifest):
        for line in open(manifest):
            f = line.rstrip("\n").split("\t")
            if f[0] != "table":  # the header line
                done[f[0]] = f
    for t in want:
        t0 = time.time()
        try:
            rows, size, sha = export(t, a.out)
        except Exception as e:  # noqa: BLE001
            print(f"FAIL {t}: {e}", flush=True)
            continue
        done[t] = [t, str(rows), str(size), sha, TABLES[t], time.strftime("%Y-%m-%dT%H:%M:%S%z")]
        with open(manifest, "w") as m:
            m.write("table\trows\tbytes\tsha256\tsource\texported_at\n")
            for k in sorted(done):
                m.write("\t".join(done[k]) + "\n")
        print(f"OK {t}: {rows:,} rows, {size/1e6:.1f} MB, {time.time()-t0:.0f}s", flush=True)


if __name__ == "__main__":
    sys.exit(main())
