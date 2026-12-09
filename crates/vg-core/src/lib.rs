//! Pure calculations of Vektor Gauss: no database, no network.
//!
//! Ported from `vektor-gauss-idx@1f8c4c8` (`vg/broker_bounds.py`, `vg/engine/scoring.py`, the broker lists of
//! `vg/sources/vektorgauss.py`). Python stays the production code. A difference in results is a bug here until
//! shown otherwise.
//!
//! Missing data is `None`. One exception is kept on purpose for parity: see [`orderflow::aggressor_ratio`].
//!
//! [`evaluate_session`] is `score_ticker` in Python, without the database. Stage 1 covers scoring only; tags come
//! later as a separate function.

pub mod anomaly;
pub mod cohort;
pub mod components;
pub mod concentration;
pub mod contracts;
pub mod disclosure;
pub mod orderflow;
pub mod ownership;
pub mod params;
pub mod session;
pub mod setup;
pub mod tags;
pub mod technical;

use std::collections::BTreeSet;

pub use anomaly::is_wash;
use cohort::retail_brokers;
pub use cohort::{broker_metrics, BrokerDayRow, BrokerSnap};
pub use cohort::{
    cohort_net_bounds, foreign_bound_cohort, foreign_institutions, group_net_bounds, retail_divergence,
    roundtrip_floor, Bounds, DivergenceState, GroupBounds, RetailDivergence,
};
pub use components::{compute_components, Components, Trend};
pub use concentration::{bandar_power, net_buyer_concentration, BandarPower, NetBuyerConcentration};
pub use contracts::{
    Bar, BrokerFlowInput, BrokerLevelInput, Date, DoneLevelInput, Missing, SessionMarketContext, SessionScore, Side,
};
pub use disclosure::{direction2_from_rows, direction_v1, non_market_reason, row_direction, DirectionFlags, FilingRow};
pub use orderflow::{aggressor_ratio, AggressorRatio};
pub use ownership::{ksei2_from_rows, ksei_metrics, ksei_shares, KseiDetail, KseiRow, KseiShares, KseiSnap};
pub use session::{evaluate_ticker, TickerInputs, TickerResult, V2_TAGS, V2_TAGS_SINCE};
pub use tags::classify;

/// Computes every measure the rows of one ticker-day support.
pub fn evaluate_session(
    market: SessionMarketContext,
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    done: &[DoneLevelInput],
) -> SessionScore {
    let mut out = SessionScore {
        net_buyers: net_buyer_concentration(flows.iter().map(|f| f.net_val)),
        ..SessionScore::default()
    };
    if out.net_buyers.is_none() {
        out.missing.net_buyers = Some("no broker_flows rows with net buying for the day");
    }

    match market.day_value.filter(|v| *v > 0.0) {
        None => {
            let why = Some("no price_bars.value for the day");
            (out.missing.bandar, out.missing.divergence) = (why, why);
        }
        Some(_) if levels.is_empty() => {
            let why = Some("no broker_levels ladder for the day");
            (out.missing.bandar, out.missing.divergence) = (why, why);
        }
        Some(day_value) => {
            let side = |want: Side| -> Vec<(&str, Option<f64>)> {
                levels
                    .iter()
                    .filter(|l| l.side == want)
                    .map(|l| (l.broker_code.as_str(), l.val))
                    .collect()
            };
            out.bandar = bandar_power(&side(Side::Buy), &side(Side::Sell), Some(day_value));
            if out.bandar.is_none() {
                out.missing.bandar = Some("ladder incomplete or inconsistent with price_bars.value");
            }
            let seen: BTreeSet<&str> = flows
                .iter()
                .map(|f| f.broker_code.as_str())
                .chain(levels.iter().map(|l| l.broker_code.as_str()))
                .collect();
            let retail = retail_brokers();
            let institutions: BTreeSet<&str> = foreign_bound_cohort(market.session_date, &seen)
                .difference(&retail)
                .copied()
                .collect();
            out.divergence = retail_divergence(flows, levels, Some(day_value), 0.0, &retail, &institutions);
            if out.divergence.is_none() {
                out.missing.divergence = Some("no certain bounds available");
            }
        }
    }

    out.aggressor = aggressor_ratio(done, &["RG"]);
    if out.aggressor.is_none() {
        out.missing.aggressor = Some("no regular-board done_by_price rows (harvested on demand only)");
    }
    out
}
