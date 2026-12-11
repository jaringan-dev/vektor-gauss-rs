//! Market page (`/market`): five tabs over one session or one series. Each tab has its rules in its own file (pure, unit-tested), with the
//! SQL and the HTML beside them. Descriptive only: nothing on these pages is a forecast or a signal.

pub mod calendar;
pub mod groups;
pub mod indices;
pub mod sectors;
pub mod summary;

use crate::ui::{self, Ctx};
use vg_db::{rows, Source};
use vg_record::load::err;

pub const TABS: [(&str, &str); 5] = [
    ("summary", "Summary"),
    ("sectors", "Sectors"),
    ("indices", "Indices"),
    ("calendar", "Calendar"),
    ("groups", "Groups"),
];

/// The market line of the Summary tab, also shown on Today.
pub(crate) fn headline(src: &mut dyn Source, session: &str) -> Result<String, String> {
    summary::headline(src, session)
}

pub fn tab_of(raw: Option<&str>) -> &'static str {
    TABS.iter().map(|t| t.0).find(|k| Some(*k) == raw).unwrap_or(TABS[0].0)
}

/// The value of `key` in a query string, as sent (codes and numbers only; nothing here needs URL decoding).
pub(crate) fn param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

pub fn view(src: &mut dyn Source, ctx: &Ctx, query: &str) -> Result<String, String> {
    let tab = tab_of(param(query, "tab"));
    let body = match tab {
        "sectors" => sectors::view(src, query)?,
        "indices" => indices::view(src, query)?,
        "calendar" => calendar::view(src, query)?,
        "groups" => groups::view(src, query)?,
        _ => summary::view(src)?,
    };
    let (t, _) = ui::tabs("/market", "", &TABS, Some(tab));
    Ok(ui::page(
        ctx,
        "Market",
        "What happened in the market?",
        &format!("{t}{body}"),
    ))
}

/// Run a query and return its rows as optional texts.
pub(crate) fn q(src: &mut dyn Source, sql: &str) -> Result<Vec<Vec<Option<String>>>, String> {
    src.query(sql).map_err(err)
}

pub(crate) fn text(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

pub(crate) fn num(v: &Option<String>) -> Result<Option<f64>, String> {
    rows::f64_opt(v).map_err(err)
}

/// Fraction of `a` against `b`; None when either is missing or `b` is 0.
pub(crate) fn change(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) if b != 0.0 => Some(a / b - 1.0),
        _ => None,
    }
}

/// A coloured percentage cell from a fraction.
pub(crate) fn pct(v: Option<f64>) -> ui::Cell {
    ui::Cell::pct(v.map(|x| x * 100.0))
}

/// Short rupiah: Rp1.23T, Rp45.6B, Rp7M; signed when `signed`.
pub(crate) fn rp(v: Option<f64>, signed: bool) -> String {
    let Some(v) = v else { return "-".into() };
    let a = v.abs();
    let body = if a >= 1e12 {
        format!("Rp{:.2}T", a / 1e12)
    } else if a >= 1e9 {
        format!("Rp{:.1}B", a / 1e9)
    } else {
        format!("Rp{:.0}M", a / 1e6)
    };
    match (v < 0.0, signed) {
        (true, _) => format!("-{body}"),
        (false, true) => format!("+{body}"),
        _ => body,
    }
}

pub(crate) fn thousands(v: Option<f64>) -> String {
    let Some(v) = v else { return "-".into() };
    let digits = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0.0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_and_params() {
        assert_eq!(rp(Some(1.234e12), true), "+Rp1.23T");
        assert_eq!(rp(Some(-45.61e9), true), "-Rp45.6B");
        assert_eq!(rp(Some(7e6), false), "Rp7M");
        assert_eq!(thousands(Some(1234567.0)), "1,234,567");
        assert_eq!(param("tab=indices&code=LQ45", "code"), Some("LQ45"));
        assert_eq!(param("tab=indices", "code"), None);
        assert_eq!(tab_of(Some("x")), "summary");
    }
}
