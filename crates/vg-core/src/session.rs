//! One ticker-day from loaded rows to components and tags: the body of `compute_day`'s per-ticker loop in Python, with
//! no database. `vg-db` builds [`TickerInputs`]; nothing here reads data or the clock.

use std::collections::BTreeMap;

use crate::cohort::{broker_metrics, BrokerDayRow};
use crate::components::{compute_components, Components};
use crate::contracts::{Bar, BrokerFlowInput, BrokerLevelInput, Date, DoneLevelInput, SessionMarketContext};
use crate::disclosure::{direction2_from_rows, direction_v1, FilingRow};
use crate::evaluate_session;
use crate::ownership::{ksei2_from_rows, ksei_metrics, KseiRow};
use crate::tags::classify;

/// Tags whose forward clock starts at `V2_TAGS_SINCE`; a session before it must not emit them.
pub const V2_TAGS: [&str; 13] = [
    "KSEI2-INST-AKUM",
    "KSEI2-RITEL-EXIT",
    "KSEI2-KONFIRM",
    "KSEI2-DIVERGEN",
    "FOREIGN-INST2",
    "DOM-RETAIL2",
    "BROKER2-DOMISILI-KONFIRM",
    "BROKER2-DOMISILI-DIVERGEN",
    "FLOAT2-ASING-PADAT",
    "INSIDER2-AKUM",
    "INSIDER2-DIST",
    "SUBSTANTIAL2-AKUM",
    "SUBSTANTIAL2-DIST",
];
pub const V2_TAGS_SINCE: Date = Date::new(2026, 11, 9);

/// Everything the per-ticker computation reads. Rows are as `vg-db` loaded them for one ticker and one session.
pub struct TickerInputs<'a> {
    pub ticker: &'a str,
    /// Trading days, oldest first, ending on the session (at most 26).
    pub cal: &'a [Date],
    pub bars: &'a BTreeMap<Date, Bar>,
    pub ihsg: &'a BTreeMap<Date, f64>,
    pub share_change_in_window: bool,
    /// Newest month-end first, at most 4: v1 as stored, v2 only those available at the time.
    pub ksei_v1: &'a [KseiRow],
    pub ksei_v2: &'a [KseiRow],
    /// The usable real free float in shares, `None` if there is none.
    pub free_float: Option<f64>,
    pub disclosure_5d: i64,
    pub disclosure_20d: i64,
    pub filings: &'a [FilingRow],
    /// Sum of `net_val` of side-flag `F` houses per session that has broker rows.
    pub foreign_by_date: &'a BTreeMap<Date, f64>,
    pub broker_rows: &'a [BrokerDayRow],
    /// Rows with `board = 'ALL'`, the input of scoring.
    pub flows_all: &'a [BrokerFlowInput],
    pub levels: &'a [BrokerLevelInput],
    pub done: &'a [DoneLevelInput],
    /// Non-missing `cum_net_val` of a house over the window, oldest first.
    pub inventory: &'a dyn Fn(&str) -> Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TickerResult {
    pub components: Components,
    pub tags: Vec<&'static str>,
}

/// `None` when the ticker did not trade on the session.
pub fn evaluate_ticker(inp: &TickerInputs<'_>) -> Option<TickerResult> {
    let d0 = *inp.cal.last()?;
    let mut c = compute_components(inp.ticker, inp.cal, inp.bars, inp.ihsg, inp.share_change_in_window)?;

    c.apply_ksei(&ksei_metrics(inp.ksei_v1), ksei2_from_rows(inp.ksei_v2));
    if let (Some(ff), Some(net)) = (inp.free_float, c.foreign_net_shares_5d) {
        c.foreign_float2_5d = Some(net / ff);
    }
    c.disclosure_5d = Some(inp.disclosure_5d);
    c.disclosure_20d = Some(inp.disclosure_20d);

    let snap = broker_metrics(
        d0,
        inp.cal,
        inp.foreign_by_date,
        inp.broker_rows,
        inp.levels,
        inp.inventory,
    );
    c.apply_broker(&snap);
    if snap.has_d0 {
        // Scoring reads the same broker rows; tickers the feed did not cover today are skipped.
        let market = SessionMarketContext {
            session_date: d0,
            day_value: inp.bars.get(&d0).and_then(|b| b.value),
        };
        c.apply_scoring(&evaluate_session(market, inp.flows_all, inp.levels, inp.done));
    }
    c.apply_direction_v1(direction_v1(inp.filings).remove(inp.ticker).unwrap_or_default());
    c.apply_direction2(direction2_from_rows(inp.filings).remove(inp.ticker).unwrap_or_default());

    let mut tags = classify(&mut c);
    if d0 < V2_TAGS_SINCE {
        tags.retain(|t| !V2_TAGS.contains(t));
    }
    Some(TickerResult { components: c, tags })
}
