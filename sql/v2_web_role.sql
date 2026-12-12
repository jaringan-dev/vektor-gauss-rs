-- Read-only login for vg-web on the server (D-022). WRITES (creates a role and grants). Apply once, as postgres, after the owner agrees.
-- Separate from vg_rec_ro so the recorder keeps its four tables. SELECT only, on what the pages read. The password is set separately
-- from the server (stdin, never argv or a log). Undo: DROP OWNED BY vg_web_ro; DROP ROLE vg_web_ro;
\set ON_ERROR_STOP on
BEGIN;
CREATE ROLE vg_web_ro LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT CONNECTION LIMIT 4;
ALTER ROLE vg_web_ro SET default_transaction_read_only = on;
ALTER ROLE vg_web_ro SET statement_timeout = '60s';
GRANT SELECT ON public.trading_calendar, public.price_bars, public.price_adj, public.signal_components, public.broker_levels,
    public.broker_flows_full, public.index_bars, public.tickers, public.corp_actions, public.corp_events, public.disclosure_filings,
    public.free_float_monthly, public.holders_1pct, public.hsc_events, public.ownership_monthly, public.trading_halts,
    public.run_log, public.feed_call_log, public.disclosure_holdings, public.trade_tape, public.trade_flow_1m, public.financial_statements TO vg_web_ro;
GRANT USAGE ON SCHEMA v2 TO vg_web_ro;
GRANT SELECT ON v2.setup_snapshot, v2.recorder_runs TO vg_web_ro;
COMMIT;
