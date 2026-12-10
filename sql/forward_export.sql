-- Read-only export for `vg-record eval --tsv` (stage 4.6): the forward snapshot rows and the prices from the first forward session on.
-- Run on the VPS as postgres (ssh ... 'sudo -n -u postgres psql -X -q -At -v ON_ERROR_STOP=1 -d vektorgauss' < sql/forward_export.sql > ~/vg-data/forward_export.tsv).
-- Only rows with evidence = 'forward' (written before 08:00 WIB the next day) count. Keep the output out of the repository.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '300s';
-- 2026-12-10 is the first forward session (FREEZE-1, FORWARD-QUESTIONS-1); the 2026-12-09 record is kept but not counted.
SELECT min(session_date) AS d_lo FROM v2.setup_snapshot WHERE evidence = 'forward' AND session_date >= DATE '2026-12-10' \gset
\echo #cal
COPY (SELECT session_date FROM trading_calendar WHERE session_date >= :'d_lo' ORDER BY 1) TO STDOUT;
\echo #price
COPY (SELECT session_date, ticker, close, prev, high, low, volume, value, source_tier FROM price_bars WHERE session_date >= :'d_lo') TO STDOUT;
\echo #snap
COPY (SELECT session_date, ticker, liquid, flow_state, arm_a, arm_b, arm_c, zone_lower, zone_upper, zone_mid, stop FROM v2.setup_snapshot WHERE evidence = 'forward' AND session_date >= DATE '2026-12-10' ORDER BY 1, 2) TO STDOUT;
\echo #end
ROLLBACK;
