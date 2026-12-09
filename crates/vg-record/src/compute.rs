//! One session of rows: every ticker that traded, with its arms, status and entry zone (D.3). Same per-ticker path as `examples/freq_count.rs`.

use std::collections::BTreeMap;

use vg_core::setup::{arms, cost3, entry_zone, flow_state, setup_status, FlowState, SetupStatus};
use vg_core::technical::{adjusted_series, compute_indicators, is_liquid, PriceTrend};
use vg_core::{Bar, Date};

/// Sessions of history one signal day may use (EMA seeding depends on where the window starts); same as the frozen `final_test`.
pub const HISTORY_CAP: usize = 250;

/// `(val, avg_price)` of the buyer ranks, in rank order.
pub type BuyerLadder = Vec<(Option<f64>, Option<f64>)>;

/// Everything needed to compute `session`. `cal` is oldest first and ends with `session`.
#[derive(Default)]
pub struct Inputs {
    pub session: Option<Date>,
    pub cal: Vec<Date>,
    pub bars: BTreeMap<String, BTreeMap<Date, Bar>>,
    /// Stored `bpi3` and `bpi_overlap3` of the session (None for a ticker with no stored flow).
    pub flow: BTreeMap<String, (f64, usize)>,
    /// `(val, avg_price)` of buyer ranks 1..3 of the session, in rank order.
    pub buyers: BTreeMap<String, BuyerLadder>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub session: Date,
    pub ticker: String,
    pub liquid: bool,
    pub flow_state: &'static str,
    pub bpi3: Option<f64>,
    pub overlap3: Option<usize>,
    pub trend: Option<&'static str>,
    pub squeeze_recent: Option<bool>,
    pub breakout: Option<bool>,
    pub status: &'static str,
    pub arm_a: bool,
    pub arm_b: bool,
    pub arm_c: bool,
    pub close: Option<f64>,
    pub day_value: Option<f64>,
    /// Entry zone (lower, upper, mid, stop); only for arm B.
    pub zone: Option<(f64, f64, f64, f64)>,
}

fn flow_label(f: FlowState) -> &'static str {
    match f {
        FlowState::Accumulating => "ACCUMULATING",
        FlowState::Distributing => "DISTRIBUTING",
        FlowState::Wash => "WASH",
        FlowState::Neutral => "NEUTRAL",
        FlowState::Unknown => "UNKNOWN",
    }
}

fn trend_label(t: PriceTrend) -> &'static str {
    match t {
        PriceTrend::Up => "UP",
        PriceTrend::Down => "DOWN",
        PriceTrend::Side => "SIDE",
    }
}

fn status_label(s: SetupStatus) -> &'static str {
    match s {
        SetupStatus::Unknown => "UNKNOWN",
        SetupStatus::Wash => "WASH",
        SetupStatus::Distribution => "DISTRIBUTION",
        SetupStatus::LateMarkup => "LATE_MARKUP",
        SetupStatus::Prime => "PRIME",
        SetupStatus::Watch => "WATCH",
        SetupStatus::None => "NONE",
    }
}

/// Rows for every ticker that traded on the session (volume > 0), sorted by ticker.
pub fn compute_rows(inp: &Inputs) -> Vec<Row> {
    compute_rows_ref(&inp.cal, &inp.bars, &inp.flow, &inp.buyers)
}

/// Same as `compute_rows` without owning the data (`cal` ends with the session), so a loop over many days does not copy the price history.
pub fn compute_rows_ref(
    cal: &[Date],
    bars: &BTreeMap<String, BTreeMap<Date, Bar>>,
    flow: &BTreeMap<String, (f64, usize)>,
    buyers: &BTreeMap<String, BuyerLadder>,
) -> Vec<Row> {
    let Some(&t) = cal.last() else { return Vec::new() };
    let window = &cal[cal.len().saturating_sub(HISTORY_CAP)..];
    let mut out = Vec::new();
    for (ticker, tb) in bars {
        let Some(b) = tb.get(&t) else { continue };
        if b.volume.is_none_or(|v| v == 0.0) {
            continue;
        }
        let ind = compute_indicators(&adjusted_series(window, tb));
        let liquid = is_liquid(b.value);
        let flow = flow.get(ticker).copied();
        let f = flow.map_or(FlowState::Unknown, |(bpi, ov)| flow_state(Some(bpi), Some(ov)));
        let a = arms(f, &ind, liquid);
        let status = setup_status(f, &ind, liquid);
        let zone = if a.b {
            ind.ema20.zip(ind.atr14_ta).map(|(ema20, atr)| {
                let c3 = buyers.get(ticker).and_then(|l| cost3(l));
                let z = entry_zone(c3, ema20, atr);
                (z.lower, z.upper, z.mid, z.stop)
            })
        } else {
            None
        };
        out.push(Row {
            session: t,
            ticker: ticker.clone(),
            liquid,
            flow_state: flow_label(f),
            bpi3: flow.map(|x| x.0),
            overlap3: flow.map(|x| x.1),
            trend: ind.trend.map(trend_label),
            squeeze_recent: ind.squeeze_recent,
            breakout: ind.breakout,
            status: status_label(status),
            arm_a: a.a,
            arm_b: a.b,
            arm_c: a.c,
            close: ind.close,
            day_value: b.value,
            zone,
        });
    }
    out
}

/// Counts of arms A, B, C in a set of rows (what `freq_count` prints per day).
pub fn arm_counts(rows: &[Row]) -> (usize, usize, usize) {
    (
        rows.iter().filter(|r| r.arm_a).count(),
        rows.iter().filter(|r| r.arm_b).count(),
        rows.iter().filter(|r| r.arm_c).count(),
    )
}
