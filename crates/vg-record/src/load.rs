//! Loading one session from a database through `vg_db::Source` (the same queries as production loading, plus the session's flow and buyer ladders).
//! Shared by the recorder (`vg-record record`) and the web pages.

use vg_core::Date;
use vg_db::{queries, rows, Source};

use crate::compute::{Inputs, HISTORY_CAP};
use crate::export::fmt;
use crate::gate::Counts;

pub fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn one(src: &mut dyn Source, sql: &str) -> Result<String, String> {
    let r = src.query(sql).map_err(err)?;
    r.first()
        .and_then(|r| r.first().cloned().flatten())
        .ok_or_else(|| format!("no row: {sql}"))
}

pub fn count(src: &mut dyn Source, sql: &str) -> Result<usize, String> {
    one(src, sql)?.parse().map_err(|_| format!("not a number: {sql}"))
}

/// Inputs from the database, with the same queries as production loading (`vg_db::queries`) plus the flow and buyer ladders of the session.
pub fn load_inputs(src: &mut dyn Source, session: Date) -> Result<(Inputs, Counts), String> {
    let lit = format!("DATE '{}'", fmt(session));
    let mut cal: Vec<Date> = src
        .query(&queries::calendar(session, HISTORY_CAP))
        .map_err(err)?
        .iter()
        .map(|r| rows::date(&r[0]))
        .collect::<Result<_, _>>()
        .map_err(err)?;
    cal.reverse();
    let in_calendar = cal.last() == Some(&session);
    let prev = if cal.len() >= 2 { Some(cal[cal.len() - 2]) } else { None };
    let mut inp = Inputs {
        session: Some(session),
        cal: cal.clone(),
        ..Inputs::default()
    };
    for r in src.query(&queries::bars(&cal)).map_err(err)? {
        inp.bars
            .entry(rows::text(&r[0]).map_err(err)?)
            .or_default()
            .insert(rows::date(&r[1]).map_err(err)?, rows::bar(&r[2..17]).map_err(err)?);
    }
    for r in src
        .query(&format!(
            "SELECT ticker, bpi3::float8, bpi_overlap3::float8 FROM signal_components WHERE session_date = {lit} AND bpi3 IS NOT NULL"
        ))
        .map_err(err)?
    {
        if let (Some(b), Some(o)) = (rows::f64_opt(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?) {
            inp.flow.insert(rows::text(&r[0]).map_err(err)?, (b, o as usize));
        }
    }
    for r in src
        .query(&format!(
            "SELECT ticker, val::float8, avg_price::float8 FROM broker_levels WHERE session_date = {lit} AND side = 'B' AND rank <= 3 ORDER BY ticker, rank"
        ))
        .map_err(err)?
    {
        inp.buyers.entry(rows::text(&r[0]).map_err(err)?).or_default().push((rows::f64_opt(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?));
    }
    let pl = prev.map_or("NULL".to_string(), |d| format!("DATE '{}'", fmt(d)));
    let c = Counts {
        in_calendar,
        bars: count(src, &format!("SELECT count(*) FROM price_bars WHERE session_date = {lit}"))?,
        bars_prev: count(src, &format!("SELECT count(*) FROM price_bars WHERE session_date = {pl}"))?,
        flow: count(src, &format!("SELECT count(*) FROM signal_components WHERE session_date = {lit} AND bpi3 IS NOT NULL"))?,
        flow_prev: count(src, &format!("SELECT count(*) FROM signal_components WHERE session_date = {pl} AND bpi3 IS NOT NULL"))?,
        buyers: count(src, &format!("SELECT count(DISTINCT ticker) FROM broker_levels WHERE session_date = {lit} AND side = 'B' AND rank <= 3"))?,
        buyers_prev: count(src, &format!("SELECT count(DISTINCT ticker) FROM broker_levels WHERE session_date = {pl} AND side = 'B' AND rank <= 3"))?,
    };
    Ok((inp, c))
}
