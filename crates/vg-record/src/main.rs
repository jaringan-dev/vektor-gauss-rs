//! vg-record: the daily forward recorder (stage 4).
//!
//!   vg-record record  [--date YYYY-MM-DD] [--dry-run]       one attempt for a session (default: the latest trading day up to today, WIB)
//!   vg-record shadow  [--date YYYY-MM-DD] [--dry-run]       stage 6: recompute the session with vg-core, compare with what Python stored, write one row to v2.shadow_runs
//!   vg-record parity  --tsv FILE|- [--last N]               rows from an export (sql/freq_prices_*.sql), for parity with examples/freq_count.rs; no database
//!   vg-record eval    --tsv FILE                            forward evaluation of the recorded rows (sql/forward_export.sql); needs the registry approval line
//!   vg-record eval    --explore --tsv FILE|- --from D --to D  measurement check on exploration data before 2025 (never the sealed period)
//!
//! Environment (never in the repository): VG_RO_URL = libpq URL of role vg_ro (reads), VG_V2_URL = URL of role vg_v2 (writes schema v2 only).
//! Exit code: 0 = recorded, already recorded, nothing to do, or waiting (the timer tries again); 1 = failed.

use std::collections::BTreeMap;
use std::process::ExitCode;

use vg_core::Date;
use vg_db::shadow::compare_session;
use vg_db::PgSource;
use vg_record::compute::{arm_counts, compute_rows, compute_rows_ref};
use vg_record::eval::{self, Market};
use vg_record::export::{self, parse_date};
use vg_record::forward::{self, Forward};
use vg_record::gate::{decide, Gate};
use vg_record::load::{count, err, load_inputs, one};
use vg_record::shadow::{shadow_sql, status_of, Status};
use vg_record::sqlgen::{record_sql, run_sql};

