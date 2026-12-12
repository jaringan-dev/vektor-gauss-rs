//! Shadow comparison (stage 6): what `vg-core` computes for a session against what Python STORED for it (`signal_components`, `signal_log`).
//!
//! `compare` is pure (results and stored rows in, counts and difference lines out) so it is tested without a database; `compare_session` loads
//! the session with [`load_session`] and reads the stored rows through the same [`Source`]. Nothing here writes. The tolerance is the one the
//! live parity test used on 16 real sessions (relative 1e-8, absolute 1e-12), and the columns are the same 42 numeric, 5 text and `data_flags`.

use std::collections::{BTreeMap, BTreeSet};

use vg_core::{Components, Date, TickerResult, Trend};

use crate::{load_session, DbError, Rows, Source};

/// Numeric `signal_components` columns, in the order `compare` expects them in the stored rows (after `ticker` and `data_flags`).
pub const NUMERIC: [&str; 42] = [
    "close",
    "atr14",
    "price_chg_5d",
    "nff_d0",
    "nff_w1",
    "nff_w2",
    "nff_w3",
    "nff_w4",
    "foreign_consistency_10d",
    "vol_surge",
    "rs_ihsg_5d",
    "rs_ihsg_10d",
    "rs_ihsg_20d",
    "nonreg_ratio",
    "ksei_foreign_d3m",
    "ksei_inst_d3m",
    "ksei_indiv_d3m",
    "avg_ticket",
    "avg_ticket_z",
    "bid_offer_imb",
    "float_ratio",
    "foreign_float_5d",
    "disclosure_5d",
    "disclosure_20d",
    "bkr_foreign_net_d0",
    "bkr_foreign_net_5d",
    "bkr_cr3",
    "bkr_foreign_inst_net",
    "bkr_dom_retail_net",
    "bkr_cr1",
    "bkr_foreign_net_lo",
    "bkr_foreign_net_hi",
    "bpi3",
    "bpi5",
    "bpi_overlap3",
    "aggr_haka_share",
    "aggr_ratio",
    "aggr_coverage",
    "retail_net_lo",
    "retail_net_hi",
    "finst_net_lo",
    "finst_net_hi",
];
/// Text `signal_components` columns, after the numeric ones.
pub const TEXT: [&str; 5] = [
    "ksei_foreign_trend_3m",
    "ksei_retail_trend_3m",
    "quadrant",
    "bkr_top_buyer",
    "retail_div_state",
];

/// What one night's comparison found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub tickers_rust: usize,
    pub tickers_python: usize,
    /// Cells compared: per stored ticker that Rust also computed, `data_flags` + 42 numeric + 5 text + the tag set.
    pub cells_compared: usize,
    /// Cells that differ, plus one per ticker present on one side only.
    pub cells_different: usize,
    /// Tickers whose tag set differs (also in `differences`).
    pub tag_diffs: usize,
    pub differences: Vec<String>,
}

impl Outcome {
    pub fn is_same(&self) -> bool {
        self.cells_different == 0 && self.tag_diffs == 0
    }
}

fn trend(t: Trend) -> &'static str {
    match t {
        Trend::NoData => "nodata",
        Trend::Up => "up",
        Trend::Down => "down",
        Trend::Flat => "flat",
    }
}

pub fn close_enough(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()) + 1e-12
}

