//! SQL text for the two writes. Only validated tickers, finite numbers, booleans and fixed labels are interpolated, so nothing from the
//! database or the network can inject SQL; the rows go in one transaction with `ON CONFLICT DO NOTHING` (running twice changes nothing).

use vg_core::Date;

use crate::compute::Row;
use crate::{BINARY_VERSION, FREEZE_FINGERPRINT, PARAMS_VERSION};

#[derive(Debug, PartialEq, Eq)]
pub struct BadTicker(pub String);

fn lit(d: Date) -> String {
    format!("DATE '{:04}-{:02}-{:02}'", d.year, d.month, d.day)
}

fn valid_ticker(t: &str) -> bool {
    let b = t.as_bytes();
    (1..=12).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'.' || *c == b'-')
}

fn num(x: Option<f64>) -> String {
    x.filter(|v| v.is_finite()).map_or("NULL".into(), |v| format!("{v}"))
}

fn flag(x: Option<bool>) -> &'static str {
    match x {
        Some(true) => "true",
        Some(false) => "false",
        None => "NULL",
    }
}

fn text(x: Option<&str>) -> String {
    // labels come from fixed `&'static str` tables in compute.rs; still refuse anything that is not plain upper-case.
    match x {
        Some(s) if s.bytes().all(|c| c.is_ascii_uppercase() || c == b'_') => format!("'{s}'"),
        Some(_) => "NULL".into(),
        None => "NULL".into(),
    }
}

/// `BEGIN; INSERT INTO v2.setup_snapshot ...; INSERT INTO v2.recorder_runs ...; COMMIT;`
pub fn record_sql(rows: &[Row], started_at_rfc: &str) -> Result<String, BadTicker> {
    let mut s = String::from("BEGIN;\n");
    if let Some(first) = rows.first() {
        s.push_str(
            "INSERT INTO v2.setup_snapshot (session_date, ticker, liquid, flow_state, bpi3, overlap3, trend, squeeze_recent, breakout, status, \
             arm_a, arm_b, arm_c, close, day_value, zone_lower, zone_upper, zone_mid, stop, params_version, freeze_fingerprint, binary_version, \
             computed_at, evidence) VALUES\n",
        );
        let mut parts = Vec::with_capacity(rows.len());
        for r in rows {
            if !valid_ticker(&r.ticker) {
                return Err(BadTicker(r.ticker.clone()));
            }
            let z = r.zone;
            parts.push(format!(
                "({}, '{}', {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, '{PARAMS_VERSION}', '{FREEZE_FINGERPRINT}', '{BINARY_VERSION}', now(), 'late')",
                lit(r.session),
                r.ticker,
                r.liquid,
                text(Some(r.flow_state)),
                num(r.bpi3),
                r.overlap3.map_or("NULL".into(), |v| v.to_string()),
                text(r.trend),
                flag(r.squeeze_recent),
                flag(r.breakout),
                text(Some(r.status)),
                r.arm_a,
                r.arm_b,
                r.arm_c,
                num(r.close),
                num(r.day_value),
                num(z.map(|x| x.0)),
                num(z.map(|x| x.1)),
                num(z.map(|x| x.2)),
                num(z.map(|x| x.3)),
            ));
        }
        s.push_str(&parts.join(",\n"));
        s.push_str("\nON CONFLICT (session_date, ticker) DO NOTHING;\n");
        s.push_str(&run_sql(first.session, started_at_rfc, "ok", None, rows.len()));
    }
    s.push_str("COMMIT;\n");
    Ok(s)
}

/// One row in `v2.recorder_runs`. `reason` is cut to 200 characters and quote-escaped.
pub fn run_sql(session: Date, started_at_rfc: &str, status: &str, reason: Option<&str>, rows: usize) -> String {
    let reason = reason.map_or("NULL".into(), |r| {
        format!("'{}'", r.chars().take(200).collect::<String>().replace('\'', "''"))
    });
    let started: String = started_at_rfc
        .chars()
        .filter(|c| c.is_ascii_digit() || "-:. +TZ".contains(*c))
        .collect();
    format!(
        "INSERT INTO v2.recorder_runs (session_date, started_at, status, reason, rows_written, binary_version) VALUES ({}, '{started}', '{status}', {reason}, {rows}, '{BINARY_VERSION}');\n",
        lit(session)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(ticker: &str) -> Row {
        Row {
            session: Date::new(2026, 12, 9),
            ticker: ticker.into(),
            liquid: true,
            flow_state: "ACCUMULATING",
            bpi3: Some(0.12),
            overlap3: Some(1),
            trend: Some("UP"),
            squeeze_recent: Some(true),
            breakout: Some(false),
            status: "WATCH",
            arm_a: true,
            arm_b: false,
            arm_c: false,
            close: Some(5925.0),
            day_value: Some(1.0e10),
            zone: None,
        }
    }

    #[test]
    fn insert_is_idempotent_and_one_transaction() {
        let s = record_sql(&[row("BBCA"), row("BBRI")], "2026-12-09 19:50:00+07").unwrap();
        assert!(s.starts_with("BEGIN;") && s.trim_end().ends_with("COMMIT;"));
        assert!(s.contains("ON CONFLICT (session_date, ticker) DO NOTHING"));
        assert!(s.contains("INSERT INTO v2.recorder_runs"));
        assert_eq!(s.matches("'ACCUMULATING'").count(), 2);
    }

    #[test]
    fn refuses_a_ticker_that_could_carry_sql() {
        for bad in ["BBCA'); DROP TABLE x;--", "bbca", "", "TOOLONGTICKER1", "-X"] {
            assert_eq!(
                record_sql(&[row(bad)], "2026-12-09 19:50:00+07"),
                Err(BadTicker(bad.into()))
            );
        }
        assert!(record_sql(&[row("BRK-B"), row("ABC.D"), row("ZINC")], "2026-12-09 19:50:00+07").is_ok());
    }

    #[test]
    fn non_finite_numbers_become_null() {
        let mut r = row("BBCA");
        r.bpi3 = Some(f64::NAN);
        r.close = Some(f64::INFINITY);
        let s = record_sql(&[r], "2026-12-09 19:50:00+07").unwrap();
        assert!(!s.contains("NaN") && !s.contains("inf"));
    }

    #[test]
    fn reason_is_escaped() {
        let s = run_sql(
            Date::new(2026, 12, 9),
            "2026-12-09 19:50:00+07",
            "waiting",
            Some("it's 'quoted'"),
            0,
        );
        assert!(s.contains("'it''s ''quoted'''"));
    }

    #[test]
    fn the_fingerprint_is_the_freeze_manifest() {
        let out = std::process::Command::new("sha256sum")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../freeze/v2.0.0.sha256"))
            .output()
            .expect("sha256sum");
        let got = String::from_utf8_lossy(&out.stdout);
        assert!(got.starts_with(FREEZE_FINGERPRINT), "manifest changed: {got}");
    }
}
