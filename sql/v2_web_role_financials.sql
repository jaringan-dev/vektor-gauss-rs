-- Adds the statements table of the stock page, tab Financials, to the read-only web role (D-022). WRITES (a grant). Apply once, as postgres, after the owner agrees.
-- SELECT only. Undo: REVOKE SELECT ON public.financial_statements FROM vg_web_ro;
\set ON_ERROR_STOP on
BEGIN;
GRANT SELECT ON public.financial_statements TO vg_web_ro;
COMMIT;
