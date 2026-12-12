-- Stage 6 shadow compute: lets the recorder's read-only login (vg_rec_ro) read what the session loader and the comparison need. WRITES (grants).
-- Apply once, as postgres, after the owner agrees. SELECT only; nothing is created. Undo: REVOKE SELECT ON <the tables below> FROM vg_rec_ro;
-- Before: vg_rec_ro could read trading_calendar, price_bars, signal_components, broker_levels (sql/v2_reader_role.sql). The loader of vg-db also
-- reads the ten below (checked on the server 2026-12-12 with has_table_privilege); signal_log is what the comparison reads for tags.
\set ON_ERROR_STOP on
BEGIN;
GRANT SELECT ON public.broker_flows, public.broker_inventory, public.corp_actions, public.disclosure_filings, public.disclosure_holdings,
    public.done_by_price, public.free_float_monthly, public.index_bars, public.ownership_monthly, public.signal_log TO vg_rec_ro;
COMMIT;
