//! Broker groups and what their net flow can be.

pub mod bounds;
pub mod brokers;
pub mod divergence;

pub use bounds::{cohort_net_bounds, group_net_bounds, roundtrip_floor, Bounds, GroupBounds};
pub use brokers::{foreign_bound_cohort, foreign_institutions, retail_brokers};
pub use divergence::{retail_divergence, DivergenceState, RetailDivergence};
