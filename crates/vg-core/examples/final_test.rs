//! Pre-registered test of the frozen v2 parameters (V2-FREEZE-1.md). ONE configuration only: the proposal, no variants.
//! Questions (F.1): B - C > 0 and B - A > 0, Holm over these two. Measure (F.2): entry VWAP of t+1, exit close of t+5, reference-price
//! resets adjusted, dividends not adjusted (not in the export), cost scenario B (0.4% + 1 tick), paired by day (weighted by the
//! number of B signals), circular block bootstrap over days.
//!
//!     zcat ~/vg-data/freq_prices_1100s.tsv.gz | cargo run --release -p vg-core --example final_test -- - FROM TO
//!
//! FROM and TO are the first and last signal day (YYYY-MM-DD). A range that reaches 2025-01-01 (the sealed period) is only run when
//! `freeze/v2.0.0.sha256` verifies (`sha256sum -c`), and only ONCE: the run is logged in `freeze/sealed-run.log`, and a second run
//! of a sealed range is refused. A range before 2025 loads no data from 2025 on.

use std::collections::BTreeMap;
use std::io::Write;

use vg_core::setup::{arms, flow_state, setup_status, tick_size, SetupStatus};
use vg_core::technical::{adjusted_series, compute_indicators, is_liquid};
use vg_core::{Bar, Date};

