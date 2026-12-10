//! System tab "Coverage": rows per trading day and source, judged against what is normal for that source (production `web/coverage.py`).
//! A day with 5 price rows reads "gap" although some data exists.

use std::collections::{BTreeMap, BTreeSet};

pub const SOURCES: [(&str, &str); 4] = [
    ("price", "Prices"),
    ("index", "Indices"),
    ("broker", "Broker ladder"),
    ("signal", "Signals"),
];
pub const WINDOWS: [usize; 4] = [30, 60, 120, 250];
const PARTIAL_RATIO: f64 = 0.9;
const GAP_RATIO: f64 = 0.5;
/// A day above 1.5 times the normal count is a one-off, not a reference for what is missing.
const REFERENCE_MAX_RATIO: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Ok,
    Partial,
    Gap,
    /// Before the source's first day.
    None,
}

pub type Counts = BTreeMap<String, usize>;

pub fn window(raw: Option<&str>) -> usize {
    raw.and_then(|v| v.parse().ok())
        .filter(|n| WINDOWS.contains(n))
        .unwrap_or(60)
}

pub fn classify(count: usize, baseline: Option<f64>) -> Level {
    match baseline.filter(|b| *b > 0.0) {
        None if count > 0 => Level::Ok,
        None => Level::Gap,
        Some(b) => {
            let ratio = count as f64 / b;
            if ratio < GAP_RATIO {
                Level::Gap
            } else if ratio < PARTIAL_RATIO {
                Level::Partial
            } else {
                Level::Ok
            }
        }
    }
}

pub struct Source {
    pub start: Option<String>,
    /// Median count from the first day with data on.
    pub baseline: Option<f64>,
    pub partial: usize,
    pub gap: usize,
    /// (level, rows) per day, in the order of `days`.
    pub cells: Vec<(Level, usize)>,
}

/// `days` oldest first. `expected` overrides the normal count for a day (the broker ladder: the stocks that traded above the liquidity line).
pub fn grid(days: &[String], counts: &Counts, expected: &Counts) -> Source {
    let at = |d: &String| counts.get(d).copied().unwrap_or(0);
    let start = days.iter().find(|d| at(d) > 0).cloned();
    let mut series: Vec<usize> = match &start {
        Some(s) => days.iter().filter(|d| *d >= s).map(at).collect(),
        None => Vec::new(),
    };
    series.sort_unstable();
    let baseline = (!series.is_empty()).then(|| {
        let n = series.len();
        (series[(n - 1) / 2] + series[n / 2]) as f64 / 2.0
    });
    let mut out = Source {
        start,
        baseline,
        partial: 0,
        gap: 0,
        cells: Vec::new(),
    };
    for d in days {
        let n = at(d);
        if out.start.as_ref().is_none_or(|s| d < s) {
            out.cells.push((Level::None, 0));
            continue;
        }
        let reference = expected.get(d).filter(|v| **v > 0).map(|v| *v as f64).or(out.baseline);
        let level = classify(n, reference);
        out.partial += usize::from(level == Level::Partial);
        out.gap += usize::from(level == Level::Gap);
        out.cells.push((level, n));
    }
    out
}

/// The closest day (the earlier one wins a tie) on which the source was normal: what "should" be there on `target`.
/// `days` oldest first, `target` an index into it.
pub fn nearest_healthy<'a>(
    target: usize,
    days: &'a [String],
    counts: &Counts,
    baseline: Option<f64>,
) -> Option<&'a String> {
    (0..days.len())
        .filter(|i| *i != target)
        .filter(|i| {
            let n = counts.get(&days[*i]).copied().unwrap_or(0);
            n > 0 && classify(n, baseline) == Level::Ok && baseline.is_none_or(|b| n as f64 <= b * REFERENCE_MAX_RATIO)
        })
        .min_by_key(|i| {
            (
                day_number(&days[*i]).abs_diff(day_number(&days[target])),
                usize::from(*i > target),
            )
        })
        .map(|i| &days[i])
}

/// Calendar days since 1970-01-01 of `YYYY-MM-DD`: the distance is in calendar days, not trading days.
fn day_number(date: &str) -> i64 {
    let part = |r: std::ops::Range<usize>| date.get(r).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let (y, m, d) = (part(0..4), part(5..7), part(8..10));
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn missing(expected: &BTreeSet<String>, present: &BTreeSet<String>) -> Vec<String> {
    expected.difference(present).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days() -> Vec<String> {
        (1..=5).map(|d| format!("2026-09-{d:02}")).collect()
    }

    fn counts(v: [usize; 5]) -> Counts {
        days().into_iter().zip(v).filter(|x| x.1 > 0).collect()
    }

    #[test]
    fn a_few_rows_on_a_full_day_is_a_gap_and_early_days_are_not() {
        let g = grid(&days(), &counts([0, 900, 5, 700, 900]), &Counts::new());
        assert_eq!(g.baseline, Some(800.0));
        assert_eq!(
            g.cells.iter().map(|c| c.0).collect::<Vec<_>>(),
            [Level::None, Level::Ok, Level::Gap, Level::Partial, Level::Ok]
        );
        assert_eq!((g.partial, g.gap), (1, 1));
    }

    #[test]
    fn a_quiet_day_is_judged_by_that_days_expected_count() {
        let expected = counts([200, 200, 150, 200, 200]);
        let g = grid(&days(), &counts([200, 200, 150, 200, 200]), &expected);
        assert!(g.cells.iter().all(|c| c.0 == Level::Ok));
    }

    #[test]
    fn the_reference_day_is_near_and_normal() {
        let c = counts([100, 2000, 5, 100, 100]);
        assert_eq!(
            nearest_healthy(2, &days(), &c, Some(100.0)).map(String::as_str),
            Some("2026-09-04")
        );
        assert_eq!(window(Some("61")), 60);
        assert_eq!(day_number("1970-01-01"), 0);
        assert_eq!(day_number("2026-03-01") - day_number("2026-02-27"), 2);
        // 11-25 is two calendar days back, 11-30 three ahead, although both are one trading day away in this list
        let d: Vec<String> = ["2026-11-25", "2026-11-27", "2026-11-30"].map(String::from).to_vec();
        let c: Counts = [(d[0].clone(), 100), (d[1].clone(), 5), (d[2].clone(), 100)].into();
        assert_eq!(nearest_healthy(1, &d, &c, Some(100.0)), Some(&d[0]));
    }
}
