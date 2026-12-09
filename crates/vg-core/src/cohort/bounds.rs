//! Certain bounds on a broker cohort's NET value from the feed's two partial views (`vg/broker_bounds.py`):
//! the top net buyers with both sides exact, and the ladders of the top gross buyers and sellers. A broker
//! missing from a full ladder is below its cut-off on that side, so its value lies in `[0, cut-off]`.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::{BrokerFlowInput, BrokerLevelInput, Side};

/// Rungs per side the feed returns; fewer means everyone is visible.
pub const DEPTH: usize = 25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub lo: f64,
    pub hi: f64,
    /// Cohort brokers whose both sides are known exactly.
    pub n_exact: usize,
    /// Cohort brokers with at least one side only bounded by the cut-off.
    pub n_partial: usize,
    pub cut_buy: f64,
    pub cut_sell: f64,
}

impl Bounds {
    pub fn width(&self) -> f64 {
        self.hi - self.lo
    }
}

/// `(lo, hi)` per group. The three groups cover every broker, so their nets add to zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupBounds {
    pub foreign: (f64, f64),
    pub retail: (f64, f64),
    pub other: (f64, f64),
}

struct Book<'a> {
    buys: BTreeMap<&'a str, f64>,
    sells: BTreeMap<&'a str, f64>,
    cut_buy: f64,
    cut_sell: f64,
}

/// The smallest visible value if the ladder is full, else 0.
fn cutoff(vals: &[f64]) -> f64 {
    if vals.len() >= DEPTH {
        vals.iter().copied().fold(f64::INFINITY, f64::min)
    } else {
        0.0
    }
}

/// Merges the two views. `None` when there is no ladder at all.
fn collect<'a>(flows: &'a [BrokerFlowInput], levels: &'a [BrokerLevelInput]) -> Option<Book<'a>> {
    let mut buys = BTreeMap::new();
    let mut sells = BTreeMap::new();
    let mut buy_vals = Vec::new();
    let mut sell_vals = Vec::new();
    for level in levels {
        let Some(val) = level.val else { continue };
        let code = level.broker_code.as_str();
        match level.side {
            Side::Buy => {
                buys.insert(code, val);
                buy_vals.push(val);
            }
            Side::Sell => {
                sells.insert(code, val);
                sell_vals.push(val);
            }
        }
    }
    if buy_vals.is_empty() && sell_vals.is_empty() {
        return None;
    }
    for flow in flows {
        // Exact on both sides; only fills what the ladder does not show.
        let code = flow.broker_code.as_str();
        if let Some(v) = flow.buy_val {
            buys.entry(code).or_insert(v);
        }
        if let Some(v) = flow.sell_val {
            sells.entry(code).or_insert(v);
        }
    }
    Some(Book {
        buys,
        sells,
        cut_buy: cutoff(&buy_vals),
        cut_sell: cutoff(&sell_vals),
    })
}

fn bounds_of(book: &Book<'_>, cohort: &BTreeSet<&str>) -> Bounds {
    let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
    let (mut n_exact, mut n_partial) = (0, 0);
    for code in cohort {
        let buy = book.buys.get(code).copied();
        let sell = book.sells.get(code).copied();
        let (buy_lo, buy_hi) = buy.map_or((0.0, book.cut_buy), |v| (v, v));
        let (sell_lo, sell_hi) = sell.map_or((0.0, book.cut_sell), |v| (v, v));
        lo += buy_lo - sell_hi;
        hi += buy_hi - sell_lo;
        if buy.is_some() && sell.is_some() {
            n_exact += 1;
        } else if buy.is_some() || sell.is_some() || book.cut_buy != 0.0 || book.cut_sell != 0.0 {
            n_partial += 1;
        }
    }
    Bounds {
        lo,
        hi,
        n_exact,
        n_partial,
        cut_buy: book.cut_buy,
        cut_sell: book.cut_sell,
    }
}

/// `None` when there is no ladder (nothing to bound with).
pub fn cohort_net_bounds(
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    cohort: &BTreeSet<&str>,
) -> Option<Bounds> {
    collect(flows, levels).map(|book| bounds_of(&book, cohort))
}

/// Ranges for foreign houses, retail houses and everyone else (the complement of the other two).
pub fn group_net_bounds(
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    foreign: &BTreeSet<&str>,
    retail: &BTreeSet<&str>,
) -> Option<GroupBounds> {
    let book = collect(flows, levels)?;
    let f = bounds_of(&book, foreign);
    let r = bounds_of(&book, retail);
    Some(GroupBounds {
        foreign: (f.lo, f.hi),
        retail: (r.lo, r.hi),
        other: (-(f.hi + r.hi), -(f.lo + r.lo)),
    })
}

/// A lower bound on the value both bought and sold by the same broker on the day.
pub fn roundtrip_floor(flows: &[BrokerFlowInput], levels: &[BrokerLevelInput]) -> Option<f64> {
    let book = collect(flows, levels)?;
    Some(
        book.buys
            .iter()
            .filter_map(|(code, buy)| book.sells.get(code).map(|sell| buy.min(*sell)))
            .fold(0.0, |acc, v| acc + v),
    )
}
