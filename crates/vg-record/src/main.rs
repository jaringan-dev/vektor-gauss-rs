//! vg-record: the daily forward recorder (stage 4).
//!
//!   vg-record record  [--date YYYY-MM-DD] [--dry-run]       one attempt for a session (default: the latest trading day up to today, WIB)
//!   vg-record parity  --tsv FILE|- [--last N]               rows from an export (sql/freq_prices_*.sql), for parity with examples/freq_count.rs; no database
//!   vg-record eval    --tsv FILE                            forward evaluation of the recorded rows (sql/forward_export.sql); needs the registry approval line
//!   vg-record eval    --explore --tsv FILE|- --from D --to D  measurement check on exploration data before 2025 (never the sealed period)
//!
//! Environment (never in the repository): VG_RO_URL = libpq URL of role vg_ro (reads), VG_V2_URL = URL of role vg_v2 (writes schema v2 only).
//! Exit code: 0 = recorded, already recorded, nothing to do, or waiting (the timer tries again); 1 = failed.

use std::collections::BTreeMap;
use std::process::ExitCode;

use vg_core::setup::FlowState;
use vg_core::Date;
use vg_db::{queries, rows, PgSource, Source};
use vg_record::compute::{arm_counts, compute_rows, compute_rows_ref, Inputs, HISTORY_CAP};
use vg_record::d5::{self, Life};
use vg_record::eval::{self, Market, Obs};
use vg_record::export::{self, parse_date};
use vg_record::gate::{decide, Counts, Gate};
use vg_record::sqlgen::{record_sql, run_sql};

