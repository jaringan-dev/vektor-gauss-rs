-- Adds the tape tables of the stock page, tab Tape, to the read-only web role (D-022). WRITES (grants). Apply once, as postgres, after the owner agrees.
-- SELECT only. Undo: REVOKE SELECT ON public.trade_tape, public.trade_flow_1m FROM vg_web_ro;
\set ON_ERROR_STOP on
BEGIN;
GRANT SELECT ON public.trade_tape, public.trade_flow_1m TO vg_web_ro;
COMMIT;
