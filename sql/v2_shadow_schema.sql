-- Stage 6 shadow compute (STAGE6-PLAN): one summary row per night, written by `vg-record shadow`. WRITES (creates a table). Apply once, as postgres,
-- after the owner agrees. Additive: touches nothing in schema public. Undo: DROP TABLE v2.shadow_runs;
-- The shadow command recomputes the session with vg-core and compares it with what Python STORED (signal_components, signal_log); it keeps no
-- computed values, only the outcome of the comparison, so nothing here can be mistaken for production data.
\set ON_ERROR_STOP on
BEGIN;
CREATE TABLE v2.shadow_runs (
    run_id          bigserial PRIMARY KEY,
    session_date    date        NOT NULL,
    started_at      timestamptz NOT NULL DEFAULT now(),
    finished_at     timestamptz NOT NULL DEFAULT now(),
    status          text        NOT NULL CHECK (status IN ('same', 'different', 'skipped', 'failed')),
    reason          text,
    tickers_rust    integer     NOT NULL DEFAULT 0,
    tickers_python  integer     NOT NULL DEFAULT 0,
    cells_compared  integer     NOT NULL DEFAULT 0,
    cells_different integer     NOT NULL DEFAULT 0,
    tag_diffs       integer     NOT NULL DEFAULT 0,
    detail          text        CHECK (length(detail) <= 8000),
    binary_version  text        NOT NULL
);
CREATE INDEX shadow_runs_session ON v2.shadow_runs (session_date, run_id);

CREATE TRIGGER refuse BEFORE UPDATE OR DELETE ON v2.shadow_runs FOR EACH ROW EXECUTE FUNCTION v2.refuse();
CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON v2.shadow_runs FOR EACH STATEMENT EXECUTE FUNCTION v2.refuse();

GRANT SELECT, INSERT ON v2.shadow_runs TO vg_v2;
GRANT USAGE ON SEQUENCE v2.shadow_runs_run_id_seq TO vg_v2;
GRANT SELECT ON v2.shadow_runs TO vg_ro, vg_rec_ro, vg_web_ro;
COMMIT;
