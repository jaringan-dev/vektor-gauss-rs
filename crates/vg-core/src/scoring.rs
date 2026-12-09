//! The measures of `vg/engine/scoring.py`: Bandar Power Index, net-buyer concentration, aggressor ratio and
//! retail divergence. Descriptive only; none is validated as a signal.

use std::collections::BTreeSet;

use crate::bounds::group_net_bounds;
use crate::session::{BrokerFlowInput, BrokerLevelInput, DoneLevelInput};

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

/// HAKA (buyer lifts the offer) against HAKI (seller hits the bid), by volume, over the chosen boards.
#[derive(Clone, Debug, PartialEq)]
pub struct AggressorRatio {
    pub boards: Vec<String>,
    pub qty: f64,
    pub haka_qty: f64,
    pub haki_qty: f64,
    pub unclassified_qty: f64,
    /// `None` if neither side is classified.
    pub haka_share: Option<f64>,
    /// `None` if there is no HAKI volume.
    pub ratio: Option<f64>,
    pub coverage: f64,
    pub price_levels: usize,
}

/// `None` when no row is on `boards` or the volume is zero. The regular board is `RG`.
///
/// Parity exception: a missing quantity counts as 0, as `float(q or 0)` does in Python. Change it there first,
/// as a new ruleset version.
pub fn aggressor_ratio(rows: &[DoneLevelInput], boards: &[&str]) -> Option<AggressorRatio> {
    let (mut qty, mut haka, mut haki) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut price_levels = 0;
    for row in rows.iter().filter(|r| boards.contains(&r.board.as_str())) {
        price_levels += 1;
        qty += row.qty.unwrap_or(0.0);
        haka += row.buy_aggressor_qty.unwrap_or(0.0);
        haki += row.sell_aggressor_qty.unwrap_or(0.0);
    }
    if price_levels == 0 || qty <= 0.0 {
        return None;
    }
    let classified = haka + haki;
    Some(AggressorRatio {
        boards: boards.iter().map(|b| b.to_string()).collect(),
        qty,
        haka_qty: haka,
        haki_qty: haki,
        unclassified_qty: (qty - classified).max(0.0),
        haka_share: (classified > 0.0).then(|| haka / classified),
        ratio: (haki > 0.0).then(|| haka / haki),
        coverage: classified / qty,
        price_levels,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DivergenceState {
    RetailBuyingInstitutionsSelling,
    RetailSellingInstitutionsBuying,
    BothBuying,
    BothSelling,
    /// The data does not settle it: the normal outcome when the ladders cut brokers off.
    Indeterminate,
}

impl DivergenceState {
    /// The text Python stores in `signal_components.retail_div_state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RetailBuyingInstitutionsSelling => "retail_buying_institutions_selling",
            Self::RetailSellingInstitutionsBuying => "retail_selling_institutions_buying",
            Self::BothBuying => "both_buying",
            Self::BothSelling => "both_selling",
            Self::Indeterminate => "indeterminate",
        }
    }
}

/// Net flow of retail houses against foreign-institution houses, with certain bounds (IDR).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RetailDivergence {
    pub day_value: f64,
    pub retail: (f64, f64),
    pub foreign_institutions: (f64, f64),
    pub other: (f64, f64),
    /// (foreign institutions - retail) / day value, as an interval.
    pub gap: (f64, f64),
    pub state: DivergenceState,
}

/// +1 if the whole interval is above `floor`, -1 if wholly below `-floor`, else 0.
fn side_of((lo, hi): (f64, f64), floor: f64) -> i8 {
    if lo > floor {
        1
    } else if hi < -floor {
        -1
    } else {
        0
    }
}

/// `band`: minimum |net| as a fraction of the day value for a cohort to count (0 = any certain sign).
pub fn retail_divergence(
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    day_value: Option<f64>,
    band: f64,
    retail: &BTreeSet<&str>,
    institutions: &BTreeSet<&str>,
) -> Option<RetailDivergence> {
    let dv = day_value.filter(|v| *v > 0.0)?;
    let foreign: BTreeSet<&str> = institutions.difference(retail).copied().collect();
    let groups = group_net_bounds(flows, levels, &foreign, retail)?;
    let (r, f) = (groups.retail, groups.foreign);
    let floor = band * dv;
    let state = match (side_of(r, floor), side_of(f, floor)) {
        (1, -1) => DivergenceState::RetailBuyingInstitutionsSelling,
        (-1, 1) => DivergenceState::RetailSellingInstitutionsBuying,
        (1, 1) => DivergenceState::BothBuying,
        (-1, -1) => DivergenceState::BothSelling,
        _ => DivergenceState::Indeterminate,
    };
    Some(RetailDivergence {
        day_value: dv,
        retail: r,
        foreign_institutions: f,
        other: groups.other,
        gap: ((f.0 - r.1) / dv, (f.1 - r.0) / dv),
        state,
    })
}
