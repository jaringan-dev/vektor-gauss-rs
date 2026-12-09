use super::indicators::ema;
use super::params::{EMA_SLOW, LIQUID_VALUE_IDR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    Bull,
    Bear,
    Neutral,
}

/// Market regime (G5) from the composite index closes (oldest first) and the share of liquid stocks whose close is
/// above their own EMA50. `None` with fewer than 150 index sessions or no liquid stock.
/// `Bull`: index above its EMA50 and more than half the liquid stocks above theirs. `Bear`: below and fewer than half.
pub fn regime(index_closes: &[f64], share_liquid_above_ema50: Option<f64>) -> Option<Regime> {
    let e = ema(index_closes, EMA_SLOW)?;
    let share = share_liquid_above_ema50?;
    let last = *index_closes.last()?;
    Some(if last > e && share > 0.5 {
        Regime::Bull
    } else if last < e && share < 0.5 {
        Regime::Bear
    } else {
        Regime::Neutral
    })
}

/// A liquid day (A.5).
pub fn is_liquid(value: Option<f64>) -> bool {
    value.is_some_and(|v| v >= LIQUID_VALUE_IDR)
}
