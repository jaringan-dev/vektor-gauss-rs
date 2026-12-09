//! One ticker-day: the inputs and [`evaluate_session`] (`score_ticker` in Python, without the database).
//! Stage 1 covers scoring only; tags come later as a separate function.

use std::collections::BTreeSet;

use crate::brokers::{foreign_bound_cohort, retail_brokers, Date};
use crate::scoring::{
    aggressor_ratio, bandar_power, net_buyer_concentration, retail_divergence, AggressorRatio, BandarPower,
    NetBuyerConcentration, RetailDivergence,
};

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

/// Why a measure is not available. The texts are the Python ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub net_buyers: Option<&'static str>,
    pub bandar: Option<&'static str>,
    pub aggressor: Option<&'static str>,
    pub divergence: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionScore {
    pub bandar: Option<BandarPower>,
    pub net_buyers: Option<NetBuyerConcentration>,
    pub aggressor: Option<AggressorRatio>,
    pub divergence: Option<RetailDivergence>,
    pub missing: Missing,
}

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
