-- Read-only export of broker_levels for studying the flow measure itself (retrospective; 2023-2026 is a backfill before 2026-11-02).
-- Sections: #brokers (code, name) and #levels (session_date, ticker, side, rank, broker_code, val, vol, freq, avg_price).
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '900s';
\echo #brokers
COPY (SELECT broker_code, max(broker_name) FROM broker_levels GROUP BY 1 ORDER BY 1) TO STDOUT;
\echo #levels
COPY (SELECT session_date, ticker, side, rank, broker_code, val, vol, freq, avg_price FROM broker_levels ORDER BY session_date, ticker, side, rank) TO STDOUT;
\echo #end
ROLLBACK;