#[allow(clippy::cast_precision_loss)] // small counts, exact in f64
fn numeric(c: &Components, name: &str) -> Option<f64> {
    Some(match name {
        "close" => c.close?,
        "atr14" => c.atr14?,
        "price_chg_5d" => c.price_chg_5d?,
        "nff_d0" => c.nff_d0?,
        "nff_w1" => c.nff_w1?,
        "nff_w2" => c.nff_w2?,
        "nff_w3" => c.nff_w3?,
        "nff_w4" => c.nff_w4?,
        "foreign_consistency_10d" => f64::from(c.foreign_consistency_10d?),
        "vol_surge" => c.vol_surge?,
        "rs_ihsg_5d" => c.rs_ihsg_5d?,
        "rs_ihsg_10d" => c.rs_ihsg_10d?,
        "rs_ihsg_20d" => c.rs_ihsg_20d?,
        "nonreg_ratio" => c.nonreg_ratio?,
        "ksei_foreign_d3m" => c.ksei_foreign_d3m?,
        "ksei_inst_d3m" => c.ksei_inst_d3m?,
        "ksei_indiv_d3m" => c.ksei_indiv_d3m?,
        "avg_ticket" => c.avg_ticket?,
        "avg_ticket_z" => c.avg_ticket_z?,
        "bid_offer_imb" => c.bid_offer_imb?,
        "float_ratio" => c.float_ratio?,
        "foreign_float_5d" => c.foreign_float_5d?,
        "disclosure_5d" => c.disclosure_5d? as f64,
        "disclosure_20d" => c.disclosure_20d? as f64,
        "bkr_foreign_net_d0" => c.bkr_foreign_net_d0?,
        "bkr_foreign_net_5d" => c.bkr_foreign_net_5d?,
        "bkr_cr3" => c.bkr_cr3?,
        "bkr_foreign_inst_net" => c.bkr_foreign_inst_net?,
        "bkr_dom_retail_net" => c.bkr_dom_retail_net?,
        "bkr_cr1" => c.bkr_cr1?,
        "bkr_foreign_net_lo" => c.bkr_foreign_net_lo?,
        "bkr_foreign_net_hi" => c.bkr_foreign_net_hi?,
        "bpi3" => c.bpi3?,
        "bpi5" => c.bpi5?,
        "bpi_overlap3" => c.bpi_overlap3? as f64,
        "aggr_haka_share" => c.aggr_haka_share?,
        "aggr_ratio" => c.aggr_ratio?,
        "aggr_coverage" => c.aggr_coverage?,
        "retail_net_lo" => c.retail_net_lo?,
        "retail_net_hi" => c.retail_net_hi?,
        "finst_net_lo" => c.finst_net_lo?,
        "finst_net_hi" => c.finst_net_hi?,
        other => unreachable!("not a compared column: {other}"),
    })
}

fn text(c: &Components, name: &str) -> Option<String> {
    match name {
        "ksei_foreign_trend_3m" => Some(trend(c.ksei_foreign_trend_3m).into()),
        "ksei_retail_trend_3m" => Some(trend(c.ksei_retail_trend_3m).into()),
        "quadrant" => c.quadrant.map(str::to_string),
        "bkr_top_buyer" => c.bkr_top_buyer.clone(),
        "retail_div_state" => c.retail_div_state.clone(),
        other => unreachable!("not a compared column: {other}"),
    }
}