// Measurement protocol (frozen together with the sources: this file is in freeze/v2.0.0.sha256).
const HISTORY_CAP: usize = 250; // sessions of history per signal day
const HORIZON: usize = 5; // exit at the close of t+5, entry at the VWAP of t+1
const COST: f64 = 0.004; // plus one tick over the entry price
const BLOCK: usize = 10; // days per bootstrap block
const RESAMPLES: usize = 2000;
const SEED: u64 = 20_261_210;
const SEALED_FROM: (i32, u8, u8) = (2025, 1, 1);

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}
fn num(s: &str) -> Option<f64> {
    (s != "\\N" && !s.is_empty()).then(|| s.parse().unwrap())
}
fn fmt(d: Date) -> String {
    format!("{}-{:02}-{:02}", d.year, d.month, d.day)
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

#[derive(Default, Clone)]
struct Cell {
    gross: Vec<f64>,
    net: Vec<f64>,
}
impl Cell {
    fn push(&mut self, g: f64, n: f64) {
        self.gross.push(g);
        self.net.push(n);
    }
}
#[derive(Default)]
struct Day {
    a: Cell,
    b: Cell,
    c: Cell,
    u: Cell,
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

/// Paired difference over days: `days` = (sum of B minus nB * mean of X, nB) for every signal day. (estimate, lo, hi, p).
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (from, to) = (date(&args[2]), date(&args[3]));
    let sealed = Date::new(SEALED_FROM.0, SEALED_FROM.1, SEALED_FROM.2);
    let opens_sealed = to >= sealed;
    if opens_sealed {
        let ok = std::process::Command::new("sha256sum")
            .args(["-c", "--quiet", "freeze/v2.0.0.sha256"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("REFUSED: freeze/v2.0.0.sha256 does not verify (run from the repository root; the frozen sources must be unchanged).");
            std::process::exit(2);
        }
        let log = std::fs::read_to_string("freeze/sealed-run.log").unwrap_or_default();
        if log.lines().any(|l| l.contains("OPENED")) {
            eprintln!("REFUSED: the sealed period was already opened once (freeze/sealed-run.log).");
            std::process::exit(2);
        }
    }

    let mut text = String::new();
    if args[1] == "-" {
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).unwrap();
    } else {
        text = std::fs::read_to_string(&args[1]).unwrap();
    }
    let keep = |d: Date| opens_sealed || d < sealed;
    let mut section = "";
    let mut cal: Vec<Date> = Vec::new();
    let mut bars: BTreeMap<String, BTreeMap<Date, Bar>> = BTreeMap::new();
    let mut stored: BTreeMap<(Date, String), (f64, usize)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('#') {
            section = Box::leak(name.to_string().into_boxed_str());
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match section {
            "cal" if keep(date(f[0])) => cal.push(date(f[0])),
            "price" if keep(date(f[0])) => {
                bars.entry(f[1].to_string()).or_default().insert(
                    date(f[0]),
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
            "flow" if keep(date(f[0])) => {
                if let (Some(b), Some(o)) = (num(f[2]), num(f[3])) {
                    stored.insert((date(f[0]), f[1].to_string()), (b, o as usize));
                }
            }
            _ => {}
        }
    }
    drop(text);
    cal.sort();
    let first = cal.iter().position(|d| *d >= from).expect("FROM not in the calendar");
    let last = (cal.iter().rposition(|d| *d <= to).unwrap()).min(cal.len() - 1 - HORIZON);
    eprintln!(
        "signal days {} .. {} ({} sessions loaded, {} .. {})",
        fmt(cal[first]),
        fmt(cal[last]),
        cal.len(),
        fmt(cal[0]),
        fmt(*cal.last().unwrap())
    );

    let mut adj: BTreeMap<&str, BTreeMap<Date, (f64, f64)>> = BTreeMap::new(); // date -> (adjusted close, adjustment factor)
    for (t, tb) in &bars {
        let s = adjusted_series(&cal, tb);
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

    let (mut no_exit, mut bad_vwap) = (0usize, 0usize);
    let mut days: Vec<(Date, Day)> = Vec::new();
    for i in first..=last {
        let t = cal[i];
        let window = &cal[(i + 1).saturating_sub(HISTORY_CAP)..=i];
        let mut day = Day::default();
        for (ticker, tb) in &bars {
            let Some(b) = tb.get(&t) else { continue };
            if b.volume.is_none_or(|v| v == 0.0) || !is_liquid(b.value) {
                continue;
            }
            let Some(b1) = tb.get(&cal[i + 1]) else {
                no_exit += 1;
                continue;
            };
            let (Some(v1), Some(val1)) = (b1.volume.filter(|v| *v > 0.0), b1.value.filter(|v| *v > 0.0)) else {
                no_exit += 1;
                continue;
            };
            let (Some(&(c5, _)), Some(&(_, f1))) = (
                adj[ticker.as_str()].get(&cal[i + HORIZON]),
                adj[ticker.as_str()].get(&cal[i + 1]),
            ) else {
                no_exit += 1;
                continue;
            };
            let vwap = val1 / v1;
            if let (Some(hi), Some(lo)) = (b1.high, b1.low) {
                if vwap > hi * 1.01 || vwap < lo * 0.99 {
                    bad_vwap += 1;
                    continue;
                }
            }
            let gross = c5 / (vwap * f1) - 1.0;
            let net = gross - COST - tick_size(vwap) / vwap;
            day.u.push(gross, net);
            let ind = compute_indicators(&adjusted_series(window, tb));
            let flow = stored
                .get(&(t, ticker.clone()))
                .map(|(b, o)| flow_state(Some(*b), Some(*o)))
                .unwrap_or(vg_core::setup::FlowState::Unknown);
            let a = arms(flow, &ind, true);
            if a.a {
                day.a.push(gross, net);
            }
            if setup_status(flow, &ind, true) == SetupStatus::Prime {
                day.b.push(gross, net);
            }
            if arms(vg_core::setup::FlowState::Neutral, &ind, true).c {
                day.c.push(gross, net);
            }
        }
        days.push((t, day));
    }

    let all = |f: fn(&Day) -> &Cell, net: bool| -> Vec<f64> {
        days.iter()
            .flat_map(|(_, d)| if net { f(d).net.clone() } else { f(d).gross.clone() })
            .collect()
    };
    let mut out = String::new();
    let mut p = |s: String| {
        println!("{s}");
        out.push_str(&s);
        out.push('\n');
    };
    p(format!(
        "# Final test of the frozen parameters, signal days {} .. {} ({} days)\n",
        fmt(days[0].0),
        fmt(days.last().unwrap().0),
        days.len()
    ));
    p(format!("Entry VWAP t+1, exit close t+5, cost scenario B, liquid only, dividends not adjusted. Dropped: {no_exit} liquid ticker-days without t+1 trade or t+5 price; {bad_vwap} with VWAP outside the day's range.\n"));
    p("| Group | Signals | Days | Mean r5 gross | Mean r5 net |\n|---|---|---|---|---|".into());
    for (name, f) in [
        ("Liquid universe", (|d: &Day| &d.u) as fn(&Day) -> &Cell),
        ("A flow only", |d| &d.a),
        ("B PRIME", |d| &d.b),
        ("C technical only", |d| &d.c),
    ] {
        let (g, n) = (all(f, false), all(f, true));
        p(format!(
            "| {name} | {} | {} | {} | {} |",
            g.len(),
            days.iter().filter(|(_, d)| !f(d).gross.is_empty()).count(),
            pct(mean(&g)),
            pct(mean(&n))
        ));
    }
    p(String::new());
    let mut rng = Rng(SEED);
    let mut res = Vec::new();
    for (q, pick) in [("B - C", 0), ("B - A", 1)] {
        let d: Vec<(f64, f64)> = days
            .iter()
            .map(|(_, d)| {
                let nb = d.b.gross.len() as f64;
                if nb == 0.0 {
                    return (0.0, 0.0);
                }
                let x = if pick == 0 { mean(&d.c.gross) } else { mean(&d.a.gross) };
                (d.b.gross.iter().sum::<f64>() - nb * x, nb)
            })
            .collect();
        res.push((q, paired(&d, &mut rng)));
    }
    let mut ps: Vec<f64> = res.iter().filter_map(|(_, r)| r.map(|x| x.3)).collect();
    ps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let holm = |p: f64| {
        if ps.len() == 2 {
            if p <= ps[0] {
                (2.0 * p).min(1.0)
            } else {
                (2.0 * ps[0]).min(1.0).max(p)
            }
        } else {
            p
        }
    };
    p("| Question | Difference (gross r5) | 95% interval | p | p Holm (2) |\n|---|---|---|---|---|".into());
    for (q, r) in &res {
        match r {
            Some((est, lo, hi, pv)) => p(format!(
                "| {q} | {} | {} .. {} | {:.3} | {:.3} |",
                pct(*est),
                pct(*lo),
                pct(*hi),
                pv,
                holm(*pv)
            )),
            None => p(format!("| {q} | no B signals | | | |")),
        }
    }
    let nb = all(|d| &d.b, false).len();
    let bd = days.iter().filter(|(_, d)| !d.b.gross.is_empty()).count();
    p(format!(
        "\nF.2 minimum sample (300 signals and 60 days) for B: {} ({nb} signals, {bd} days).",
        if nb >= 300 && bd >= 60 { "met" } else { "NOT met" }
    ));
    if opens_sealed {
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("freeze/sealed-run.log")
            .unwrap();
        writeln!(
            log,
            "OPENED {} {}..{} B={} days={} B-C_p={:.3}",
            args[0].rsplit('/').next().unwrap(),
            fmt(days[0].0),
            fmt(days.last().unwrap().0),
            nb,
            bd,
            res[0].1.map_or(f64::NAN, |x| x.3)
        )
        .unwrap();
    }
}
