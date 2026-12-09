-- Read-only login for the daily recorder (stage 4, D-019). WRITES (creates a role and grants). Apply once, as postgres, after the owner agrees.
-- SELECT only on the four production tables vg-record reads, plus the v2 tables. Undo: REASSIGN/DROP OWNED BY vg_rec_ro; DROP ROLE vg_rec_ro;
-- The password is set separately from the server (stdin, never argv or a log).
\set ON_ERROR_STOP on
BEGIN;
CREATE ROLE vg_rec_ro LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT CONNECTION LIMIT 4;
ALTER ROLE vg_rec_ro SET default_transaction_read_only = on;
ALTER ROLE vg_rec_ro SET statement_timeout = '120s';
GRANT SELECT ON public.trading_calendar, public.price_bars, public.signal_components, public.broker_levels TO vg_rec_ro;
GRANT USAGE ON SCHEMA v2 TO vg_rec_ro;
GRANT SELECT ON v2.setup_snapshot, v2.setup_events, v2.recorder_runs TO vg_rec_ro;
COMMIT;
