//! Direction of today's ownership filings (`vg/disclosure_rules.py`, `direction2_from_rows` in Python).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::Regex;

/// Which sides fired for one ticker today. Defaults are false (Python leaves them `None`, which `_classify` reads as false).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirectionFlags {
    pub insider_akum: bool,
    pub insider_dist: bool,
    pub substantial_akum: bool,
    pub substantial_dist: bool,
}

const RULES: [(&str, &str); 5] = [
    (
        "repo / financing",
        r"\brepo\b|reverse repo|repurchase|gadai|jaminan|pinjam(an)? saham|margin call",
    ),
    ("pledge executed", r"eksekusi"),
    ("gift / inheritance", r"hibah|warisan|waris\b"),
    (
        "internal group transfer",
        r"restrukturisasi|penyederhanaan struktur|kelompok usaha|reorganisasi|internal grup|inbreng",
    ),
    ("options exercised", r"\bm?esop\b|exercise|pelaksanaan"),
];

fn compiled() -> &'static Vec<(&'static str, Regex)> {
    static CELL: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    CELL.get_or_init(|| {
        RULES
            .iter()
            .map(|(name, pat)| (*name, Regex::new(pat).expect("static pattern")))
            .collect()
    })
}

/// A short reason when the row is not a market buy or sell.
pub fn non_market_reason(purpose: Option<&str>, transaction_type: Option<&str>) -> Option<&'static str> {
    let text = format!("{} | {}", purpose.unwrap_or(""), transaction_type.unwrap_or("")).to_lowercase();
    compiled()
        .iter()
        .find(|(_, re)| re.is_match(&text))
        .map(|(name, _)| *name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Akum,
    Dist,
}

/// The parsed transaction direction first, the header's before/after as fallback.
pub fn row_direction(direction: Option<&str>, before: Option<f64>, after: Option<f64>) -> Option<Side> {
    match direction {
        Some("buy") => return Some(Side::Akum),
        Some("sell") => return Some(Side::Dist),
        _ => {}
    }
    match (before, after) {
        (Some(b), Some(a)) if a > b => Some(Side::Akum),
        (Some(b), Some(a)) if a < b => Some(Side::Dist),
        _ => None,
    }
}

/// One `disclosure_holdings` row of the session.
#[derive(Clone, Debug, PartialEq)]
pub struct FilingRow {
    pub ticker: String,
    pub is_insider: bool,
    pub direction: Option<String>,
    pub shares_before: Option<f64>,
    pub shares_after: Option<f64>,
    pub purpose: Option<String>,
    pub transaction_type: Option<String>,
}

/// v2: rows that are not a market buy or sell are skipped. Result for the `insider2_*` / `substantial2_*` fields
/// (stored in the `insider_*` / `substantial_*` slots of [`DirectionFlags`]).
pub fn direction2_from_rows(rows: &[FilingRow]) -> BTreeMap<String, DirectionFlags> {
    let mut out: BTreeMap<String, DirectionFlags> = BTreeMap::new();
    for r in rows {
        if non_market_reason(r.purpose.as_deref(), r.transaction_type.as_deref()).is_some() {
            continue;
        }
        let Some(side) = row_direction(r.direction.as_deref(), r.shares_before, r.shares_after) else {
            continue;
        };
        let f = out.entry(r.ticker.clone()).or_default();
        match (r.is_insider, side) {
            (true, Side::Akum) => f.insider_akum = true,
            (true, Side::Dist) => f.insider_dist = true,
            (false, Side::Akum) => f.substantial_akum = true,
            (false, Side::Dist) => f.substantial_dist = true,
        }
    }
    out
}

/// v1 (`_disclosure_direction`): the header's before/after only, every row counts. Python gets this from a SQL
/// `bool_or` per (ticker, is_insider); rows with a missing before or after are left out, as its WHERE does.
pub fn direction_v1(rows: &[FilingRow]) -> BTreeMap<String, DirectionFlags> {
    let mut out: BTreeMap<String, DirectionFlags> = BTreeMap::new();
    for r in rows {
        let (Some(b), Some(a)) = (r.shares_before, r.shares_after) else {
            continue;
        };
        let f = out.entry(r.ticker.clone()).or_default();
        match (r.is_insider, a > b, a < b) {
            (true, akum, dist) => {
                f.insider_akum |= akum;
                f.insider_dist |= dist;
            }
            (false, akum, dist) => {
                f.substantial_akum |= akum;
                f.substantial_dist |= dist;
            }
        }
    }
    out
}
