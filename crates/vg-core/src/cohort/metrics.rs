//! Broker-house measures of one ticker-day beyond scoring (`_broker_metrics` in Python): foreign-house net, net-buyer
//! concentration, the participant breakdown, certain foreign bounds and the dominant buyer's inventory trend.
//! Inference only, forward-tested. The rows are as loaded; no board filter is applied here, as in Python.

use std::collections::{BTreeMap, BTreeSet};

use super::bounds::cohort_net_bounds;
use super::brokers::{foreign_bound_cohort, retail_brokers};
use crate::contracts::{BrokerFlowInput, BrokerLevelInput, Date};

/// One `broker_flows` row of the day with everything `_broker_metrics` reads.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokerDayRow {
    pub broker_code: String,
    /// `'F'` or `'D'` as the feed flags the house.
    pub side_flag: Option<char>,
    pub net_val: Option<f64>,
    pub buy_val: Option<f64>,
    pub buy_freq: Option<f64>,
    pub sell_val: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrokerSnap {
    pub foreign_net_d0: Option<f64>,
    pub foreign_net_5d: Option<f64>,
    pub cr3: Option<f64>,
    pub has_d0: bool,
    pub foreign_inst_net: Option<f64>,
    pub dom_retail_net: Option<f64>,
    pub cr1: Option<f64>,
    pub top_buyer: Option<String>,
    pub top_buyer_ticket: Option<f64>,
    pub top_buyer_inv_rising: Option<bool>,
    pub foreign_net_lo: Option<f64>,
    pub foreign_net_hi: Option<f64>,
}

/// `foreign_by_date`: per session in the window, the sum of `net_val` of side-flag `F` houses (0 when none), only
/// for sessions that have broker rows. `cal` is the window, oldest first. `inventory(code)` returns the non-missing
/// `cum_net_val` of that house over the window, oldest first.
pub fn broker_metrics(
    d0: Date,
    cal: &[Date],
    foreign_by_date: &BTreeMap<Date, f64>,
    rows: &[BrokerDayRow],
    levels: &[BrokerLevelInput],
    inventory: impl Fn(&str) -> Vec<f64>,
) -> BrokerSnap {
    let mut snap = BrokerSnap::default();
    if let Some(v) = foreign_by_date.get(&d0) {
        snap.has_d0 = true;
        snap.foreign_net_d0 = Some(*v);
    }
    let tail = &cal[cal.len().saturating_sub(5)..];
    let vals5: Vec<f64> = tail.iter().filter_map(|d| foreign_by_date.get(d).copied()).collect();
    if !vals5.is_empty() {
        snap.foreign_net_5d = Some(vals5.iter().sum());
    }
    if rows.is_empty() {
        return snap;
    }

    let retail = retail_brokers();
    let (mut f_inst, mut d_retail) = (0.0, 0.0);
    // (net, code, avg ticket)
    let mut buyers: Vec<(f64, &str, Option<f64>)> = Vec::new();
    for r in rows {
        let net = r.net_val.unwrap_or(0.0);
        let is_retail = retail.contains(r.broker_code.to_uppercase().as_str());
        if r.side_flag == Some('F') && !is_retail {
            f_inst += net;
        }
        if r.side_flag == Some('D') && is_retail {
            d_retail += net;
        }
        if net > 0.0 {
            let ticket = match (r.buy_val.filter(|v| *v != 0.0), r.buy_freq.filter(|v| *v != 0.0)) {
                (Some(v), Some(q)) => Some(v / q),
                _ => None,
            };
            buyers.push((net, r.broker_code.as_str(), ticket));
        }
    }
    snap.foreign_inst_net = Some(f_inst);
    snap.dom_retail_net = Some(d_retail);
    // Python sorts the tuples descending: by net, then by code.
    buyers.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(a.1)));
    let total_buy: f64 = buyers.iter().map(|b| b.0).sum();
    if total_buy > 0.0 {
        snap.cr3 = Some(buyers.iter().take(3).map(|b| b.0).sum::<f64>() / total_buy);
        snap.cr1 = Some(buyers[0].0 / total_buy);
        snap.top_buyer = Some(buyers[0].1.to_string());
        snap.top_buyer_ticket = buyers[0].2;
    }

    if !levels.is_empty() {
        let seen: BTreeSet<&str> = rows
            .iter()
            .map(|r| r.broker_code.as_str())
            .chain(levels.iter().map(|l| l.broker_code.as_str()))
            .collect();
        let flows: Vec<BrokerFlowInput> = rows
            .iter()
            .map(|r| BrokerFlowInput {
                broker_code: r.broker_code.clone(),
                buy_val: r.buy_val,
                sell_val: r.sell_val,
                net_val: r.net_val,
            })
            .collect();
        if let Some(b) = cohort_net_bounds(&flows, levels, &foreign_bound_cohort(d0, &seen)) {
            snap.foreign_net_lo = Some(b.lo);
            snap.foreign_net_hi = Some(b.hi);
        }
    }

    if let Some(top) = &snap.top_buyer {
        let cums = inventory(top);
        if cums.len() >= 2 {
            snap.top_buyer_inv_rising = Some(cums[cums.len() - 1] > cums[0]);
        }
    }
    snap
}
