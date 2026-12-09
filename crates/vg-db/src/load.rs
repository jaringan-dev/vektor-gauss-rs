use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use vg_core::{
    evaluate_ticker, Bar, BrokerDayRow, BrokerFlowInput, BrokerLevelInput, Date, DoneLevelInput, FilingRow, KseiDetail,
    KseiRow, Side, TickerInputs, TickerResult,
};

use crate::rows::{self, Cell};
use crate::{queries, DbError, Source};

/// Trading days of history per ticker (`_LOOKBACK_TD` in Python).
pub const LOOKBACK_TD: usize = 26;

/// Everything loaded for one session, grouped by ticker.
#[derive(Default)]
pub struct SessionData {
    pub session: Option<Date>,
    pub cal: Vec<Date>,
    bars: BTreeMap<String, BTreeMap<Date, Bar>>,
    ihsg: BTreeMap<Date, f64>,
    share_change: BTreeSet<String>,
    ksei_v1: BTreeMap<String, Vec<KseiRow>>,
    ksei_v2: BTreeMap<String, Vec<KseiRow>>,
    free_float: BTreeMap<String, f64>,
    disclosure: BTreeMap<String, (i64, i64)>,
    filings: BTreeMap<String, Vec<FilingRow>>,
    foreign_by_date: BTreeMap<String, BTreeMap<Date, f64>>,
    broker_rows: BTreeMap<String, Vec<BrokerDayRow>>,
    flows_all: BTreeMap<String, Vec<BrokerFlowInput>>,
    levels: BTreeMap<String, Vec<BrokerLevelInput>>,
    done: BTreeMap<String, Vec<DoneLevelInput>>,
    inventory: BTreeMap<(String, String), Vec<f64>>,
}