/// `SELECT` of the stored rows in the order `compare` reads them: ticker, `data_flags::text`, the 42 numeric columns as float8, the 5 text columns.
pub fn stored_sql(session: &str) -> String {
    let numeric = NUMERIC
        .iter()
        .map(|c| format!("{c}::float8"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "SELECT ticker, data_flags::text, {numeric}, {} FROM signal_components WHERE session_date = DATE '{session}'",
        TEXT.join(", ")
    )
}

/// Compares the computed `results` with the stored rows (`stored_sql` order) and tags (`ticker`, `tag` pairs).
pub fn compare(results: &BTreeMap<String, TickerResult>, stored: &Rows, stored_tags: &Rows) -> Outcome {
    let mut want_tags: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in stored_tags {
        if let (Some(t), Some(g)) = (&r[0], &r[1]) {
            want_tags.entry(t.clone()).or_default().insert(g.clone());
        }
    }
    let mut out = Outcome {
        tickers_rust: results.len(),
        tickers_python: stored.len(),
        ..Outcome::default()
    };
    let stored_tickers: BTreeSet<&str> = stored.iter().filter_map(|r| r[0].as_deref()).collect();
    for t in results.keys() {
        if !stored_tickers.contains(t.as_str()) {
            out.cells_different += 1;
            out.differences.push(format!("{t}: computed, not stored"));
        }
    }
    for r in stored {
        let Some(t) = r[0].clone() else { continue };
        let Some(res) = results.get(&t) else {
            out.cells_different += 1;
            out.differences.push(format!("{t}: stored, not computed"));
            continue;
        };
        let c = &res.components;
        let flags: BTreeSet<&str> = c.data_flags.iter().copied().collect();
        let flags = format!("{{{}}}", flags.into_iter().collect::<Vec<_>>().join(","));
        out.cells_compared += 1;
        if r[1].as_deref() != Some(flags.as_str()) {
            out.cells_different += 1;
            out.differences
                .push(format!("{t} data_flags: rust {flags} stored {:?}", r[1]));
        }
        for (i, name) in NUMERIC.iter().enumerate() {
            out.cells_compared += 1;
            let want = r[2 + i].as_deref().and_then(|v| v.parse::<f64>().ok());
            let got = numeric(c, name);
            let ok = match (got, want) {
                (None, None) => true,
                (Some(a), Some(b)) => close_enough(a, b),
                _ => false,
            };
            if !ok {
                out.cells_different += 1;
                out.differences
                    .push(format!("{t} {name}: rust {got:?} stored {want:?}"));
            }
        }
        for (i, name) in TEXT.iter().enumerate() {
            out.cells_compared += 1;
            let want = r[2 + NUMERIC.len() + i].clone();
            let got = text(c, name);
            if got != want {
                out.cells_different += 1;
                out.differences
                    .push(format!("{t} {name}: rust {got:?} stored {want:?}"));
            }
        }
        out.cells_compared += 1;
        let got: BTreeSet<String> = res.tags.iter().map(ToString::to_string).collect();
        let want = want_tags.remove(&t).unwrap_or_default();
        if got != want {
            out.tag_diffs += 1;
            out.differences.push(format!(
                "{t} tags: rust-only {:?} stored-only {:?}",
                got.difference(&want).collect::<Vec<_>>(),
                want.difference(&got).collect::<Vec<_>>()
            ));
        }
    }
    out
}

/// Loads `session`, computes every ticker and compares with the stored rows. Read-only.
pub fn compare_session(src: &mut dyn Source, session: Date) -> Result<Outcome, DbError> {
    let data = load_session(src, session)?;
    let results: BTreeMap<String, TickerResult> = data.evaluate_all().into_iter().collect();
    let day = format!("{:04}-{:02}-{:02}", session.year, session.month, session.day);
    let stored = src.query(&stored_sql(&day))?;
    let tags = src.query(&format!(
        "SELECT ticker, tag FROM signal_log WHERE session_date = DATE '{day}'"
    ))?;
    Ok(compare(&results, &stored, &tags))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(close: f64, tags: &[&'static str]) -> TickerResult {
        TickerResult {
            components: Components {
                ticker: "AAAA".into(),
                close: Some(close),
                ksei_foreign_trend_3m: Trend::Up,
                ksei_retail_trend_3m: Trend::NoData,
                ..Components::default()
            },
            tags: tags.to_vec(),
        }
    }

    /// A stored row that agrees with `result(close, ..)`: every numeric cell NULL except close, text cells as the model gives them.
    fn stored(ticker: &str, close: &str) -> Vec<Option<String>> {
        let mut r = vec![Some(ticker.to_string()), Some("{}".to_string())];
        r.extend((0..NUMERIC.len()).map(|i| if i == 0 { Some(close.to_string()) } else { None }));
        r.extend(["up", "nodata", "", "", ""].iter().enumerate().map(|(i, v)| {
            if i >= 2 {
                None
            } else {
                Some((*v).to_string())
            }
        }));
        r
    }

    fn one(close: f64, tags: &[&'static str]) -> BTreeMap<String, TickerResult> {
        BTreeMap::from([("AAAA".to_string(), result(close, tags))])
    }

    #[test]
    fn identical_is_same_and_counts_every_cell() {
        let o = compare(
            &one(1234.5, &["T1"]),
            &vec![stored("AAAA", "1234.5")],
            &vec![vec![Some("AAAA".into()), Some("T1".into())]],
        );
        assert!(o.is_same(), "{:?}", o.differences);
        assert_eq!((o.tickers_rust, o.tickers_python), (1, 1));
        assert_eq!(
            o.cells_compared,
            1 + NUMERIC.len() + TEXT.len() + 1,
            "flags + numeric + text + tag set"
        );
    }

    #[test]
    fn tolerance_is_relative_so_rounding_noise_passes_and_real_change_does_not() {
        assert!(close_enough(1e9, 1e9 + 5.0), "5 in 1e9 is 5e-9, inside 1e-8");
        assert!(!close_enough(1e9, 1e9 + 50.0));
        assert!(close_enough(0.0, 1e-13), "near zero the absolute floor applies");
        assert!(!close_enough(0.0, 1e-6));
        let o = compare(&one(100.0, &[]), &vec![stored("AAAA", "100.0000001")], &vec![]);
        assert!(o.is_same(), "1e-7 on 100 is 1e-9 relative: inside the tolerance");
        let o = compare(&one(100.0, &[]), &vec![stored("AAAA", "100.00001")], &vec![]);
        assert!(!o.is_same(), "1e-5 on 100 is 1e-7 relative: a real difference");
        let o = compare(&one(100.0, &[]), &vec![stored("AAAA", "100.0000000000001")], &vec![]);
        assert!(o.is_same());
    }

    #[test]
    fn a_missing_value_on_one_side_is_a_difference() {
        let mut row = stored("AAAA", "100");
        row[2] = None;
        let o = compare(&one(100.0, &[]), &vec![row], &vec![]);
        assert_eq!(o.cells_different, 1);
        assert!(
            o.differences[0].contains("close: rust Some(100.0) stored None"),
            "{:?}",
            o.differences
        );
    }

    #[test]
    fn tickers_on_one_side_only_and_tag_differences_are_reported() {
        let rust = BTreeMap::from([
            ("AAAA".to_string(), result(1.0, &["T1", "T2"])),
            ("BBBB".to_string(), result(2.0, &[])),
        ]);
        let o = compare(
            &rust,
            &vec![stored("AAAA", "1"), stored("CCCC", "3")],
            &vec![
                vec![Some("AAAA".into()), Some("T1".into())],
                vec![Some("AAAA".into()), Some("T9".into())],
            ],
        );
        assert_eq!((o.tickers_rust, o.tickers_python), (2, 2));
        assert_eq!(o.tag_diffs, 1);
        assert!(o.differences.iter().any(|d| d == "BBBB: computed, not stored"));
        assert!(o.differences.iter().any(|d| d == "CCCC: stored, not computed"));
        assert!(
            o.differences
                .iter()
                .any(|d| d.contains("rust-only [\"T2\"] stored-only [\"T9\"]")),
            "{:?}",
            o.differences
        );
        assert_eq!(
            o.cells_different, 2,
            "the two one-sided tickers; the tag difference is counted in tag_diffs"
        );
        assert!(!o.is_same());
    }

    #[test]
    fn stored_sql_has_the_columns_in_compare_order() {
        let sql = stored_sql("2026-12-11");
        assert!(sql.starts_with("SELECT ticker, data_flags::text, close::float8, atr14::float8"));
        assert!(sql.contains("finst_net_hi::float8, ksei_foreign_trend_3m, ksei_retail_trend_3m, quadrant, bkr_top_buyer, retail_div_state FROM signal_components"));
        assert!(sql.ends_with("WHERE session_date = DATE '2026-12-11'"));
        assert!(!sql.contains(';'));
    }
}
