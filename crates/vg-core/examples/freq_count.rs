//! Stage 3b, F.4 step 1: how often do arms A, B and C fire? FREQUENCY ONLY, no returns on purpose, so the parameters
//! can still be changed before they are frozen. Input: the TSV of `sql/freq_prices_360s.sql`.
//!     cargo run --release -p vg-core --example freq_count -- FILE.tsv [signal_days]      (FILE = - reads stdin, e.g. from zcat)

use std::collections::BTreeMap;

use vg_core::setup::{arms, flow_state, setup_status, FlowState, SetupStatus};
use vg_core::technical::{
    adjusted_series, compute_indicators, compute_indicators_with, is_liquid, regime, PriceTrend, Regime, TechParams,
};
use vg_core::{Bar, Date};

/// Sessions of history one signal day may use (EMA seeding depends on where the window starts).
const HISTORY_CAP: usize = 250;

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}

fn num(s: &str) -> Option<f64> {
    (s != "\\N").then(|| s.parse().unwrap())
}

#[derive(Default, Clone, Copy)]
struct Day {
    traded: usize,
    complete: usize, // all required indicators present
    flow_known: usize,
    liquid: usize,
    a: usize,
    b: usize,
    c: usize,
    a_and_c: usize,
    squeeze_recent: usize, // among liquid, complete
    breakout: usize,
    not_down: usize,
    acc: usize,
    sq_and_bo: usize,
    status: [usize; 7],
    above_ema50_liquid: usize,
    liquid_with_ema50: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = if args[1] == "-" {
        // `zcat ~/vg-data/freq_prices_1100s.tsv.gz | cargo run ... -- - 938`
        let mut t = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut t).expect("stdin");
        t
    } else {
        std::fs::read_to_string(&args[1]).expect("export file")
    };
    let signal_days: usize = args.get(2).map_or(210, |v| v.parse().unwrap());

    let mut section = "";
    let mut cal: Vec<Date> = Vec::new();
    let mut bars: BTreeMap<String, BTreeMap<Date, Bar>> = BTreeMap::new();
    let mut ihsg: BTreeMap<Date, f64> = BTreeMap::new();
    let mut flow: BTreeMap<(Date, String), (f64, usize)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('#') {
            section = Box::leak(name.to_string().into_boxed_str());
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match section {
            "cal" => cal.push(date(f[0])),
            "price" => {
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
            "ihsg" => {
                if let Some(v) = num(f[1]) {
                    ihsg.insert(date(f[0]), v);
                }
            }
            "flow" => {
                if let (Some(b), Some(o)) = (num(f[2]), num(f[3])) {
                    flow.insert((date(f[0]), f[1].to_string()), (b, o as usize));
                }
            }
            _ => {}
        }
    }
    cal.sort();
    let first_signal = cal.len().saturating_sub(signal_days);
    eprintln!(
        "{} sessions, {} tickers, signal days {} .. {}",
        cal.len(),
        bars.len(),
        fmt(cal[first_signal]),
        fmt(*cal.last().unwrap())
    );

    let mut days: Vec<(Date, Day, Option<Regime>)> = Vec::new();
    for i in first_signal..cal.len() {
        let t = cal[i];
        let window = &cal[(i + 1).saturating_sub(HISTORY_CAP)..=i];
        let mut d = Day::default();
        for (ticker, tb) in &bars {
            let Some(b) = tb.get(&t) else { continue };
            if b.volume.is_none_or(|v| v == 0.0) {
                continue;
            }
            d.traded += 1;
            let series = adjusted_series(window, tb);
            let ind = compute_indicators(&series);
            let liquid = is_liquid(b.value);
            let f = flow
                .get(&(t, ticker.clone()))
                .map_or(FlowState::Unknown, |(bpi, ov)| flow_state(Some(*bpi), Some(*ov)));
            if liquid {
                d.liquid += 1;
                if let (Some(e), Some(c)) = (ind.ema50, ind.close) {
                    d.liquid_with_ema50 += 1;
                    d.above_ema50_liquid += usize::from(c > e);
                }
            }
            let complete = ind.trend.is_some()
                && ind.atr14_ta.is_some()
                && ind.extension.is_some()
                && ind.squeeze_recent.is_some()
                && ind.breakout.is_some();
            d.complete += usize::from(complete);
            d.flow_known += usize::from(f != FlowState::Unknown);
            let status = setup_status(f, &ind, liquid);
            d.status[match status {
                SetupStatus::Unknown => 0,
                SetupStatus::Wash => 1,
                SetupStatus::Distribution => 2,
                SetupStatus::LateMarkup => 3,
                SetupStatus::Prime => 4,
                SetupStatus::Watch => 5,
                SetupStatus::None => 6,
            }] += 1;
            let a = arms(f, &ind, liquid);
            d.a += usize::from(a.a);
            d.b += usize::from(a.b);
            d.c += usize::from(a.c);
            d.a_and_c += usize::from(a.a && a.c);
            if liquid && complete {
                d.squeeze_recent += usize::from(ind.squeeze_recent == Some(true));
                d.breakout += usize::from(ind.breakout == Some(true));
                d.not_down += usize::from(ind.trend.is_some_and(|x| x != PriceTrend::Down));
                d.acc += usize::from(f == FlowState::Accumulating);
                d.sq_and_bo += usize::from(ind.squeeze_recent == Some(true) && ind.breakout == Some(true));
            }
        }
        let closes: Vec<f64> = window.iter().filter_map(|x| ihsg.get(x).copied()).collect();
        let share = (d.liquid_with_ema50 > 0).then(|| d.above_ema50_liquid as f64 / d.liquid_with_ema50 as f64);
        days.push((t, d, regime(&closes, share)));
    }

    let n = days.len();
    let sum = |f: fn(&Day) -> usize| days.iter().map(|(_, d, _)| f(d)).sum::<usize>();
    let med = |f: fn(&Day) -> usize| {
        let mut v: Vec<usize> = days.iter().map(|(_, d, _)| f(d)).collect();
        v.sort();
        v[v.len() / 2]
    };
    let zero = |f: fn(&Day) -> usize| days.iter().filter(|(_, d, _)| f(d) == 0).count();
    println!("# Frequency of arms A, B, C (F.4 step 1; no returns)\n");
    println!("Signal days: {} ({} .. {}); history per signal day: up to {HISTORY_CAP} sessions; traded tickers per day: median {}", n, fmt(days[0].0), fmt(days[n - 1].0), med(|d| d.traded));
    println!("Tickers with every required indicator: median {}/day; liquid: median {}/day; flow known (stored bpi3): median {}/day\n", med(|d| d.complete), med(|d| d.liquid), med(|d| d.flow_known));
    println!("| Arm | Total ticker-days | Mean/day | Median/day | Max/day | Days with 0 |\n|---|---|---|---|---|---|");
    for (name, f) in [
        ("A flow only", (|d: &Day| d.a) as fn(&Day) -> usize),
        ("B PRIME", |d| d.b),
        ("C technical only", |d| d.c),
    ] {
        let mx = days.iter().map(|(_, d, _)| f(d)).max().unwrap();
        println!(
            "| {name} | {} | {:.2} | {} | {mx} | {} |",
            sum(f),
            sum(f) as f64 / n as f64,
            med(f),
            zero(f)
        );
    }
    println!(
        "| A and C together | {} | {:.2} | {} | | {} |\n",
        sum(|d| d.a_and_c),
        sum(|d| d.a_and_c) as f64 / n as f64,
        med(|d| d.a_and_c),
        zero(|d| d.a_and_c)
    );
    println!("Conditions among liquid tickers with every indicator (ticker-days): squeeze_recent {}, breakout {}, both {}, trend not down {}, flow accumulating {}", sum(|d| d.squeeze_recent), sum(|d| d.breakout), sum(|d| d.sq_and_bo), sum(|d| d.not_down), sum(|d| d.acc));
    let names = ["N/A", "Wash", "Distribution", "LateMarkup", "PRIME", "Watch", "None"];
    let totals: Vec<String> = (0..7)
        .map(|k| {
            format!(
                "{} {}",
                names[k],
                days.iter().map(|(_, d, _)| d.status[k]).sum::<usize>()
            )
        })
        .collect();
    println!("Status (ticker-days): {}\n", totals.join(", "));
    let mut bull = [0usize; 4];
    for (_, _, r) in &days {
        bull[match r {
            Some(Regime::Bull) => 0,
            Some(Regime::Neutral) => 1,
            Some(Regime::Bear) => 2,
            None => 3,
        }] += 1;
    }
    println!(
        "Regime days: Bull {}, Neutral {}, Bear {}, unknown {}\n",
        bull[0], bull[1], bull[2], bull[3]
    );
    println!("| Month | Days | A | B | C |\n|---|---|---|---|---|");
    let mut months: BTreeMap<(i32, u8), (usize, usize, usize, usize)> = BTreeMap::new();
    for (t, d, _) in &days {
        let m = months.entry((t.year, t.month)).or_default();
        *m = (m.0 + 1, m.1 + d.a, m.2 + d.b, m.3 + d.c);
    }
    for ((y, m), (nd, a, b, c)) in months {
        println!("| {y}-{m:02} | {nd} | {a} | {b} | {c} |");
    }
    sensitivity(&cal, first_signal, &bars, &flow);
}

