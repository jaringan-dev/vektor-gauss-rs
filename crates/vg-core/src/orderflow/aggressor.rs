//! Aggressor ratio (`vg/engine/scoring.py`). Descriptive only; not validated.

use crate::contracts::DoneLevelInput;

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
