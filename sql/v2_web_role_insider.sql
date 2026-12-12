-- Adds the form rows of the Insider filings tab (Screener) to the read-only web role (D-022). WRITES (a grant). Apply once, as postgres, after the owner agrees.
-- SELECT only. Undo: REVOKE SELECT ON public.disclosure_holdings FROM vg_web_ro;
\set ON_ERROR_STOP on
BEGIN;
GRANT SELECT ON public.disclosure_holdings TO vg_web_ro;
COMMIT;
