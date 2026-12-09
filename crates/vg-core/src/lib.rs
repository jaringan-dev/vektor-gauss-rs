//! Pure calculations of Vektor Gauss: no database, no network.
//!
//! Ported from `vektor-gauss-idx@1f8c4c8` (`vg/broker_bounds.py`, `vg/engine/scoring.py`, the broker lists of
//! `vg/sources/vektorgauss.py`). Python stays the production code. A difference in results is a bug here until
//! shown otherwise.
//!
//! Missing data is `None`. One exception is kept on purpose for parity: see [`scoring::aggressor_ratio`].

pub mod bounds;
pub mod brokers;
pub mod scoring;
pub mod session;

pub use bounds::{cohort_net_bounds, group_net_bounds, roundtrip_floor, Bounds, GroupBounds};
pub use brokers::{foreign_bound_cohort, foreign_institutions, Date};
pub use scoring::{
    aggressor_ratio, bandar_power, net_buyer_concentration, retail_divergence, AggressorRatio, BandarPower,
    DivergenceState, NetBuyerConcentration, RetailDivergence,
};
pub use session::{
    evaluate_session, BrokerFlowInput, BrokerLevelInput, DoneLevelInput, Missing, SessionMarketContext, SessionScore,
    Side,
};
