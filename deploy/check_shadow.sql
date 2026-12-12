-- Check of the stage 6 shadow compute (STAGE6-PLAN). READ ONLY; run on the VPS as the recorder's reader:
--   ssh ... 'set -a; . ~/.vg-record.env; set +a; psql "$VG_RO_URL" -X -f -' < deploy/check_shadow.sql
-- Pass: 20 trading days (counted from 2026-12-11) whose latest conclusive row is 'same', or 'different' rows whose cause is explained and logged.
\echo == last 12 rows
SELECT run_id, session_date, status, tickers_rust AS rust, tickers_python AS python, cells_compared AS cells, cells_different AS diff_cells, tag_diffs, left(coalesce(reason, ''), 50) AS reason, to_char(finished_at AT TIME ZONE 'Asia/Jakarta', 'MM-DD HH24:MI') AS finished_wib FROM v2.shadow_runs ORDER BY run_id DESC LIMIT 12;
\echo == one line per session (latest conclusive row; 'same' and 'different' count, 'skipped' does not)
SELECT DISTINCT ON (session_date) session_date, status, tickers_rust AS rust, tickers_python AS python, cells_different AS diff_cells, tag_diffs FROM v2.shadow_runs WHERE status IN ('same', 'different') AND session_date >= DATE '2026-12-11' ORDER BY session_date, run_id DESC;
\echo == the count: days with latest row same / different, of 20
WITH latest AS (SELECT DISTINCT ON (session_date) session_date, status FROM v2.shadow_runs WHERE status IN ('same', 'different') AND session_date >= DATE '2026-12-11' ORDER BY session_date, run_id DESC)
SELECT count(*) FILTER (WHERE status = 'same') AS same_days, count(*) FILTER (WHERE status = 'different') AS different_days, 20 - count(*) FILTER (WHERE status = 'same') AS same_days_still_needed FROM latest;
\echo == trading sessions since 2026-12-11 with no conclusive row (should be empty; today is excluded)
SELECT c.session_date FROM trading_calendar c WHERE c.session_date >= DATE '2026-12-11' AND c.session_date < (now() AT TIME ZONE 'Asia/Jakarta')::date AND NOT EXISTS (SELECT 1 FROM v2.shadow_runs s WHERE s.session_date = c.session_date AND s.status IN ('same', 'different')) ORDER BY 1;
\echo == differences, first 40 lines, only for sessions whose latest conclusive row is 'different' (empty when all same)
SELECT session_date, run_id, line FROM (SELECT * FROM (SELECT DISTINCT ON (session_date) session_date, run_id, status, detail FROM v2.shadow_runs WHERE status IN ('same', 'different') ORDER BY session_date, run_id DESC) l WHERE status = 'different') d, LATERAL unnest(string_to_array(d.detail, E'\n')) WITH ORDINALITY AS u(line, n) WHERE n <= 40 ORDER BY session_date, n;
