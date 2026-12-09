-- Read-only export for the stage 3b frequency count (examples/freq_count.rs): the newest 360 trading sessions of prices
-- (150 sessions of warm-up per signal day + 210 signal days), the composite index, and the stored flow measures.
-- Run with: psql -X -q -At -v ON_ERROR_STOP=1. Text (TSV), \N for NULL. Feed data: keep it out of the repository.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '120s';
SELECT session_date AS d_lo FROM (SELECT session_date FROM trading_calendar ORDER BY 1 DESC LIMIT 360) x ORDER BY 1 LIMIT 1 \gset
\echo #cal
COPY (SELECT session_date FROM trading_calendar WHERE session_date >= :'d_lo' ORDER BY 1) TO STDOUT;
\echo #price
COPY (SELECT session_date, ticker, close, prev, high, low, volume, value, source_tier FROM price_bars WHERE session_date >= :'d_lo') TO STDOUT;
\echo #ihsg
COPY (SELECT session_date, close FROM index_bars WHERE index_code = 'COMPOSITE' AND session_date >= :'d_lo') TO STDOUT;
\echo #flow
COPY (SELECT session_date, ticker, bpi3, bpi_overlap3 FROM signal_components WHERE session_date >= :'d_lo' AND bpi3 IS NOT NULL) TO STDOUT;
\echo #end
ROLLBACK;
