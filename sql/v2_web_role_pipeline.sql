-- Adds the two logs of the System page, tab Pipeline, to the read-only web role (D-022). WRITES (grants). Apply once, as postgres, after the owner agrees.
-- SELECT only. run_log also holds error text; the page never reads that column. Undo: REVOKE SELECT ON public.run_log, public.feed_call_log FROM vg_web_ro;
\set ON_ERROR_STOP on
BEGIN;
GRANT SELECT ON public.run_log, public.feed_call_log TO vg_web_ro;
COMMIT;
