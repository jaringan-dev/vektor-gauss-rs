-- Morning check of the forward record. READ ONLY; run on the VPS as the recorder's reader:
--   ssh ... 'set -a; . ~/.vg-record.env; set +a; psql "$VG_RO_URL" -X -f -' < deploy/check_forward.sql
\echo == last 12 attempts
SELECT run_id, session_date, status, rows_written, left(coalesce(reason, ''), 60) AS reason, to_char(finished_at AT TIME ZONE 'Asia/Jakarta', 'MM-DD HH24:MI') AS finished_wib FROM v2.recorder_runs ORDER BY run_id DESC LIMIT 12;
\echo == recorded sessions (forward = written before 08:00 WIB the next day)
SELECT session_date, count(*) AS tickers, count(*) FILTER (WHERE evidence = 'forward') AS forward, count(*) FILTER (WHERE arm_a) AS a, count(*) FILTER (WHERE arm_b) AS b, count(*) FILTER (WHERE arm_c) AS c, to_char(min(computed_at) AT TIME ZONE 'Asia/Jakarta', 'MM-DD HH24:MI') AS first_write_wib FROM v2.setup_snapshot GROUP BY 1 ORDER BY 1 DESC LIMIT 10;
\echo == trading sessions with no forward record (should be empty from 2026-12-09 on; the forward count starts at 2026-12-10)
SELECT c.session_date FROM trading_calendar c WHERE c.session_date >= DATE '2026-12-09' AND c.session_date < (now() AT TIME ZONE 'Asia/Jakarta')::date AND NOT EXISTS (SELECT 1 FROM v2.setup_snapshot s WHERE s.session_date = c.session_date AND s.evidence = 'forward') ORDER BY 1;
