//! Broker inventory: for one stock, the running net position of the five biggest net-buying and five biggest net-selling brokers over a period,
//! counted from zero on the first day. Same rules as production `inventory.py`: complete days only (bought and sold within 1%), nothing shown
//! unless at least 80% of the days that have broker rows are complete, foreign = the shared `FOREIGN_BROKERS` list. Pure functions.
//! It is what each house added or gave up while we watched, not its holding. Descriptive only: Not tested as a signal.

use std::collections::{BTreeMap, BTreeSet};

pub const COVERAGE_MIN: f64 = 0.8;
pub const TOP: usize = 5;
pub const STEADY_SIDE: f64 = 0.7;
pub const STEADY_PRESENCE: f64 = 0.6;
pub const SHARES_PER_LOT: f64 = 100.0;
pub const DEFAULT_TICKER: &str = "BBCA";
/// (key, sessions; None = year to date)
pub const RANGES: [(&str, Option<usize>); 6] = [
    ("2W", Some(10)),
    ("1M", Some(21)),
    ("3M", Some(63)),
    ("6M", Some(126)),
    ("YTD", None),
    ("1Y", Some(250)),
];
pub const DEFAULT_RANGE: &str = "3M";

/// One broker row of one day: (day index, broker code, bought value, sold value, bought shares, sold shares).
pub type DayRow = (usize, String, f64, f64, f64, f64);

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub foreign: bool,
    /// Running net per day.
    pub vals: Vec<f64>,
    pub days: usize,
    pub days_up: usize,
    pub days_down: usize,
    pub peak: f64,
    pub trough: f64,
}

pub fn is_foreign(code: &str) -> bool {
    vg_core::cohort::brokers::FOREIGN_BROKERS.contains(&code)
}

/// Four letters or digits.
pub fn valid_stock(raw: &str) -> bool {
    raw.len() == 4 && raw.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

pub fn valid_range(raw: Option<&str>) -> &'static str {
    let r = raw.unwrap_or("").to_ascii_uppercase();
    RANGES.iter().map(|x| x.0).find(|k| *k == r).unwrap_or(DEFAULT_RANGE)
}

/// `investor`: "all", "domestic" or "foreign"; `lots` switches from value to lots.
pub fn running(n_days: usize, rows: &[DayRow], lots: bool, investor: &str) -> BTreeMap<String, Series> {
    let want = match investor {
        "foreign" => Some(true),
        "domestic" => Some(false),
        _ => None,
    };
    let mut daily: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut traded: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (i, code, bv, sv, bvol, svol) in rows {
        let f = is_foreign(code);
        if *i >= n_days || want.is_some_and(|w| w != f) {
            continue;
        }
        let net = if lots { (bvol - svol) / SHARES_PER_LOT } else { bv - sv };
        daily.entry(code.clone()).or_insert_with(|| vec![0.0; n_days])[*i] += net;
        traded.entry(code.clone()).or_default().insert(*i);
    }
    daily
        .into_iter()
        .map(|(code, nets)| {
            let mut run = 0.0;
            let vals: Vec<f64> = nets
                .iter()
                .map(|v| {
                    run += v;
                    run
                })
                .collect();
            let days = &traded[&code];
            let s = Series {
                foreign: is_foreign(&code),
                days: days.len(),
                days_up: days.iter().filter(|i| nets[**i] > 0.0).count(),
                days_down: days.iter().filter(|i| nets[**i] < 0.0).count(),
                peak: vals.iter().copied().fold(f64::MIN, f64::max),
                trough: vals.iter().copied().fold(f64::MAX, f64::min),
                vals,
            };
            (code, s)
        })
        .collect()
}

/// The `TOP` biggest net buyers (final position above zero, largest first) and net sellers (below zero, most negative first); ties by code.
pub fn pick(series: &BTreeMap<String, Series>) -> (Vec<String>, Vec<String>) {
    let fin: Vec<(&String, f64)> = series
        .iter()
        .filter_map(|(c, s)| s.vals.last().map(|v| (c, *v)))
        .collect();
    let mut b: Vec<_> = fin.iter().filter(|x| x.1 > 0.0).collect();
    b.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(y.0)));
    let mut s: Vec<_> = fin.iter().filter(|x| x.1 < 0.0).collect();
    s.sort_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(y.0)));
    (
        b.iter().take(TOP).map(|x| x.0.clone()).collect(),
        s.iter().take(TOP).map(|x| x.0.clone()).collect(),
    )
}

