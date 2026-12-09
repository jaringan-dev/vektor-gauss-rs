//! Text cells to typed values.

use vg_core::{Bar, Date};

use crate::DbError;

pub type Cell = Option<String>;

fn bad(what: &str, v: &str) -> DbError {
    DbError::Parse(format!("{what}: {v:?}"))
}

pub fn date(c: &Cell) -> Result<Date, DbError> {
    let s = c.as_deref().ok_or_else(|| bad("date", "NULL"))?;
    let mut it = s.get(..10).unwrap_or(s).split('-');
    let (y, m, d) = (it.next(), it.next(), it.next());
    match (
        y.and_then(|v| v.parse().ok()),
        m.and_then(|v| v.parse().ok()),
        d.and_then(|v| v.parse().ok()),
    ) {
        (Some(y), Some(m), Some(d)) => Ok(Date::new(y, m, d)),
        _ => Err(bad("date", s)),
    }
}

pub fn text(c: &Cell) -> Result<String, DbError> {
    c.clone().ok_or_else(|| bad("text", "NULL"))
}

pub fn f64_opt(c: &Cell) -> Result<Option<f64>, DbError> {
    match c {
        None => Ok(None),
        Some(s) => s.trim().parse().map(Some).map_err(|_| bad("number", s)),
    }
}

pub fn f64_req(c: &Cell) -> Result<f64, DbError> {
    f64_opt(c)?.ok_or_else(|| bad("number", "NULL"))
}

pub fn i64_req(c: &Cell) -> Result<i64, DbError> {
    let s = c.as_deref().ok_or_else(|| bad("integer", "NULL"))?;
    s.trim().parse().map_err(|_| bad("integer", s))
}

/// Postgres text booleans; NULL is false, as Python's truthiness has it.
pub fn bool_false_if_null(c: &Cell) -> bool {
    matches!(c.as_deref(), Some("t") | Some("true"))
}

/// Columns: close, prev, high, low, volume, value, foreign_buy_vol, foreign_sell_vol, nonreg_value, frequency,
/// bid_volume, offer_volume, tradable_shares, listed_shares, source_tier (a missing tier is 0, as in Python).
pub fn bar(cells: &[Cell]) -> Result<Bar, DbError> {
    let f = |i: usize| f64_opt(&cells[i]);
    Ok(Bar {
        close: f(0)?,
        prev: f(1)?,
        high: f(2)?,
        low: f(3)?,
        volume: f(4)?,
        value: f(5)?,
        fbuy: f(6)?,
        fsell: f(7)?,
        nonreg_value: f(8)?,
        frequency: f(9)?,
        bid_volume: f(10)?,
        offer_volume: f(11)?,
        tradable_shares: f(12)?,
        listed_shares: f(13)?,
        source_tier: f64_opt(&cells[14])?.map_or(0, |v| v as i32),
    })
}
