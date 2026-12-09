use std::collections::BTreeMap;

use crate::contracts::market::truthy;
use crate::contracts::{Bar, Date};
use crate::params::REF_JUMP;

/// One traded session on adjusted prices. Volume is not adjusted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdjBar {
    pub date: Date,
    pub close: f64,
    pub high: f64,
    pub low: f64,
    pub volume: f64,
    pub value: Option<f64>,
}

/// Traded sessions of `cal` (oldest first) with prices adjusted for corporate actions (A.4): a tier-0 `prev` more than
/// `REF_JUMP` away from the previous close is a reset by factor `prev / previous close`, and older prices are multiplied
/// by the factors of every reset after them. A session with no volume or missing high/low/close is left out.
pub fn adjusted_series(cal: &[Date], bars: &BTreeMap<Date, Bar>) -> Vec<AdjBar> {
    let present: Vec<(Date, &Bar)> = cal.iter().filter_map(|d| bars.get(d).map(|b| (*d, b))).collect();
    // factor[i]: product of the resets after bar i, up to the last bar.
    let mut factor = vec![1.0; present.len()];
    let mut running = 1.0;
    for i in (1..present.len()).rev() {
        factor[i] = running;
        let (pb, b) = (present[i - 1].1, present[i].1);
        if let (0, Some(prev), Some(pclose)) = (b.source_tier, truthy(b.prev), truthy(pb.close)) {
            if prev > 0.0 && pclose > 0.0 && (prev / pclose - 1.0).abs() > REF_JUMP {
                running *= prev / pclose;
            }
        }
    }
    if let Some(f) = factor.first_mut() {
        *f = running;
    }
    present
        .iter()
        .zip(&factor)
        .filter_map(|((date, b), f)| {
            let (close, high, low, volume) = (b.close?, b.high?, b.low?, truthy(b.volume)?);
            Some(AdjBar {
                date: *date,
                close: close * f,
                high: high * f,
                low: low * f,
                volume,
                value: b.value,
            })
        })
        .collect()
}
