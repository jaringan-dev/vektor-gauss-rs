//! Broker code lists. Copied from `vg/sources/vektorgauss.py`; change them there first.

use std::collections::BTreeSet;

/// A calendar date. The field order makes the derived ordering chronological.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }
}

pub const FOREIGN_BROKERS: [&str; 15] = [
    "AK", "KZ", "YU", "ML", "DB", "RX", "ZP", "BK", "BB", "DR", "MS", "CG", "CS", "AI", "DP",
];

/// Heuristic: codes treated as retail-dominated order flow.
pub const RETAIL_BROKERS: [&str; 6] = ["YP", "XL", "XC", "PD", "AG", "CP"];

/// Foreign houses that no longer trade, with the first session they count as gone.
pub const FOREIGN_DORMANT_FROM: [(&str, Date); 5] = [
    ("CG", Date::new(2023, 1, 2)),
    ("CS", Date::new(2023, 10, 11)),
    ("DB", Date::new(2023, 1, 2)),
    ("ML", Date::new(2023, 1, 2)),
    ("MS", Date::new(2023, 1, 2)),
];

pub fn retail_brokers() -> BTreeSet<&'static str> {
    RETAIL_BROKERS.into_iter().collect()
}

/// Foreign houses that are not retail-flagged.
pub fn foreign_institutions() -> BTreeSet<&'static str> {
    FOREIGN_BROKERS
        .into_iter()
        .filter(|c| !RETAIL_BROKERS.contains(c))
        .collect()
}

/// The foreign cohort for the certain bounds on `day`: [`FOREIGN_BROKERS`] without the houses dormant by then,
/// plus any of those that appear in `seen` (the broker codes in that day's rows).
pub fn foreign_bound_cohort(day: Date, seen: &BTreeSet<&str>) -> BTreeSet<&'static str> {
    FOREIGN_BROKERS
        .into_iter()
        .filter(|code| {
            let dormant = FOREIGN_DORMANT_FROM.iter().any(|(c, since)| c == code && day >= *since);
            !dormant || seen.contains(code)
        })
        .collect()
}
