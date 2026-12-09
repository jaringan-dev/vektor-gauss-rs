//! Forward evaluation (F.1, F.2): the same measurement as the frozen `examples/final_test.rs`, on arms recorded in `v2.setup_snapshot`.
//! Entry at the VWAP of t+1, exit at the close of t+5, reference-price resets adjusted, dividends not adjusted, cost scenario B (0.4% + 1 tick),
//! paired by day (weighted by the number of B signals), circular block bootstrap over days, Holm over the two primary questions.
//! A test compares the constants below with the ones in `final_test.rs`, so the two cannot drift apart.

use std::collections::BTreeMap;

use vg_core::setup::tick_size;
use vg_core::technical::adjusted_series;
use vg_core::{Bar, Date};

pub const HORIZON: usize = 5;
pub const COST: f64 = 0.004;
pub const BLOCK: usize = 10;
pub const RESAMPLES: usize = 2000;
pub const SEED: u64 = 20_261_210;
/// F.2 minimum sample for the primary questions.
pub const MIN_SIGNALS: usize = 300;
pub const MIN_DAYS: usize = 60;

/// One liquid ticker-day with its outcome and the arms it belonged to.
#[derive(Clone, Copy, Debug)]
pub struct Obs {
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub gross: f64,
    pub net: f64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Dropped {
    /// No trade on t+1 or no price on t+5.
    NoExit,
    /// VWAP of t+1 outside the day's range (a data fault).
    BadVwap,
}

/// Prices adjusted for reference-price resets, over the sessions of `cal`.
pub struct Market<'a> {
    cal: &'a [Date],
    bars: &'a BTreeMap<String, BTreeMap<Date, Bar>>,
    /// ticker -> date -> (adjusted close, adjustment factor)
    adj: BTreeMap<&'a str, BTreeMap<Date, (f64, f64)>>,
}

impl<'a> Market<'a> {
    pub fn new(cal: &'a [Date], bars: &'a BTreeMap<String, BTreeMap<Date, Bar>>) -> Self {
        let mut adj = BTreeMap::new();
        for (t, tb) in bars {
            let s = adjusted_series(cal, tb);
            adj.insert(
                t.as_str(),
                s.iter()
                    .filter_map(|a| {
                        tb.get(&a.date)
                            .and_then(|b| b.close)
                            .filter(|c| *c > 0.0)
                            .map(|c| (a.date, (a.close, a.close / c)))
                    })
                    .collect(),
            );
        }
        Self { cal, bars, adj }
    }

    /// Gross and net r5 of a signal on `cal[i]` (needs `cal[i + HORIZON]`).
    pub fn outcome(&self, ticker: &str, i: usize) -> Result<(f64, f64), Dropped> {
        let tb = self.bars.get(ticker).ok_or(Dropped::NoExit)?;
        let b1 = tb
            .get(self.cal.get(i + 1).ok_or(Dropped::NoExit)?)
            .ok_or(Dropped::NoExit)?;
        let (Some(v1), Some(val1)) = (b1.volume.filter(|v| *v > 0.0), b1.value.filter(|v| *v > 0.0)) else {
            return Err(Dropped::NoExit);
        };
        let a = self.adj.get(ticker).ok_or(Dropped::NoExit)?;
        let (Some(&(c5, _)), Some(&(_, f1))) = (
            a.get(self.cal.get(i + HORIZON).ok_or(Dropped::NoExit)?),
            a.get(&self.cal[i + 1]),
        ) else {
            return Err(Dropped::NoExit);
        };
        let vwap = val1 / v1;
        if let (Some(hi), Some(lo)) = (b1.high, b1.low) {
            if vwap > hi * 1.01 || vwap < lo * 0.99 {
                return Err(Dropped::BadVwap);
            }
        }
        let gross = c5 / (vwap * f1) - 1.0;
        Ok((gross, gross - COST - tick_size(vwap) / vwap))
    }
}

