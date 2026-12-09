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