/// On its period side on at least `STEADY_SIDE` of the sessions it traded, and present on at least `STEADY_PRESENCE` of the chart's sessions.
pub fn steady(on_side: usize, traded: usize, n_days: usize) -> bool {
    n_days > 0 && traded as f64 >= STEADY_PRESENCE * n_days as f64 && on_side as f64 >= STEADY_SIDE * traded as f64
}

/// Days to keep: the complete ones, or none when fewer than `COVERAGE_MIN` of the stored days are complete.
pub fn keep_days(complete: usize, stored: usize) -> bool {
    complete > 0 && complete as f64 >= COVERAGE_MIN * stored as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(i: usize, c: &str, b: f64, s: f64) -> DayRow {
        (i, c.into(), b, s, b / 10.0, s / 10.0)
    }

    #[test]
    fn running_net_accumulates_and_ignores_days_not_traded() {
        let rows = vec![row(0, "XX", 10.0, 0.0), row(2, "XX", 0.0, 4.0), row(1, "YY", 3.0, 1.0)];
        let s = running(3, &rows, false, "all");
        assert_eq!(s["XX"].vals, [10.0, 10.0, 6.0]);
        assert_eq!((s["XX"].days, s["XX"].days_up, s["XX"].days_down), (2, 1, 1));
        assert_eq!((s["XX"].peak, s["XX"].trough), (10.0, 6.0));
        assert_eq!(s["YY"].vals, [0.0, 2.0, 2.0]);
    }

    #[test]
    fn investor_filter_uses_the_shared_foreign_list() {
        let rows = vec![row(0, "AK", 5.0, 0.0), row(0, "XX", 7.0, 0.0)];
        assert!(
            running(1, &rows, false, "foreign").contains_key("AK")
                && !running(1, &rows, false, "foreign").contains_key("XX")
        );
        assert!(
            running(1, &rows, false, "domestic").contains_key("XX")
                && !running(1, &rows, false, "domestic").contains_key("AK")
        );
        assert_eq!(running(1, &rows, false, "all").len(), 2);
    }

    #[test]
    fn lots_use_shares_over_one_hundred() {
        let rows = vec![(0, "XX".to_string(), 0.0, 0.0, 1000.0, 200.0)];
        assert_eq!(running(1, &rows, true, "all")["XX"].vals, [8.0]);
    }

    #[test]
    fn pick_takes_five_each_side() {
        let mut rows = Vec::new();
        for (k, c) in ["A1", "A2", "A3", "A4", "A5", "A6", "B1", "B2"].iter().enumerate() {
            rows.push(row(
                0,
                c,
                if k < 6 { 10.0 + k as f64 } else { 0.0 },
                if k < 6 { 0.0 } else { 10.0 + k as f64 },
            ));
        }
        let (b, s) = pick(&running(1, &rows, false, "all"));
        assert_eq!(b, ["A6", "A5", "A4", "A3", "A2"]);
        assert_eq!(s, ["B2", "B1"]);
    }

    #[test]
    fn steady_needs_presence_and_side() {
        assert!(steady(7, 10, 10) && steady(5, 6, 10));
        assert!(!steady(6, 10, 10)); // 60% on side
        assert!(!steady(3, 3, 10)); // present on 30% of the days
        assert!(!steady(1, 1, 0));
    }

    #[test]
    fn coverage_and_inputs() {
        assert!(keep_days(8, 10) && !keep_days(7, 10) && !keep_days(0, 0));
        assert_eq!(valid_range(Some("1y")), "1Y");
        assert_eq!(valid_range(Some("zz")), "3M");
        assert!(
            valid_stock("BBCA")
                && valid_stock("A2B3")
                && !valid_stock("bbca")
                && !valid_stock("BBC")
                && !valid_stock("BBCAA")
                && !valid_stock("BB;A")
        );
    }
}