fn fmt(d: Date) -> String {
    export::fmt(d)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn record(args: &[String]) -> Result<ExitCode, String> {
    let dry = args.iter().any(|a| a == "--dry-run");
    let ro_url = std::env::var("VG_RO_URL").map_err(|_| "VG_RO_URL is not set")?;
    let mut ro = PgSource::connect(&ro_url).map_err(err)?;
    let session = match arg(args, "--date") {
        Some(d) => parse_date(&d)?,
        None => parse_date(&one(&mut ro, "SELECT max(session_date)::text FROM trading_calendar WHERE session_date <= (now() AT TIME ZONE 'Asia/Jakarta')::date")?)?,
    };
    let started = one(&mut ro, "SELECT now()::text")?;
    let lit = format!("DATE '{}'", fmt(session));
    if !dry
        && count(
            &mut ro,
            &format!("SELECT count(*) FROM v2.recorder_runs WHERE session_date = {lit} AND status = 'ok'"),
        )? > 0
    {
        println!("{}: already recorded", fmt(session));
        return Ok(ExitCode::SUCCESS);
    }
    let (inp, counts) = load_inputs(&mut ro, session)?;
    let write = |sql: String| -> Result<(), String> {
        let url = std::env::var("VG_V2_URL").map_err(|_| "VG_V2_URL is not set")?;
        let mut c = postgres::Client::connect(&url, postgres::NoTls).map_err(err)?;
        c.batch_execute(&sql).map_err(err)
    };
    match decide(&counts) {
        Gate::NotATradingDay => {
            println!("{}: not a trading day, nothing to record", fmt(session));
            Ok(ExitCode::SUCCESS)
        }
        Gate::Wait(reason) => {
            let past = one(
                &mut ro,
                &format!(
                    "SELECT ((now() AT TIME ZONE 'Asia/Jakarta') >= ({lit} + 1)::timestamp + interval '7 hours')::text"
                ),
            )? == "true";
            let status = if past { "missed" } else { "waiting" };
            println!("{}: {status}: {reason}", fmt(session));
            if !dry {
                write(run_sql(session, &started, status, Some(&reason), 0))?;
            }
            Ok(if past { ExitCode::FAILURE } else { ExitCode::SUCCESS })
        }
        Gate::Ready => {
            let rows = compute_rows(&inp);
            let (a, b, c) = arm_counts(&rows);
            println!("{}: {} tickers, arms A={a} B={b} C={c}", fmt(session), rows.len());
            if dry {
                for r in rows.iter().filter(|r| r.arm_b) {
                    println!("  B {} close={:?} zone={:?}", r.ticker, r.close, r.zone);
                }
                return Ok(ExitCode::SUCCESS);
            }
            write(record_sql(&rows, &started).map_err(|e| format!("refused ticker {:?}", e.0))?)?;
            println!("recorded");
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Stage 6: one nightly comparison of the Rust computation with the rows Python stored. Writes one row to `v2.shadow_runs`; reads production, changes nothing there.
/// Exit code: 0 = compared (same or different: the check script reports it), already compared, nothing to do, or waiting for Python; 1 = failed or skipped past the deadline.
fn shadow(args: &[String]) -> Result<ExitCode, String> {
    let dry = args.iter().any(|a| a == "--dry-run");
    let ro_url = std::env::var("VG_RO_URL").map_err(|_| "VG_RO_URL is not set")?;
    let mut ro = PgSource::connect(&ro_url).map_err(err)?;
    let session = match arg(args, "--date") {
        Some(d) => parse_date(&d)?,
        None => parse_date(&one(&mut ro, "SELECT max(session_date)::text FROM trading_calendar WHERE session_date <= (now() AT TIME ZONE 'Asia/Jakarta')::date")?)?,
    };
    let lit = format!("DATE '{}'", fmt(session));
    if count(
        &mut ro,
        &format!("SELECT count(*) FROM trading_calendar WHERE session_date = {lit}"),
    )? == 0
    {
        println!("{}: not a trading day, nothing to compare", fmt(session));
        return Ok(ExitCode::SUCCESS);
    }
    if !dry
        && count(
            &mut ro,
            &format!(
                "SELECT count(*) FROM v2.shadow_runs WHERE session_date = {lit} AND status IN ('same', 'different')"
            ),
        )? > 0
    {
        println!("{}: already compared", fmt(session));
        return Ok(ExitCode::SUCCESS);
    }
    let started = one(&mut ro, "SELECT now()::text")?;
    let write = |sql: String| -> Result<(), String> {
        let url = std::env::var("VG_V2_URL").map_err(|_| "VG_V2_URL is not set")?;
        let mut c = postgres::Client::connect(&url, postgres::NoTls).map_err(err)?;
        c.batch_execute(&sql).map_err(err)
    };
    // The comparison runs after Python's end-of-day: until it has stored the session there is nothing to compare with.
    if count(
        &mut ro,
        &format!("SELECT count(*) FROM signal_components WHERE session_date = {lit}"),
    )? == 0
    {
        let past = one(
            &mut ro,
            &format!(
                "SELECT ((now() AT TIME ZONE 'Asia/Jakarta') >= ({lit} + 1)::timestamp + interval '7 hours')::text"
            ),
        )? == "true";
        let reason = "Python has not stored this session (signal_components is empty)";
        println!(
            "{}: {}: {reason}",
            fmt(session),
            if past { "skipped" } else { "waiting" }
        );
        if past && !dry {
            write(shadow_sql(
                session,
                &started,
                Status::Skipped,
                Some(reason),
                &Default::default(),
            ))?;
        }
        return Ok(if past { ExitCode::FAILURE } else { ExitCode::SUCCESS });
    }
    let outcome = compare_session(&mut ro, session).map_err(err)?;
    let status = status_of(&outcome);
    println!(
        "{}: {}: rust {} / python {} tickers, {} cells compared, {} different, {} tag differences",
        fmt(session),
        status.as_str(),
        outcome.tickers_rust,
        outcome.tickers_python,
        outcome.cells_compared,
        outcome.cells_different,
        outcome.tag_diffs
    );
    for line in outcome.differences.iter().take(10) {
        println!("  {line}");
    }
    if !dry {
        write(shadow_sql(session, &started, status, None, &outcome))?;
        println!("recorded");
    }
    Ok(ExitCode::SUCCESS)
}

const SEALED_FROM: (i32, u8, u8) = (2025, 1, 1);

fn read_text(path: &str) -> Result<String, String> {
    let mut text = String::new();
    if path == "-" {
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).map_err(err)?;
    } else {
        text = std::fs::read_to_string(path).map_err(err)?;
    }
    Ok(text)
}

/// Per-day arm counts from an export, through the same `compute_rows` the recorder uses (no buyers: arms do not depend on the zone).
fn parity(args: &[String]) -> Result<ExitCode, String> {
    let path = arg(args, "--tsv").ok_or("--tsv FILE|- is required")?;
    let last: usize = arg(args, "--last").map_or(Ok(20), |v| v.parse().map_err(|_| "bad --last"))?;
    let e = export::parse(&read_text(&path)?, |_| true)?;
    println!("date\tA\tB\tC\tB tickers");
    for i in e.cal.len().saturating_sub(last)..e.cal.len() {
        let flow = e.flow.get(&e.cal[i]).cloned().unwrap_or_default();
        let rows = compute_rows_ref(&e.cal[..=i], &e.bars, &flow, &BTreeMap::new());
        let (a, b, c) = arm_counts(&rows);
        let bt: Vec<&str> = rows.iter().filter(|r| r.arm_b).map(|r| r.ticker.as_str()).collect();
        println!("{}\t{a}\t{b}\t{c}\t{}", export::fmt(e.cal[i]), bt.join(","));
    }
    Ok(ExitCode::SUCCESS)
}

/// `eval --tsv FILE`: forward rows. `eval --explore --tsv FILE|- --from D --to D`: recompute the arms from an export and measure them,
/// only before the sealed period (this mode never loads data from 2025-01-01 on); it exists to show that this code measures like `final_test`.
fn eval_cmd(args: &[String]) -> Result<ExitCode, String> {
    let path = arg(args, "--tsv").ok_or("--tsv FILE|- is required")?;
    let explore = args.iter().any(|a| a == "--explore");
    let sealed = Date::new(SEALED_FROM.0, SEALED_FROM.1, SEALED_FROM.2);
    if !explore {
        let reg = std::fs::read_to_string(forward::REGISTRY).unwrap_or_default();
        if !forward::registry_approved(&reg) {
            return Err(format!(
                "REFUSED: {} is missing or has no line `Disetujui pemilik: YYYY-MM-DD`. The forward questions must be registered before the first look at forward results (run from the repository root).",
                forward::REGISTRY
            ));
        }
    }
    let explore_range = if explore {
        let from = parse_date(&arg(args, "--from").ok_or("--from is required")?)?;
        let to = parse_date(&arg(args, "--to").ok_or("--to is required")?)?;
        if to >= sealed {
            return Err("REFUSED: --explore never reaches the sealed period (2025-01-01 on); use the recorded forward rows instead".into());
        }
        Some((from, to))
    } else {
        None
    };
    let text = read_text(&path)?;
    let e = export::parse(&text, |d| !explore || d < sealed)?;
    drop(text);
    if e.cal.len() <= eval::HORIZON {
        return Err("fewer sessions than the horizon: nothing to measure yet".into());
    }
    let f = if let Some((from, to)) = explore_range {
        let market = Market::new(&e.cal, &e.bars);
        let first = e
            .cal
            .iter()
            .position(|d| *d >= from)
            .ok_or("FROM not in the calendar")?;
        let last = e
            .cal
            .iter()
            .rposition(|d| *d <= to)
            .ok_or("TO not in the calendar")?
            .min(e.cal.len() - 1 - eval::HORIZON);
        let mut f = Forward {
            first_last: Some((e.cal[first], e.cal[last])),
            ..Forward::default()
        };
        for i in first..=last {
            let flow = e.flow.get(&e.cal[i]).cloned().unwrap_or_default();
            let rows = compute_rows_ref(&e.cal[..=i], &e.bars, &flow, &BTreeMap::new());
            let (obs, n, b) = eval::observe(
                &market,
                i,
                rows.iter()
                    .filter(|r| r.liquid)
                    .map(|r| (r.ticker.as_str(), r.arm_a, r.arm_b, r.arm_c)),
            );
            f.days.push(obs);
            f.no_exit += n;
            f.bad += b;
        }
        f
    } else {
        forward::analyse(&e)
    };
    println!(
        "{}",
        forward::text_report(&f, if explore { "Exploration" } else { "Forward" }, !explore)
    );
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.first().map(String::as_str) {
        Some("record") => record(&args[1..]),
        Some("shadow") => shadow(&args[1..]),
        Some("parity") => parity(&args[1..]),
        Some("eval") => eval_cmd(&args[1..]),
        _ => Err("usage: vg-record record [--date D] [--dry-run] | shadow [--date D] [--dry-run] | parity --tsv FILE|- [--last N] | eval --tsv FILE | eval --explore --tsv FILE|- --from D --to D".into()),
    };
    match out {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vg-record: {e}");
            ExitCode::FAILURE
        }
    }
}