fn pyfloat(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// `_ksei_shares`' try block: `detail["local"]["TOTAL"]`, `detail["foreign"]["TOTAL"]` and `local.get("ID", 0.0)` as
/// floats. Any missing key or non-number gives `None`, where Python falls back to the three aggregate columns.
fn ksei_detail(json: &Cell) -> Option<KseiDetail> {
    let v: Value = serde_json::from_str(json.as_deref()?).ok()?;
    let (loc, fgn) = (v.get("local")?, v.get("foreign")?);
    Some(KseiDetail {
        local_total: pyfloat(loc.get("TOTAL")?)?,
        foreign_total: pyfloat(fgn.get("TOTAL")?)?,
        local_id: match loc.get("ID") {
            None => 0.0,
            Some(id) => pyfloat(id)?,
        },
    })
}

fn ksei_rows(rows: &[Vec<Cell>]) -> Result<BTreeMap<String, Vec<KseiRow>>, DbError> {
    let mut out: BTreeMap<String, Vec<KseiRow>> = BTreeMap::new();
    for r in rows {
        out.entry(rows::text(&r[0])?).or_default().push(KseiRow {
            detail: ksei_detail(&r[2]),
            local_individual: rows::f64_opt(&r[3])?,
            local_institution: rows::f64_opt(&r[4])?,
            foreign_total: rows::f64_opt(&r[5])?,
            scripless_pct: rows::f64_opt(&r[6])?,
        });
    }
    Ok(out)
}

/// Loads one session: about 16 statements, none per ticker.
pub fn load_session(src: &mut dyn Source, session: Date) -> Result<SessionData, DbError> {
    let mut d = SessionData {
        session: Some(session),
        ..SessionData::default()
    };

    let mut cal: Vec<Date> = src
        .query(&queries::calendar(session, LOOKBACK_TD))?
        .iter()
        .map(|r| rows::date(&r[0]))
        .collect::<Result<_, _>>()?;
    cal.reverse();
    if cal.last() != Some(&session) {
        return Err(DbError::NotATradingDay(session));
    }
    let (first, lo5, lo20) = (
        cal[0],
        cal[cal.len().saturating_sub(5)],
        cal[cal.len().saturating_sub(20)],
    );
    // Python: `cal[-5] if len(cal) >= 5 else cal[0]`; with fewer days saturating_sub gives index 0 as well.
    d.cal = cal;

    for r in src.query(&queries::bars(&d.cal))? {
        d.bars
            .entry(rows::text(&r[0])?)
            .or_default()
            .insert(rows::date(&r[1])?, rows::bar(&r[2..17])?);
    }
    for r in src.query(&queries::ihsg(&d.cal))? {
        d.ihsg.insert(rows::date(&r[0])?, rows::f64_req(&r[1])?);
    }
    for r in src.query(&queries::share_changes(first, session))? {
        d.share_change.insert(rows::text(&r[0])?);
    }
    d.ksei_v1 = ksei_rows(&src.query(&queries::ownership_v1(session))?)?;
    d.ksei_v2 = ksei_rows(&src.query(&queries::ownership_v2(session))?)?;
    for r in src.query(&queries::free_float(session))? {
        d.free_float.insert(rows::text(&r[0])?, rows::f64_req(&r[1])?);
    }
    for r in src.query(&queries::disclosure_counts(lo5, lo20, session))? {
        d.disclosure
            .insert(rows::text(&r[0])?, (rows::i64_req(&r[1])?, rows::i64_req(&r[2])?));
    }
    for r in src.query(&queries::filings(session))? {
        let ticker = rows::text(&r[0])?;
        d.filings.entry(ticker.clone()).or_default().push(FilingRow {
            ticker,
            is_insider: rows::bool_false_if_null(&r[1]),
            direction: r[2].clone(),
            shares_before: rows::f64_opt(&r[3])?,
            shares_after: rows::f64_opt(&r[4])?,
            purpose: r[5].clone(),
            transaction_type: r[6].clone(),
        });
    }
    for r in src.query(&queries::foreign_by_date(&d.cal))? {
        d.foreign_by_date
            .entry(rows::text(&r[0])?)
            .or_default()
            .insert(rows::date(&r[1])?, rows::f64_req(&r[2])?);
    }
    for r in src.query(&queries::broker_flows(session))? {
        let ticker = rows::text(&r[0])?;
        let code = rows::text(&r[1])?;
        let (net, buy, freq, sell) = (
            rows::f64_opt(&r[3])?,
            rows::f64_opt(&r[4])?,
            rows::f64_opt(&r[5])?,
            rows::f64_opt(&r[6])?,
        );
        if r[7].as_deref() == Some("ALL") {
            d.flows_all.entry(ticker.clone()).or_default().push(BrokerFlowInput {
                broker_code: code.clone(),
                buy_val: buy,
                sell_val: sell,
                net_val: net,
            });
        }
        d.broker_rows.entry(ticker).or_default().push(BrokerDayRow {
            broker_code: code,
            side_flag: r[2].as_deref().and_then(|s| s.chars().next()),
            net_val: net,
            buy_val: buy,
            buy_freq: freq,
            sell_val: sell,
        });
    }
    for r in src.query(&queries::broker_levels(session))? {
        d.levels.entry(rows::text(&r[0])?).or_default().push(BrokerLevelInput {
            side: if r[1].as_deref() == Some("B") {
                Side::Buy
            } else {
                Side::Sell
            },
            broker_code: rows::text(&r[2])?,
            val: rows::f64_opt(&r[3])?,
        });
    }
    for r in src.query(&queries::broker_inventory(&d.cal))? {
        d.inventory
            .entry((rows::text(&r[0])?, rows::text(&r[1])?))
            .or_default()
            .push(rows::f64_req(&r[3])?);
    }
    for r in src.query(&queries::done_by_price(session))? {
        d.done.entry(rows::text(&r[0])?).or_default().push(DoneLevelInput {
            board: rows::text(&r[1])?,
            qty: rows::f64_opt(&r[2])?,
            buy_aggressor_qty: rows::f64_opt(&r[3])?,
            sell_aggressor_qty: rows::f64_opt(&r[4])?,
        });
    }
    Ok(d)
}

impl SessionData {
    /// Tickers with a price bar on the session, in order (`_tickers_on`).
    pub fn tickers(&self) -> Vec<&str> {
        let s = self.session;
        self.bars
            .iter()
            .filter(|(_, b)| s.is_some_and(|s| b.contains_key(&s)))
            .map(|(t, _)| t.as_str())
            .collect()
    }

    /// Components and tags of one ticker; `None` if it did not trade.
    pub fn evaluate(&self, ticker: &str) -> Option<TickerResult> {
        let empty_bars = BTreeMap::new();
        let empty_f = BTreeMap::new();
        let (disc5, disc20) = self.disclosure.get(ticker).copied().unwrap_or((0, 0));
        let inv = |code: &str| {
            self.inventory
                .get(&(ticker.to_string(), code.to_string()))
                .cloned()
                .unwrap_or_default()
        };
        evaluate_ticker(&TickerInputs {
            ticker,
            cal: &self.cal,
            bars: self.bars.get(ticker).unwrap_or(&empty_bars),
            ihsg: &self.ihsg,
            share_change_in_window: self.share_change.contains(ticker),
            ksei_v1: self.ksei_v1.get(ticker).map_or(&[], Vec::as_slice),
            ksei_v2: self.ksei_v2.get(ticker).map_or(&[], Vec::as_slice),
            free_float: self.free_float.get(ticker).copied(),
            disclosure_5d: disc5,
            disclosure_20d: disc20,
            filings: self.filings.get(ticker).map_or(&[], Vec::as_slice),
            foreign_by_date: self.foreign_by_date.get(ticker).unwrap_or(&empty_f),
            broker_rows: self.broker_rows.get(ticker).map_or(&[], Vec::as_slice),
            flows_all: self.flows_all.get(ticker).map_or(&[], Vec::as_slice),
            levels: self.levels.get(ticker).map_or(&[], Vec::as_slice),
            done: self.done.get(ticker).map_or(&[], Vec::as_slice),
            inventory: &inv,
        })
    }

    /// Every ticker of the session, in order.
    pub fn evaluate_all(&self) -> Vec<(String, TickerResult)> {
        self.tickers()
            .into_iter()
            .filter_map(|t| self.evaluate(t).map(|r| (t.to_string(), r)))
            .collect()
    }
}
