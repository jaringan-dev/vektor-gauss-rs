-- Read-only export for parity/real.py (20 newest sessions with broker ladders). Run it with psql -X -q -v ON_ERROR_STOP=1.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '120s';
\echo #price
COPY (SELECT p.session_date, p.ticker, p.value FROM price_bars p WHERE p.session_date IN (SELECT DISTINCT session_date FROM broker_levels ORDER BY 1 DESC LIMIT 20) ORDER BY 1, 2) TO STDOUT;
\echo #flows
COPY (SELECT session_date, ticker, broker_code, buy_val, sell_val, net_val FROM broker_flows WHERE board = 'ALL' AND session_date IN (SELECT DISTINCT session_date FROM broker_levels ORDER BY 1 DESC LIMIT 20)) TO STDOUT;
\echo #levels
COPY (SELECT session_date, ticker, side, broker_code, val FROM broker_levels WHERE session_date IN (SELECT DISTINCT session_date FROM broker_levels ORDER BY 1 DESC LIMIT 20)) TO STDOUT;
\echo #done
COPY (SELECT session_date, ticker, board, qty, buy_aggressor_qty, sell_aggressor_qty FROM done_by_price WHERE session_date IN (SELECT DISTINCT session_date FROM broker_levels ORDER BY 1 DESC LIMIT 20)) TO STDOUT;
\echo #stored
COPY (SELECT session_date, ticker, bpi3, bpi5, bpi_overlap3, aggr_haka_share, aggr_ratio, aggr_coverage, retail_net_lo, retail_net_hi, finst_net_lo, finst_net_hi, retail_div_state FROM signal_components WHERE session_date IN (SELECT DISTINCT session_date FROM broker_levels ORDER BY 1 DESC LIMIT 20)) TO STDOUT;
\echo #end
ROLLBACK;