/// Observations of signal day `cal[i]` for liquid tickers given as `(ticker, a, b, c)`; also how many were dropped (no exit, bad VWAP).
pub fn observe<'a>(
    m: &Market,
    i: usize,
    flags: impl Iterator<Item = (&'a str, bool, bool, bool)>,
) -> (Vec<Obs>, usize, usize) {
    let (mut out, mut no_exit, mut bad) = (Vec::new(), 0, 0);
    for (ticker, a, b, c) in flags {
        match m.outcome(ticker, i) {
            Ok((gross, net)) => out.push(Obs { a, b, c, gross, net }),
            Err(Dropped::NoExit) => no_exit += 1,
            Err(Dropped::BadVwap) => bad += 1,
        }
    }
    (out, no_exit, bad)
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn pct(x: f64) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{:+.2}%", x * 100.0)
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Paired difference over days: `days` = (sum of the arm minus n_arm * mean of the comparison, n_arm) per day. (estimate, lo, hi, p).
fn paired(days: &[(f64, f64)], rng: &mut Rng) -> Option<(f64, f64, f64, f64)> {
    let w: f64 = days.iter().map(|d| d.1).sum();
    if w == 0.0 {
        return None;
    }
    let est = days.iter().map(|d| d.0).sum::<f64>() / w;
    let n = days.len();
    let mut stats = Vec::with_capacity(RESAMPLES);
    while stats.len() < RESAMPLES {
        let (mut sa, mut sw, mut taken) = (0.0, 0.0, 0);
        while taken < n {
            let start = (rng.next() % n as u64) as usize;
            for k in 0..BLOCK.min(n - taken) {
                let d = days[(start + k) % n];
                sa += d.0;
                sw += d.1;
            }
            taken += BLOCK;
        }
        if sw > 0.0 {
            stats.push(sa / sw);
        }
    }
    stats.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| stats[((p * (RESAMPLES - 1) as f64).round() as usize).min(RESAMPLES - 1)];
    let le = stats.iter().filter(|s| **s <= 0.0).count() as f64;
    let ge = stats.iter().filter(|s| **s >= 0.0).count() as f64;
    Some((
        est,
        q(0.025),
        q(0.975),
        ((2.0 * le.min(ge) + 1.0) / (RESAMPLES as f64 + 1.0)).min(1.0),
    ))
}

/// Result of one comparison: (estimate, lo, hi, p).
pub type Test = Option<(f64, f64, f64, f64)>;

pub struct Report {
    pub days: usize,
    pub signals: [usize; 4],
    pub signal_days: [usize; 4],
    pub mean_gross: [f64; 4],
    pub mean_net: [f64; 4],
    pub b_c: Test,
    pub b_a: Test,
    /// Secondary question, registered separately: arm A against the liquid universe.
    pub a_u: Test,
    pub holm_b_c: f64,
    pub holm_b_a: f64,
    pub minimum_met: bool,
}

fn holm(ps: &[f64], p: f64) -> f64 {
    if ps.len() == 2 {
        if p <= ps[0] {
            (2.0 * p).min(1.0)
        } else {
            (2.0 * ps[0]).min(1.0).max(p)
        }
    } else {
        p
    }
}

/// `days`: observations per signal day (liquid ticker-days with a measurable outcome). Order of the groups: universe, A, B, C.
pub fn evaluate(days: &[Vec<Obs>]) -> Report {
    let pick = |g: usize| -> fn(&Obs) -> bool { [|_: &Obs| true, |o: &Obs| o.a, |o: &Obs| o.b, |o: &Obs| o.c][g] };
    let (mut signals, mut signal_days, mut mg, mut mn) = ([0; 4], [0; 4], [f64::NAN; 4], [f64::NAN; 4]);
    for g in 0..4 {
        let f = pick(g);
        let (gv, nv): (Vec<f64>, Vec<f64>) = days.iter().flatten().filter(|o| f(o)).map(|o| (o.gross, o.net)).unzip();
        signals[g] = gv.len();
        signal_days[g] = days.iter().filter(|d| d.iter().any(&f)).count();
        mg[g] = mean(&gv);
        mn[g] = mean(&nv);
    }
    let gross = |d: &[Obs], f: fn(&Obs) -> bool| -> Vec<f64> { d.iter().filter(|o| f(o)).map(|o| o.gross).collect() };
    let diff = |arm: usize, other: usize| -> Vec<(f64, f64)> {
        days.iter()
            .map(|d| {
                let g = gross(d, pick(arm));
                if g.is_empty() {
                    return (0.0, 0.0);
                }
                (
                    g.iter().sum::<f64>() - g.len() as f64 * mean(&gross(d, pick(other))),
                    g.len() as f64,
                )
            })
            .collect()
    };
    let mut rng = Rng(SEED);
    let b_c = paired(&diff(2, 3), &mut rng);
    let b_a = paired(&diff(2, 1), &mut rng);
    let a_u = paired(&diff(1, 0), &mut rng);
    let mut ps: Vec<f64> = [b_c, b_a].iter().filter_map(|r| r.map(|x| x.3)).collect();
    ps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Report {
        days: days.len(),
        signals,
        signal_days,
        mean_gross: mg,
        mean_net: mn,
        b_c,
        b_a,
        a_u,
        holm_b_c: b_c.map_or(f64::NAN, |x| holm(&ps, x.3)),
        holm_b_a: b_a.map_or(f64::NAN, |x| holm(&ps, x.3)),
        minimum_met: signals[2] >= MIN_SIGNALS && signal_days[2] >= MIN_DAYS,
    }
}

const NAMES: [&str; 4] = ["Liquid universe", "A flow only", "B PRIME", "C technical only"];

/// Counts only: what may be shown before the F.2 minimum is met (no returns, nothing to peek at).
pub fn counts_table(r: &Report) -> String {
    let mut s = String::from("| Group | Signals | Days |\n|---|---|---|\n");
    for g in 0..4 {
        s.push_str(&format!("| {} | {} | {} |\n", NAMES[g], r.signals[g], r.signal_days[g]));
    }
    s
}

pub fn full_table(r: &Report) -> String {
    let mut s = String::from("| Group | Signals | Days | Mean r5 gross | Mean r5 net |\n|---|---|---|---|---|\n");
    for g in 0..4 {
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            NAMES[g],
            r.signals[g],
            r.signal_days[g],
            pct(r.mean_gross[g]),
            pct(r.mean_net[g])
        ));
    }
    s.push_str("\n| Question | Difference (gross r5) | 95% interval | p | p Holm (2) |\n|---|---|---|---|---|\n");
    for (q, t, h) in [("B - C", r.b_c, r.holm_b_c), ("B - A", r.b_a, r.holm_b_a)] {
        match t {
            Some((e, lo, hi, p)) => s.push_str(&format!(
                "| {q} | {} | {} .. {} | {p:.3} | {h:.3} |\n",
                pct(e),
                pct(lo),
                pct(hi)
            )),
            None => s.push_str(&format!("| {q} | no B signals | | | |\n")),
        }
    }
    if let Some((e, lo, hi, p)) = r.a_u {
        s.push_str(&format!("\nSecondary (registered separately, not in the Holm family): A - liquid universe: {} ({} .. {}), p {p:.3}\n", pct(e), pct(lo), pct(hi)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_frozen_final_test() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../vg-core/examples/final_test.rs"
        ))
        .unwrap();
        for (name, val) in [
            ("HORIZON: usize", HORIZON.to_string()),
            ("COST: f64", format!("{COST}")),
            ("BLOCK: usize", BLOCK.to_string()),
            ("RESAMPLES: usize", RESAMPLES.to_string()),
        ] {
            let line = src
                .lines()
                .find(|l| l.starts_with(&format!("const {name}")))
                .unwrap_or_else(|| panic!("{name} missing"));
            assert!(line.contains(&format!("= {val};")), "{name}: {line}");
        }
        assert!(src.contains("const SEED: u64 = 20_261_210;"));
    }

    fn bar(close: f64, prev: f64, volume: f64, value: f64) -> Bar {
        Bar {
            close: Some(close),
            prev: Some(prev),
            high: Some(close * 1.02),
            low: Some(close * 0.98),
            volume: Some(volume),
            value: Some(value),
            ..Bar::default()
        }
    }

    #[test]
    fn outcome_uses_vwap_of_next_day_and_close_five_days_later() {
        let cal: Vec<Date> = (1..=8).map(|d| Date::new(2026, 12, d)).collect();
        let (mut tb, mut prev) = (BTreeMap::new(), 1000.0);
        for (i, d) in cal.iter().enumerate() {
            // t+1 (index 1): VWAP 1000; t+5 (index 5): close 1100
            let (c, v, val) = if i == 5 {
                (1100.0, 1000.0, 1.1e6)
            } else {
                (1000.0, 1000.0, 1.0e6)
            };
            tb.insert(*d, bar(c, prev, v, val));
            prev = c;
        }
        let bars = BTreeMap::from([("ABCD".to_string(), tb)]);
        let m = Market::new(&cal, &bars);
        let (g, n) = m.outcome("ABCD", 0).unwrap();
        assert!((g - 0.1).abs() < 1e-12);
        assert!((n - (0.1 - COST - tick_size(1000.0) / 1000.0)).abs() < 1e-12);
        assert_eq!(m.outcome("ABCD", 4), Err(Dropped::NoExit)); // t+5 is past the data
        assert_eq!(m.outcome("NOPE", 0), Err(Dropped::NoExit));
    }

    #[test]
    fn minimum_sample_gate() {
        let day = vec![Obs {
            a: true,
            b: true,
            c: true,
            gross: 0.01,
            net: 0.0,
        }];
        let r = evaluate(&vec![day; 10]);
        assert!(!r.minimum_met);
        assert_eq!(r.signals[2], 10);
        assert!(counts_table(&r).contains("B PRIME | 10 | 10"));
        assert!(!counts_table(&r).contains('%'));
    }
}