fn fmt(d: Date) -> String {
    export::fmt(d)
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn one(src: &mut dyn Source, sql: &str) -> Result<String, String> {
    let r = src.query(sql).map_err(err)?;
    r.first()
        .and_then(|r| r.first().cloned().flatten())
        .ok_or_else(|| format!("no row: {sql}"))
}

fn count(src: &mut dyn Source, sql: &str) -> Result<usize, String> {
    one(src, sql)?.parse().map_err(|_| format!("not a number: {sql}"))
}

/// Inputs from the database, with the same queries as production loading (`vg_db::queries`) plus the flow and buyer ladders of the session.
fn load_inputs(src: &mut dyn Source, session: Date) -> Result<(Inputs, Counts), String> {
    let lit = format!("DATE '{}'", fmt(session));
    let mut cal: Vec<Date> = src
        .query(&queries::calendar(session, HISTORY_CAP))
        .map_err(err)?
        .iter()
        .map(|r| rows::date(&r[0]))
        .collect::<Result<_, _>>()
        .map_err(err)?;
    cal.reverse();
    let in_calendar = cal.last() == Some(&session);
    let prev = if cal.len() >= 2 { Some(cal[cal.len() - 2]) } else { None };
    let mut inp = Inputs {
        session: Some(session),
        cal: cal.clone(),
        ..Inputs::default()
    };
    for r in src.query(&queries::bars(&cal)).map_err(err)? {
        inp.bars
            .entry(rows::text(&r[0]).map_err(err)?)
            .or_default()
            .insert(rows::date(&r[1]).map_err(err)?, rows::bar(&r[2..17]).map_err(err)?);
    }
    for r in src
        .query(&format!(
            "SELECT ticker, bpi3::float8, bpi_overlap3::float8 FROM signal_components WHERE session_date = {lit} AND bpi3 IS NOT NULL"
        ))
        .map_err(err)?
    {
        if let (Some(b), Some(o)) = (rows::f64_opt(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?) {
            inp.flow.insert(rows::text(&r[0]).map_err(err)?, (b, o as usize));
        }
    }
    for r in src
        .query(&format!(
            "SELECT ticker, val::float8, avg_price::float8 FROM broker_levels WHERE session_date = {lit} AND side = 'B' AND rank <= 3 ORDER BY ticker, rank"
        ))
        .map_err(err)?
    {
        inp.buyers.entry(rows::text(&r[0]).map_err(err)?).or_default().push((rows::f64_opt(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?));
    }
    let pl = prev.map_or("NULL".to_string(), |d| format!("DATE '{}'", fmt(d)));
    let c = Counts {
        in_calendar,
        bars: count(src, &format!("SELECT count(*) FROM price_bars WHERE session_date = {lit}"))?,
        bars_prev: count(src, &format!("SELECT count(*) FROM price_bars WHERE session_date = {pl}"))?,
        flow: count(src, &format!("SELECT count(*) FROM signal_components WHERE session_date = {lit} AND bpi3 IS NOT NULL"))?,
        flow_prev: count(src, &format!("SELECT count(*) FROM signal_components WHERE session_date = {pl} AND bpi3 IS NOT NULL"))?,
        buyers: count(src, &format!("SELECT count(DISTINCT ticker) FROM broker_levels WHERE session_date = {lit} AND side = 'B' AND rank <= 3"))?,
        buyers_prev: count(src, &format!("SELECT count(DISTINCT ticker) FROM broker_levels WHERE session_date = {pl} AND side = 'B' AND rank <= 3"))?,
    };
    Ok((inp, c))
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

const SEALED_FROM: (i32, u8, u8) = (2025, 1, 1);
/// Pre-registration of the forward questions; `eval` on forward rows refuses to run until it carries the owner's approval line.
const FORWARD_REGISTRY: &str = "docs/registry/FORWARD-QUESTIONS-1.md";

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
        let reg = std::fs::read_to_string(FORWARD_REGISTRY).unwrap_or_default();
        if !reg
            .lines()
            .any(|l| l.trim_start().starts_with("Disetujui pemilik:") && l.chars().any(|c| c.is_ascii_digit()))
        {
            return Err(format!(
                "REFUSED: {FORWARD_REGISTRY} is missing or has no line `Disetujui pemilik: YYYY-MM-DD`. The forward questions must be registered before the first look at forward results (run from the repository root)."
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
    let market = Market::new(&e.cal, &e.bars);
    let (mut days, mut no_exit, mut bad) = (Vec::<Vec<Obs>>::new(), 0usize, 0usize);
    let mut first_last = None;
    let mut lives: Vec<Life> = Vec::new();
    let mut waiting = 0usize;
    if explore {
        let (from, to) = explore_range.ok_or("--explore needs --from and --to")?;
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
        first_last = Some((e.cal[first], e.cal[last]));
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
            days.push(obs);
            no_exit += n;
            bad += b;
        }
    } else {
        let mut by_day: BTreeMap<Date, Vec<&export::SnapRow>> = BTreeMap::new();
        for r in &e.snap {
            by_day.entry(r.session).or_default().push(r);
        }
        let mut later: BTreeMap<&str, BTreeMap<Date, FlowState>> = BTreeMap::new();
        for r in &e.snap {
            later.entry(r.ticker.as_str()).or_default().insert(r.session, r.flow);
        }
        for (t, rows) in &by_day {
            let Some(i) = e.cal.iter().position(|d| d == t) else {
                continue;
            };
            if i + eval::HORIZON >= e.cal.len() {
                waiting += 1; // t+5 has not happened yet
            } else {
                let (obs, n, b) = eval::observe(
                    &market,
                    i,
                    rows.iter()
                        .filter(|r| r.liquid)
                        .map(|r| (r.ticker.as_str(), r.a, r.b, r.c)),
                );
                days.push(obs);
                no_exit += n;
                bad += b;
                first_last = Some((first_last.map_or(*t, |x: (Date, Date)| x.0), *t));
            }
            for r in rows.iter().filter(|r| r.b) {
                if let (Some(z), Some(tb)) = (r.zone, e.bars.get(&r.ticker)) {
                    lives.push(d5::lifecycle(
                        &d5::zone_from(z.0, z.1, z.2, z.3),
                        i,
                        &e.cal,
                        tb,
                        later.get(r.ticker.as_str()).unwrap_or(&BTreeMap::new()),
                    ));
                }
            }
        }
    }
    let report = eval::evaluate(&days);
    let (lo, hi) = first_last.map_or(("-".into(), "-".into()), |(a, b)| (export::fmt(a), export::fmt(b)));
    println!(
        "# {} evaluation, signal days {lo} .. {hi} ({} measurable days; {waiting} recorded sessions waiting for t+5)\n",
        if explore { "Exploration" } else { "Forward" },
        report.days
    );
    println!("Entry VWAP t+1, exit close t+5, cost scenario B, liquid only, dividends not adjusted. Dropped: {no_exit} ticker-days without t+1 trade or t+5 price; {bad} with VWAP outside the day's range.\n");
    if !explore && !report.minimum_met {
        println!("{}", eval::counts_table(&report));
        println!(
            "Results WITHHELD: F.2 minimum for B not met ({} signals of {}, {} days of {}). Returns are not shown before that, so there is nothing to peek at.",
            report.signals[2], eval::MIN_SIGNALS, report.signal_days[2], eval::MIN_DAYS
        );
        println!("\nB setups so far: {}", lives.len());
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", eval::full_table(&report));
    println!(
        "F.2 minimum sample (300 signals and 60 days) for B: {} ({} signals, {} days).",
        if report.minimum_met { "met" } else { "NOT met" },
        report.signals[2],
        report.signal_days[2]
    );
    if !lives.is_empty() {
        println!("\nD.4/D.5 {}", d5::summary(&lives));
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.first().map(String::as_str) {
        Some("record") => record(&args[1..]),
        Some("parity") => parity(&args[1..]),
        Some("eval") => eval_cmd(&args[1..]),
        _ => Err("usage: vg-record record [--date D] [--dry-run] | parity --tsv FILE|- [--last N] | eval --tsv FILE | eval --explore --tsv FILE|- --from D --to D".into()),
    };
    match out {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vg-record: {e}");
            ExitCode::FAILURE
        }
    }
}
