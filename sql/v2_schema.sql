-- v2 forward recorder schema (stage 4). WRITES. Apply once, as postgres, only after the owner confirms the exact text (docs/DECISIONS.md D-019).
-- Additive: touches nothing in schema public. Undo: DROP SCHEMA v2 CASCADE; DROP ROLE vg_v2;
-- The password is NOT in this file: set it separately from the server, reading it from stdin, never from argv or a log:
--   ALTER ROLE vg_v2 PASSWORD '...';
-- Guarantee (honest scope): the recorder role cannot rewrite history, and triggers stamp the time and the evidence label on the server. A database
-- superuser can still change anything; this protects against recorder bugs and against rewriting by accident, not against the server owner.
\set ON_ERROR_STOP on
BEGIN;

CREATE ROLE vg_v2 LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT CONNECTION LIMIT 4;
CREATE SCHEMA v2;                       -- owned by postgres, so vg_v2 cannot change table definitions or triggers
GRANT USAGE ON SCHEMA v2 TO vg_v2, vg_ro;

-- One row per ticker per session, ALL tickers with a bar that day (not only signals), so questions such as "arm A against the liquid universe" stay answerable.
CREATE TABLE v2.setup_snapshot (
    session_date       date             NOT NULL,
    ticker             text             NOT NULL,
    liquid             boolean          NOT NULL,
    flow_state         text,                        -- stored bpi3/overlap3 mapped by vg_core::setup::flow_state
    bpi3               double precision,
    overlap3           integer,
    trend              text,
    squeeze_recent     boolean,
    breakout           boolean,
    status             text             NOT NULL,   -- vg_core::setup::SetupStatus label
    arm_a              boolean          NOT NULL,
    arm_b              boolean          NOT NULL,
    arm_c              boolean          NOT NULL,
    close              double precision,
    day_value          double precision,
    zone_lower         double precision,           -- only when a zone exists (arm B)
    zone_upper         double precision,
    zone_mid           double precision,
    stop               double precision,
    params_version     text             NOT NULL,   -- e.g. 2.0.0
    freeze_fingerprint text             NOT NULL,   -- manifest fingerprint of freeze/v2.0.0.sha256
    binary_version     text             NOT NULL,   -- git commit of vg-record
    computed_at        timestamptz      NOT NULL,   -- overwritten by the trigger with now(); the client cannot choose it
    evidence           text             NOT NULL,   -- set by the trigger: forward | late
    PRIMARY KEY (session_date, ticker)
);

-- Later lifecycle of a setup (D.3 to D.5). Empty until stage 4.6.
CREATE TABLE v2.setup_events (
    session_date date NOT NULL,
    ticker       text NOT NULL,
    event        text NOT NULL CHECK (event IN ('TRIGGERED', 'CANCELLED', 'EXPIRED', 'STOP', 'TARGET', 'TIME')),
    event_date   date NOT NULL,
    price        double precision,
    computed_at  timestamptz NOT NULL,
    PRIMARY KEY (session_date, ticker, event)
);

-- One row per attempt, so a missed day is visible instead of silently absent.
CREATE TABLE v2.recorder_runs (
    run_id         bigserial PRIMARY KEY,
    session_date   date        NOT NULL,
    started_at     timestamptz NOT NULL,
    finished_at    timestamptz NOT NULL DEFAULT now(),
    status         text        NOT NULL CHECK (status IN ('ok', 'waiting', 'missed', 'failed')),
    reason         text,
    rows_written   integer     NOT NULL DEFAULT 0,
    binary_version text        NOT NULL
);

-- Server-side stamping. Deadline: 08:00 WIB on the calendar day after the session. Friday sessions get the same (conservative) deadline: Saturday 08:00.
CREATE FUNCTION v2.stamp() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.computed_at := now();
    IF TG_TABLE_NAME = 'setup_snapshot' THEN
        NEW.evidence := CASE
            WHEN now() < ((NEW.session_date + 1)::timestamp + interval '8 hours') AT TIME ZONE 'Asia/Jakarta' THEN 'forward'
            ELSE 'late' END;
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION v2.refuse() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'v2.% is append-only', TG_TABLE_NAME;
END $$;

CREATE TRIGGER stamp   BEFORE INSERT ON v2.setup_snapshot FOR EACH ROW EXECUTE FUNCTION v2.stamp();
CREATE TRIGGER stamp   BEFORE INSERT ON v2.setup_events   FOR EACH ROW EXECUTE FUNCTION v2.stamp();
CREATE TRIGGER refuse  BEFORE UPDATE OR DELETE ON v2.setup_snapshot FOR EACH ROW EXECUTE FUNCTION v2.refuse();
CREATE TRIGGER refuse  BEFORE UPDATE OR DELETE ON v2.setup_events   FOR EACH ROW EXECUTE FUNCTION v2.refuse();
CREATE TRIGGER refuse  BEFORE UPDATE OR DELETE ON v2.recorder_runs  FOR EACH ROW EXECUTE FUNCTION v2.refuse();
CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON v2.setup_snapshot FOR EACH STATEMENT EXECUTE FUNCTION v2.refuse();
CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON v2.setup_events   FOR EACH STATEMENT EXECUTE FUNCTION v2.refuse();

-- Privileges: the recorder may only INSERT and SELECT here, and has nothing in public. vg_ro may read (for /eval and checks).
GRANT SELECT, INSERT ON v2.setup_snapshot, v2.setup_events, v2.recorder_runs TO vg_v2;
GRANT USAGE ON SEQUENCE v2.recorder_runs_run_id_seq TO vg_v2;
GRANT SELECT ON v2.setup_snapshot, v2.setup_events, v2.recorder_runs TO vg_ro;
REVOKE ALL ON SCHEMA public FROM vg_v2;

COMMIT;
