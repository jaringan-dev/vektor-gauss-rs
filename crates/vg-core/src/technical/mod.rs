//! Technical layer (`V2-ALGORITHMS.md` section C). It never reads the flow layer; only `setup/` combines them.
//! Parameters are PROPOSALS, not frozen: they are fixed after the frequency count (F.4 step 2).

mod indicators;
mod regime;
mod series;

pub use indicators::{compute_indicators, compute_indicators_with, Indicators, TechParams, Trend as PriceTrend};
pub use regime::{is_liquid, regime, Regime};
pub use series::{adjusted_series, AdjBar};

/// Parameters of section C. One place, so freezing them means hashing this.
pub mod params {
    pub const EMA_FAST: usize = 20;
    pub const EMA_SLOW: usize = 50;
    pub const ATR_PERIOD: usize = 14;
    pub const ATR_MIN_TR: usize = 10;
    pub const BBW_PERIOD: usize = 20;
    pub const SQUEEZE_LOOKBACK: usize = 60;
    pub const SQUEEZE_PERCENTILE: f64 = 0.10;
    pub const SQUEEZE_RECENT_DAYS: usize = 5;
    pub const BREAKOUT_LOOKBACK: usize = 20;
    pub const OVEREXTENDED_ATR: f64 = 3.0;
    pub const VOLUME_WINDOW: usize = 20;
    /// An EMA needs this many sessions of history per period (3N).
    pub const EMA_HISTORY_FACTOR: usize = 3;
    /// A liquid day: traded value of the day in IDR (A.5).
    pub const LIQUID_VALUE_IDR: f64 = 5_000_000_000.0;
}
