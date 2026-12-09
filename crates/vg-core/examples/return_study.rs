//! Stage 3c, retrospective EXPLORATION on 2023-2024 only (2025 and later is sealed and dropped at load time).
//! Question (F.1): does flow add anything to the technical setup (B - C) and the other way round (B - A)?
//! Measure (F.2 / forward register): entry at the VWAP of t+1, exit at the close of t+5, prices adjusted for reference-price
//! resets (dividends are not in the export, so they are NOT adjusted), cost scenario B = 0.4% + 1 tick. Paired by day,
//! circular block bootstrap over days (block 10, 2,000 resamples), Holm over every test tried. Seven variants, all reported.
//!     zcat ~/vg-data/freq_prices_1100s.tsv.gz | cargo run --release -p vg-core --example return_study -- - FLOWS.tsv
//! FLOWS.tsv = studies/flow_windows_2023_2024.py output.

use std::collections::BTreeMap;

use vg_core::setup::{arms, setup_status, tick_size, FlowState, SetupStatus};
use vg_core::technical::{adjusted_series, compute_indicators, is_liquid};
use vg_core::{Bar, Date};

const SEALED_FROM: (i32, u8, u8) = (2025, 1, 1);
const HISTORY_CAP: usize = 250;
const HORIZON: usize = 5; // sessions: exit at the close of t+5, entry at the VWAP of t+1
const COST: f64 = 0.004;
const BLOCK: usize = 10;

/// (bpi, overlap) for the daily, 3-session and 5-session flow of one ticker-day.
type FlowCells = [(Option<f64>, Option<usize>); 3];
const RESAMPLES: usize = 2000;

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

#[derive(Clone, Copy)]
struct Variant {
    name: &'static str,
    window: usize, // 0 = 1 day, 1 = 3 days, 2 = 5 days (column of FLOWS)
    high: f64,
    wash_min: Option<usize>,
}

const VARIANTS: [Variant; 7] = [
    Variant {
        name: "V0 baseline: daily flow, BPI_HIGH 0.10, wash overlap >= 2",
        window: 0,
        high: 0.10,
        wash_min: Some(2),
    },
    Variant {
        name: "V1 flow over 3 sessions",
        window: 1,
        high: 0.10,
        wash_min: Some(2),
    },
    Variant {
        name: "V2 flow over 5 sessions",
        window: 2,
        high: 0.10,
        wash_min: Some(2),
    },
    Variant {
        name: "V3 BPI_HIGH 0.08",
        window: 0,
        high: 0.08,
        wash_min: Some(2),
    },
    Variant {
        name: "V4 BPI_HIGH 0.12",
        window: 0,
        high: 0.12,
        wash_min: Some(2),
    },
    Variant {
        name: "V5 wash rule overlap >= 3",
        window: 0,
        high: 0.10,
        wash_min: Some(3),
    },
    Variant {
        name: "V6 no wash rule",
        window: 0,
        high: 0.10,
        wash_min: None,
    },
];

