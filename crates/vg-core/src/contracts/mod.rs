//! Data passed into and out of the calculations.

pub mod market;
pub mod signal;

pub use market::{Bar, BrokerFlowInput, BrokerLevelInput, Date, DoneLevelInput, SessionMarketContext, Side};
pub use signal::{Missing, SessionScore};
