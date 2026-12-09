//! Input rows of one ticker-day, as `vg-db` will load them.

/// A calendar date. The field order makes the derived ordering chronological.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }
}

/// `price_bars` of the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SessionMarketContext {
    pub session_date: Date,
    pub day_value: Option<f64>,
}

/// One `broker_flows` row with `board = 'ALL'`.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokerFlowInput {
    pub broker_code: String,
    pub buy_val: Option<f64>,
    pub sell_val: Option<f64>,
    pub net_val: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

/// One `broker_levels` rung.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokerLevelInput {
    pub side: Side,
    pub broker_code: String,
    pub val: Option<f64>,
}

/// One `done_by_price` price level.
#[derive(Clone, Debug, PartialEq)]
pub struct DoneLevelInput {
    pub board: String,
    pub qty: Option<f64>,
    pub buy_aggressor_qty: Option<f64>,
    pub sell_aggressor_qty: Option<f64>,
}

/// One `price_bars` row of the tag layer (`_Bar` in Python). `None` is missing data.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bar {
    pub close: Option<f64>,
    /// IDX reference price; only a tier-0 one counts for corporate-action detection.
    pub prev: Option<f64>,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub volume: Option<f64>,
    pub value: Option<f64>,
    pub fbuy: Option<f64>,
    pub fsell: Option<f64>,
    pub nonreg_value: Option<f64>,
    pub frequency: Option<f64>,
    pub bid_volume: Option<f64>,
    pub offer_volume: Option<f64>,
    pub tradable_shares: Option<f64>,
    pub listed_shares: Option<f64>,
    pub source_tier: i32,
}

/// Python truthiness of a number: missing and 0 are both false.
pub(crate) fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|x| *x != 0.0)
}

impl Bar {
    /// Rupiah per trade.
    pub fn avg_ticket(&self) -> Option<f64> {
        Some(truthy(self.value)? / truthy(self.frequency)?)
    }

    /// Net foreign flow in IDR. PARITY: 0.0 when data is missing, as in Python (design section 5, point 1).
    pub fn nff_idr(&self) -> f64 {
        match (truthy(self.volume), self.fbuy, self.fsell, self.value) {
            (Some(vol), Some(b), Some(s), Some(val)) => (b - s) * (val / vol),
            _ => 0.0,
        }
    }

    /// PARITY: 0.0 when missing.
    pub fn foreign_net_shares(&self) -> f64 {
        match (self.fbuy, self.fsell) {
            (Some(b), Some(s)) => b - s,
            _ => 0.0,
        }
    }
}
