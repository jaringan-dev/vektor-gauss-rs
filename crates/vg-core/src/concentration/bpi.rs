//! Bandar Power Index and net-buyer concentration (`vg/engine/scoring.py`). Descriptive only; not validated.

use std::collections::BTreeSet;

/// A top-N share can exceed 1 only if the units disagree. Tolerate rounding, no more.
const SHARE_TOLERANCE: f64 = 1e-6;

/// Top-N concentration of GROSS buying and selling as a share of the day's traded value.
#[derive(Clone, Debug, PartialEq)]
pub struct BandarPower {
    pub day_value: f64,
    pub cr3_buy: f64,
    pub cr5_buy: f64,
    pub cr3_sell: f64,
    pub cr5_sell: f64,
    pub bpi3: f64,
    pub bpi5: f64,
    pub top_buyer: String,
    pub top_seller: String,
    /// Brokers in BOTH top-3 lists.
    pub overlap3: usize,
    pub n_buy_rungs: usize,
    pub n_sell_rungs: usize,
}

/// Positive values only, largest first. The sort is stable, so ties keep the input order, as in Python.
fn ranked<'a>(levels: &[(&'a str, Option<f64>)]) -> Vec<(&'a str, f64)> {
    let mut out: Vec<(&str, f64)> = levels
        .iter()
        .filter_map(|&(code, val)| val.filter(|v| *v > 0.0).map(|v| (code, v)))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// `None` when a ladder is empty, the day value is missing or not positive, or a share exceeds 1.
pub fn bandar_power(
    buy_levels: &[(&str, Option<f64>)],
    sell_levels: &[(&str, Option<f64>)],
    day_value: Option<f64>,
) -> Option<BandarPower> {
    let dv = day_value.filter(|v| *v > 0.0)?;
    let buys = ranked(buy_levels);
    let sells = ranked(sell_levels);
    let (top_buyer, top_seller) = (buys.first()?.0.to_string(), sells.first()?.0.to_string());

    let share = |rows: &[(&str, f64)], n: usize| rows.iter().take(n).fold(0.0, |acc, r| acc + r.1) / dv;
    let (cr3_buy, cr5_buy) = (share(&buys, 3), share(&buys, 5));
    let (cr3_sell, cr5_sell) = (share(&sells, 3), share(&sells, 5));
    if cr3_buy.max(cr5_buy).max(cr3_sell).max(cr5_sell) > 1.0 + SHARE_TOLERANCE {
        return None;
    }
    let top3 = |rows: &[(&str, f64)]| rows.iter().take(3).map(|r| r.0.to_string()).collect::<BTreeSet<_>>();
    Some(BandarPower {
        day_value: dv,
        cr3_buy,
        cr5_buy,
        cr3_sell,
        cr5_sell,
        bpi3: cr3_buy - cr3_sell,
        bpi5: cr5_buy - cr5_sell,
        top_buyer,
        top_seller,
        overlap3: top3(&buys).intersection(&top3(&sells)).count(),
        n_buy_rungs: buys.len(),
        n_sell_rungs: sells.len(),
    })
}

/// Share of the listed NET buying held by the top 1 / 3 / 5 net buyers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetBuyerConcentration {
    pub cr1: f64,
    pub cr3: f64,
    pub cr5: f64,
    pub n_net_buyers: usize,
    pub total_net_buying: f64,
}

/// Only positive nets count. `None` if nobody net-bought.
pub fn net_buyer_concentration(net_vals: impl IntoIterator<Item = Option<f64>>) -> Option<NetBuyerConcentration> {
    let mut buyers: Vec<f64> = net_vals.into_iter().flatten().filter(|v| *v > 0.0).collect();
    buyers.sort_by(|a, b| b.total_cmp(a));
    let top = |n: usize| buyers.iter().take(n).fold(0.0, |acc, v| acc + v);
    let total = top(buyers.len());
    if total <= 0.0 {
        return None;
    }
    Some(NetBuyerConcentration {
        cr1: top(1) / total,
        cr3: top(3) / total,
        cr5: top(5) / total,
        n_net_buyers: buyers.len(),
        total_net_buying: total,
    })
}
