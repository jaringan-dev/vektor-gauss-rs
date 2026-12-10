-- Read-only export of the sessions after :since, for `local/vg sync` (same sections as the 1,100-session export, plus broker ladders).
-- Run on the VPS as postgres: ssh ... 'sudo -n -u postgres psql -X -q -At -v ON_ERROR_STOP=1 -v since=YYYY-MM-DD -d vektorgauss' < sql/local_sync.sql
-- READ ONLY transaction and role vg_ro; nothing is written. Keep the output out of the repository.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '600s';
\echo #cal
COPY (SELECT session_date FROM trading_calendar WHERE session_date > :'since' ORDER BY 1) TO STDOUT;
\echo #price
COPY (SELECT session_date, ticker, close, prev, high, low, volume, value, source_tier FROM price_bars WHERE session_date > :'since') TO STDOUT;
\echo #ihsg
COPY (SELECT session_date, close FROM index_bars WHERE index_code = 'COMPOSITE' AND session_date > :'since') TO STDOUT;
\echo #flow
COPY (SELECT session_date, ticker, bpi3, bpi_overlap3 FROM signal_components WHERE session_date > :'since' AND bpi3 IS NOT NULL) TO STDOUT;
\echo #levels
COPY (SELECT session_date, ticker, side, rank, broker_code, val, vol, freq, avg_price FROM broker_levels WHERE session_date > :'since' ORDER BY 1, 2, 3, 4) TO STDOUT;
\echo #flows
COPY (SELECT session_date, ticker, broker_code, side_flag, buy_val, sell_val, buy_vol, sell_vol FROM broker_flows_full WHERE session_date > :'since' ORDER BY 1, 2, 3) TO STDOUT;
\echo #end
ROLLBACK;
