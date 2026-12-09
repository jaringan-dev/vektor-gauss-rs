use super::tick::{ceil_to_tick, floor_to_tick};

/// Average buy price of the top-3 gross buyers: sum of value over sum of (value / average price), which does not
/// depend on the unit of `vol` (D.3). `levels` are `(val, avg_price)` of ranks 1..3; `None` unless all three are
/// usable (positive value and price).
pub fn cost3(levels: &[(Option<f64>, Option<f64>)]) -> Option<f64> {
    if levels.len() < 3 {
        return None;
    }
    let (mut val, mut qty) = (0.0, 0.0);
    for &(v, p) in &levels[..3] {
        let (v, p) = (v.filter(|x| *x > 0.0)?, p.filter(|x| *x > 0.0)?);
        val += v;
        qty += v / p;
    }
    Some(val / qty)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntryZone {
    pub lower: f64,
    pub upper: f64,
    pub mid: f64,
    pub stop: f64,
    /// Risk per share: `mid - stop`.
    pub r: f64,
    pub target_1r: f64,
    pub target_2r: f64,
}

/// D.3. The zone is the span of `cost3` and `ema20` when they are closer than one ATR, else `ema20` up to half an ATR
/// above. The lower edge rounds down and the upper edge up to the price fraction; `stop` is one ATR under the lower edge.
pub fn entry_zone(cost3: Option<f64>, ema20: f64, atr14_ta: f64) -> EntryZone {
    let (lo, hi) = match cost3 {
        Some(c) if (c - ema20).abs() < atr14_ta => (c.min(ema20), c.max(ema20)),
        _ => (ema20, ema20 + 0.5 * atr14_ta),
    };
    let (lower, upper) = (floor_to_tick(lo), ceil_to_tick(hi));
    let mid = (lower + upper) / 2.0;
    let stop = floor_to_tick(lower - atr14_ta);
    let r = mid - stop;
    EntryZone {
        lower,
        upper,
        mid,
        stop,
        r,
        target_1r: mid + r,
        target_2r: mid + 2.0 * r,
    }
}
