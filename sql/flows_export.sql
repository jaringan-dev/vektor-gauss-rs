-- Read-only export of broker_flows_full for the local sandbox (stage 5 pages: Brokers, retail flow, inventory). Output is one "#flows" section.
-- Run on the VPS as postgres: ssh ... 'sudo -n -u postgres psql -X -q -At -v ON_ERROR_STOP=1 -d vektorgauss' < sql/flows_export.sql | gzip > ~/vg-data/broker_flows_full.tsv.gz
-- READ ONLY transaction and role vg_ro; nothing is written. Keep the output out of the repository.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '900s';
\echo #flows
COPY (SELECT session_date, ticker, broker_code, side_flag, buy_val, sell_val, buy_vol, sell_vol FROM broker_flows_full ORDER BY 1, 2, 3) TO STDOUT;
\echo #end
ROLLBACK;