/// How often would arm B fire if one proposed number were different? Frequency only. Only tickers whose stored flow
/// is `Accumulating` can be PRIME, so only those are recomputed.
fn sensitivity(
    cal: &[Date],
    first_signal: usize,
    bars: &BTreeMap<String, BTreeMap<Date, Bar>>,
    flow: &BTreeMap<(Date, String), (f64, usize)>,
) {
    struct V {
        name: &'static str,
        p: TechParams,
        min_value: f64,
        drop_squeeze: bool,
        drop_breakout: bool,
    }
    let base = TechParams::default();
    let v = |name, p, min_value, drop_squeeze, drop_breakout| V {
        name,
        p,
        min_value,
        drop_squeeze,
        drop_breakout,
    };
    let pct = |q| TechParams {
        squeeze_percentile: q,
        ..base
    };
    let variants = vec![
        v(
            "proposal (percentile 10, 5 recent days, breakout 20, liquid 5B)",
            base,
            5e9,
            false,
            false,
        ),
        v("squeeze percentile 20", pct(0.20), 5e9, false, false),
        v("squeeze percentile 30", pct(0.30), 5e9, false, false),
        v(
            "squeeze_recent over 10 days",
            TechParams {
                squeeze_recent_days: 10,
                ..base
            },
            5e9,
            false,
            false,
        ),
        v(
            "breakout over 10 sessions",
            TechParams {
                breakout_lookback: 10,
                ..base
            },
            5e9,
            false,
            false,
        ),
        v(
            "breakout over 15 sessions",
            TechParams {
                breakout_lookback: 15,
                ..base
            },
            5e9,
            false,
            false,
        ),
        v("liquid from Rp2B", base, 2e9, false, false),
        v("liquid from Rp1B", base, 1e9, false, false),
        v("without the squeeze condition", base, 5e9, true, false),
        v("without the breakout condition", base, 5e9, false, true),
        v(
            "percentile 20 + 10 recent days",
            TechParams {
                squeeze_recent_days: 10,
                ..pct(0.20)
            },
            5e9,
            false,
            false,
        ),
        v(
            "percentile 20 + breakout 10",
            TechParams {
                breakout_lookback: 10,
                ..pct(0.20)
            },
            5e9,
            false,
            false,
        ),
        v(
            "percentile 20 + 10 recent days + breakout 10",
            TechParams {
                squeeze_recent_days: 10,
                breakout_lookback: 10,
                ..pct(0.20)
            },
            5e9,
            false,
            false,
        ),
    ];
    let mut count = vec![0usize; variants.len()];
    let mut days_with = vec![0usize; variants.len()];
    let mut tickers: Vec<std::collections::BTreeSet<&str>> = vec![Default::default(); variants.len()];
    let n_days = cal.len() - first_signal;
    for i in first_signal..cal.len() {
        let t = cal[i];
        let window = &cal[(i + 1).saturating_sub(HISTORY_CAP)..=i];
        let mut hit = vec![false; variants.len()];
        for (ticker, tb) in bars {
            let Some(b) = tb.get(&t) else { continue };
            let Some((bpi, ov)) = flow.get(&(t, ticker.clone())) else {
                continue;
            };
            if flow_state(Some(*bpi), Some(*ov)) != FlowState::Accumulating || b.value.is_none_or(|x| x < 1e9) {
                continue;
            }
            let series = adjusted_series(window, tb);
            for (k, var) in variants.iter().enumerate() {
                let mut ind = compute_indicators_with(&series, &var.p);
                if var.drop_squeeze && ind.squeeze_recent.is_some() {
                    ind.squeeze_recent = Some(true);
                }
                if var.drop_breakout && ind.breakout.is_some() {
                    ind.breakout = Some(true);
                }
                let liquid = b.value.is_some_and(|x| x >= var.min_value);
                if setup_status(FlowState::Accumulating, &ind, liquid) == SetupStatus::Prime {
                    count[k] += 1;
                    hit[k] = true;
                    tickers[k].insert(ticker.as_str());
                }
            }
        }
        for k in 0..variants.len() {
            days_with[k] += usize::from(hit[k]);
        }
    }
    println!("\n## Arm B under one different number (frequency only)\n");
    println!("| Variant | B ticker-days | Mean/day | Days with at least 1 | Distinct tickers |\n|---|---|---|---|---|");
    for (k, var) in variants.iter().enumerate() {
        println!(
            "| {} | {} | {:.2} | {} of {n_days} | {} |",
            var.name,
            count[k],
            count[k] as f64 / n_days as f64,
            days_with[k],
            tickers[k].len()
        );
    }
}

fn fmt(d: Date) -> String {
    format!("{}-{:02}-{:02}", d.year, d.month, d.day)
}