fn flow(bpi: Option<f64>, ov: Option<usize>, v: &Variant) -> FlowState {
    let (Some(b), Some(o)) = (bpi, ov) else {
        return FlowState::Unknown;
    };
    let wash = v.wash_min.is_some_and(|m| o >= m);
    if b >= v.high {
        if wash {
            FlowState::Wash
        } else {
            FlowState::Accumulating
        }
    } else if b <= -v.high && !wash {
        FlowState::Distributing
    } else {
        FlowState::Neutral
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

/// Per signal day: arms per variant (A, B), the shared C, and the liquid universe.
struct Day {
    a: Vec<Cell>,
    b: Vec<Cell>,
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

/// Paired difference B - X over days; returns (estimate, ci_lo, ci_hi, p).
fn paired(days: &[(f64, f64)], rng: &mut Rng) -> Option<(f64, f64, f64, f64)> {
    // days: (a_d, w_d) = (sum of B minus nB * mean of X, nB) for every signal day (empty days are (0,0)).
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
    let p = (2.0 * le.min(ge) + 1.0) / (RESAMPLES as f64 + 1.0);
    Some((est, q(0.025), q(0.975), p.min(1.0)))
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut text = String::new();
    if args[1] == "-" {
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).unwrap();
    } else {
        text = std::fs::read_to_string(&args[1]).unwrap();
    }
    let sealed = Date::new(SEALED_FROM.0, SEALED_FROM.1, SEALED_FROM.2);
    let mut section = "";
    let mut cal: Vec<Date> = Vec::new();
    let mut bars: BTreeMap<String, BTreeMap<Date, Bar>> = BTreeMap::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('#') {
            section = Box::leak(name.to_string().into_boxed_str());
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match section {
            "cal" => {
                let d = date(f[0]);
                if d < sealed {
                    cal.push(d);
                }
            }
            "price" => {
                let d = date(f[0]);
                if d < sealed {
                    bars.entry(f[1].to_string()).or_default().insert(
                        d,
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
            }
            _ => {}
        }
    }
    cal.sort();
    drop(text);
    let mut flows: BTreeMap<(Date, String), FlowCells> = BTreeMap::new();
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let d = date(f[0]);
        assert!(d < sealed, "flow file contains sealed dates");
        let cell = |k: usize| (num(f[2 + 2 * k]), num(f[3 + 2 * k]).map(|x| x as usize));
        flows.insert((d, f[1].to_string()), [cell(0), cell(1), cell(2)]);
    }
    let first = cal.iter().position(|d| *d >= date("2023-01-02")).unwrap();
    let last = cal.len() - 1 - HORIZON; // the last signal day whose t+5 is before the seal
    eprintln!(
        "sessions before the seal: {} ({} .. {}); signal days {} .. {}",
        cal.len(),
        fmt(cal[0]),
        fmt(*cal.last().unwrap()),
        fmt(cal[first]),
        fmt(cal[last])
    );

    // Adjusted prices for returns, on one basis per ticker (full series before the seal).
    let mut adj: BTreeMap<&str, BTreeMap<Date, (f64, f64)>> = BTreeMap::new(); // date -> (adjusted close, factor)
    for (t, tb) in &bars {
        let s = adjusted_series(&cal, tb);
        let m = s
            .iter()
            .filter_map(|a| {
                tb.get(&a.date)
                    .and_then(|b| b.close)
                    .filter(|c| *c > 0.0)
                    .map(|c| (a.date, (a.close, a.close / c)))
            })
            .collect();
        adj.insert(t.as_str(), m);
    }

    let (mut no_exit, mut bad_vwap) = (0usize, 0usize);
    let mut days: Vec<Day> = Vec::new();
    let mut day_dates = Vec::new();
    for i in first..=last {
        let t = cal[i];
        let window = &cal[(i + 1).saturating_sub(HISTORY_CAP)..=i];
        let mut day = Day {
            a: vec![Cell::default(); VARIANTS.len()],
            b: vec![Cell::default(); VARIANTS.len()],
            c: Cell::default(),
            u: Cell::default(),
        };
        for (ticker, tb) in &bars {
            let Some(b) = tb.get(&t) else { continue };
            if b.volume.is_none_or(|v| v == 0.0) {
                continue;
            }
            let liquid = is_liquid(b.value);
            if !liquid {
                continue; // every arm requires liquid
            }
            // Outcome: VWAP of t+1 (raw), adjusted close of t+5.
            let Some(b1) = tb.get(&cal[i + 1]) else {
                no_exit += 1;
                continue;
            };
            let (Some(v1), Some(val1)) = (b1.volume.filter(|v| *v > 0.0), b1.value.filter(|v| *v > 0.0)) else {
                no_exit += 1;
                continue;
            };
            let Some(&(c5, _)) = adj[ticker.as_str()].get(&cal[i + HORIZON]) else {
                no_exit += 1;
                continue;
            };
            let Some(&(_, f1)) = adj[ticker.as_str()].get(&cal[i + 1]) else {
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
            if arms(FlowState::Neutral, &ind, liquid).c {
                day.c.push(gross, net);
            }
            if let Some(fl) = flows.get(&(t, ticker.clone())) {
                for (k, v) in VARIANTS.iter().enumerate() {
                    let (bpi, ov) = fl[v.window];
                    let state = flow(bpi, ov, v);
                    if state == FlowState::Accumulating {
                        day.a[k].push(gross, net);
                    }
                    if setup_status(state, &ind, liquid) == SetupStatus::Prime {
                        day.b[k].push(gross, net);
                    }
                }
            }
        }
        days.push(day);
        day_dates.push(t);
    }

    let pct = |x: f64| {
        if x.is_nan() {
            "-".to_string()
        } else {
            format!("{:+.2}%", x * 100.0)
        }
    };
    println!("# Return study, 2023-2024 (exploration; 2025+ sealed)\n");
    println!("Signal days: {} ({} .. {}); entry VWAP t+1, exit close t+5, cost scenario B (0.4% + 1 tick); dividends not adjusted.", days.len(), fmt(day_dates[0]), fmt(*day_dates.last().unwrap()));
    println!("Dropped: {no_exit} liquid ticker-days without t+1 trade or t+5 price; {bad_vwap} with VWAP outside the day's range.\n");
    let all_u: Vec<f64> = days.iter().flat_map(|d| d.u.gross.iter().copied()).collect();
    let all_un: Vec<f64> = days.iter().flat_map(|d| d.u.net.iter().copied()).collect();
    let all_c: Vec<f64> = days.iter().flat_map(|d| d.c.gross.iter().copied()).collect();
    let all_cn: Vec<f64> = days.iter().flat_map(|d| d.c.net.iter().copied()).collect();
    println!("Liquid universe: {} ticker-days, mean r5 {} gross, {} net. Arm C (technical only): {} signals, {} gross, {} net.\n", all_u.len(), pct(mean(&all_u)), pct(mean(&all_un)), all_c.len(), pct(mean(&all_c)), pct(mean(&all_cn)));

    let mut rng = Rng(20_261_210);
    struct Res {
        name: &'static str,
        q: &'static str,
        est: f64,
        lo: f64,
        hi: f64,
        p: f64,
    }
    let mut results: Vec<Res> = Vec::new();
    println!("| Variant | B signals | B days | A signals | B gross | B net | A gross | C gross | F.2 sample (300 / 60 days) |\n|---|---|---|---|---|---|---|---|---|");
    for (k, v) in VARIANTS.iter().enumerate() {
        let bg: Vec<f64> = days.iter().flat_map(|d| d.b[k].gross.iter().copied()).collect();
        let bn: Vec<f64> = days.iter().flat_map(|d| d.b[k].net.iter().copied()).collect();
        let ag: Vec<f64> = days.iter().flat_map(|d| d.a[k].gross.iter().copied()).collect();
        let bdays = days.iter().filter(|d| !d.b[k].gross.is_empty()).count();
        // B restricted to days where it exists, C is the same for all variants.
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            v.name,
            bg.len(),
            bdays,
            ag.len(),
            pct(mean(&bg)),
            pct(mean(&bn)),
            pct(mean(&ag)),
            pct(mean(&all_c)),
            if bg.len() >= 300 && bdays >= 60 {
                "met"
            } else {
                "NOT met"
            }
        );
        for (q, pick) in [("B - C", 0usize), ("B - A", 1usize)] {
            let d: Vec<(f64, f64)> = days
                .iter()
                .map(|d| {
                    let nb = d.b[k].gross.len() as f64;
                    if nb == 0.0 {
                        return (0.0, 0.0);
                    }
                    let x = if pick == 0 {
                        mean(&d.c.gross)
                    } else {
                        mean(&d.a[k].gross)
                    };
                    (d.b[k].gross.iter().sum::<f64>() - nb * x, nb)
                })
                .collect();
            if let Some((est, lo, hi, p)) = paired(&d, &mut rng) {
                results.push(Res {
                    name: v.name,
                    q: if pick == 0 { "B - C" } else { "B - A" },
                    est,
                    lo,
                    hi,
                    p,
                });
            }
            let _ = q;
        }
    }
    // Holm over every test tried.
    let m = results.len();
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|a, b| results[*a].p.partial_cmp(&results[*b].p).unwrap());
    let mut holm = vec![0.0; m];
    let mut run = 0.0f64;
    for (rank, &i) in order.iter().enumerate() {
        run = run.max(((m - rank) as f64 * results[i].p).min(1.0));
        holm[i] = run;
    }
    println!(
        "\n## Paired differences (gross r5, weighted by number of B signals; 95% interval from the block bootstrap)\n"
    );
    println!("{m} tests were run (7 variants x 2 questions); the Holm column corrects for all {m}.\n");
    println!("| Variant | Question | Difference | 95% interval | p | p Holm ({m}) |\n|---|---|---|---|---|---|");
    for (i, r) in results.iter().enumerate() {
        println!(
            "| {} | {} | {} | {} .. {} | {:.3} | {:.3} |",
            r.name,
            r.q,
            pct(r.est),
            pct(r.lo),
            pct(r.hi),
            r.p,
            holm[i]
        );
    }
}
