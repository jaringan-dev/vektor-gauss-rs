//! vg-record: the daily forward recorder (stage 4).
//!
//!   vg-record record  [--date YYYY-MM-DD] [--dry-run]       one attempt for a session (default: the latest trading day up to today, WIB)
//!   vg-record parity  --tsv FILE|- [--last N]               rows from an export (sql/freq_prices_*.sql), for parity with examples/freq_count.rs; no database
//!
//! Environment (never in the repository): VG_RO_URL = libpq URL of role vg_ro (reads), VG_V2_URL = URL of role vg_v2 (writes schema v2 only).
//! Exit code: 0 = recorded, already recorded, nothing to do, or waiting (the timer tries again); 1 = failed.

use std::collections::BTreeMap;
use std::process::ExitCode;

use vg_core::{Bar, Date};
use vg_db::{queries, rows, PgSource, Source};
use vg_record::compute::{arm_counts, compute_rows, Inputs, HISTORY_CAP};
use vg_record::gate::{decide, Counts, Gate};
use vg_record::sqlgen::{record_sql, run_sql};

fn parse_date(s: &str) -> Result<Date, String> {
    let p: Vec<&str> = s.split('-').collect();
    match p.as_slice() {
        [y, m, d] => Ok(Date::new(
            y.parse().map_err(|_| format!("bad date {s}"))?,
            m.parse().map_err(|_| format!("bad date {s}"))?,
            d.parse().map_err(|_| format!("bad date {s}"))?,
        )),
        _ => Err(format!("bad date {s}")),
    }
}

fn fmt(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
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

fn num(s: &str) -> Option<f64> {
    (s != "\\N").then(|| s.parse().unwrap())
}

/// Per-day arm counts from an export, through the same `compute_rows` the recorder uses (no buyers: arms do not depend on the zone).
fn parity(args: &[String]) -> Result<ExitCode, String> {
    let path = arg(args, "--tsv").ok_or("--tsv FILE|- is required")?;
    let last: usize = arg(args, "--last").map_or(Ok(20), |v| v.parse().map_err(|_| "bad --last"))?;
    let mut text = String::new();
    if path == "-" {
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).map_err(err)?;
    } else {
        text = std::fs::read_to_string(&path).map_err(err)?;
    }
    let (mut section, mut cal) = ("", Vec::<Date>::new());
    let mut bars: BTreeMap<String, BTreeMap<Date, Bar>> = BTreeMap::new();
    let mut flow: BTreeMap<(Date, String), (f64, usize)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(n) = line.strip_prefix('#') {
            section = Box::leak(n.to_string().into_boxed_str());
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match section {
            "cal" => cal.push(parse_date(f[0])?),
            "price" => {
                bars.entry(f[1].to_string()).or_default().insert(
                    parse_date(f[0])?,
                    Bar {
                        close: num(f[2]),
                        prev: num(f[3]),
                        high: num(f[4]),
                        low: num(f[5]),
                        volume: num(f[6]),
                        value: num(f[7]),
                        source_tier: f[8].parse().unwrap_or(0),
                        ..Bar::default()
                    },
                );
            }
            "flow" => {
                if let (Some(b), Some(o)) = (num(f[2]), num(f[3])) {
                    flow.insert((parse_date(f[0])?, f[1].to_string()), (b, o as usize));
                }
            }
            _ => {}
        }
    }
    cal.sort();
    println!("date\tA\tB\tC\tB tickers");
    for i in cal.len().saturating_sub(last)..cal.len() {
        let t = cal[i];
        let inp = Inputs {
            session: Some(t),
            cal: cal[..=i].to_vec(),
            bars: bars.clone(),
            flow: flow
                .iter()
                .filter(|((d, _), _)| *d == t)
                .map(|((_, k), v)| (k.clone(), *v))
                .collect(),
            buyers: BTreeMap::new(),
        };
        let rows = compute_rows(&inp);
        let (a, b, c) = arm_counts(&rows);
        let bt: Vec<&str> = rows.iter().filter(|r| r.arm_b).map(|r| r.ticker.as_str()).collect();
        println!("{}\t{a}\t{b}\t{c}\t{}", fmt(t), bt.join(","));
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.first().map(String::as_str) {
        Some("record") => record(&args[1..]),
        Some("parity") => parity(&args[1..]),
        _ => Err("usage: vg-record record [--date D] [--dry-run] | vg-record parity --tsv FILE|- [--last N]".into()),
    };
    match out {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vg-record: {e}");
            ExitCode::FAILURE
        }
    }
}
