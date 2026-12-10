//! Stock tab "Ownership": KSEI month-end balances, holder counts from the issuer's registry report and the shareholders above 1%. The rules of
//! production's `ownership_view`, `holding_view`, `holders_view` and `holders1pct_view` (`web/stock.py`). A description, not a signal.

use std::collections::BTreeMap;

/// KSEI holder categories, in the order production draws them.
pub const CODES: [(&str, &str); 9] = [
    ("ID", "Individual"),
    ("CP", "Corporate"),
    ("MF", "Mutual fund"),
    ("SC", "Securities company"),
    ("IB", "Bank"),
    ("IS", "Insurance"),
    ("PF", "Pension fund"),
    ("FD", "Foundation"),
    ("OT", "Other"),
];
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// A move of the scripless share this large means old certificates were deposited, not that anyone traded.
pub const SCRIPLESS_JUMP: f64 = 0.05;
/// A move of a holder smaller than this many percentage points is not a change.
const MIN_STEP: f64 = 0.01;

/// `2026-11-30` -> `Nov 2026`.
pub fn month_label(date: &str) -> String {
    let m = date.get(5..7).and_then(|m| m.parse::<usize>().ok());
    match m.and_then(|m| MONTH_NAMES.get(m.wrapping_sub(1))) {
        Some(n) => format!("{n} {}", &date[..4]),
        None => date.into(),
    }
}

fn month_index(date: &str) -> i32 {
    date[..4].parse::<i32>().unwrap_or(0) * 12 + date[5..7].parse::<i32>().unwrap_or(0)
}

/// One KSEI month: shares per category (order of `CODES`).
pub struct Month {
    pub date: String,
    pub local: [f64; 9],
    pub foreign: [f64; 9],
    pub scripless: Option<f64>,
}

impl Month {
    fn total(&self) -> f64 {
        self.local.iter().chain(&self.foreign).sum()
    }
    /// (local individual, local institution, foreign) in shares.
    fn groups(&self) -> [f64; 3] {
        let local: f64 = self.local.iter().sum();
        [
            self.local[0],
            (local - self.local[0]).max(0.0),
            self.foreign.iter().sum(),
        ]
    }
}

pub const GROUPS: [&str; 3] = ["Foreign", "Local institution", "Local individual"];

pub struct Shift {
    pub label: &'static str,
    pub now: f64,
    pub then: Option<f64>,
    /// Percentage points, from the two shares as printed (one decimal).
    pub delta: Option<f64>,
}

pub struct Holding {
    pub month: String,
    pub local_pct: f64,
    pub foreign_pct: f64,
    pub scripless: Option<f64>,
    pub jump: bool,
}

pub struct Balance {
    pub latest: String,
    pub since: Option<String>,
    /// (category, local percent of all shares, foreign percent).
    pub categories: Vec<(&'static str, f64, f64)>,
    pub shift: Vec<Shift>,
    /// Total KSEI-registered lots of the latest month.
    pub lots: f64,
    /// Last 12 months, oldest first.
    pub holding: Vec<Holding>,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// `months` oldest first. None when no month has any shares.
pub fn balance(months: &[Month]) -> Option<Balance> {
    let months: Vec<&Month> = months.iter().filter(|m| m.total() > 0.0).collect();
    let last = *months.last()?;
    let total = last.total();
    let year_ago = months[..months.len() - 1]
        .iter()
        .rev()
        .find(|m| month_index(&last.date) - month_index(&m.date) >= 12);
    let shares = |m: &Month, i: usize| 100.0 * m.groups()[i] / m.total();
    let shift = (0..3)
        .map(|k| {
            let i = 2 - k;
            let now = shares(last, i);
            let then = year_ago.map(|m| shares(m, i));
            Shift {
                label: GROUPS[k],
                now,
                then,
                delta: then.map(|t| round1(round1(now) - round1(t)) + 0.0),
            }
        })
        .collect();
    let mut holding = Vec::new();
    let mut previous: Option<f64> = None;
    for m in &months {
        let jump = matches!((previous, m.scripless), (Some(a), Some(b)) if (b - a).abs() >= SCRIPLESS_JUMP);
        previous = m.scripless.or(previous);
        let local: f64 = m.local.iter().sum();
        holding.push(Holding {
            month: month_label(&m.date),
            local_pct: round1(100.0 * local / m.total()),
            foreign_pct: round1(100.0 * (m.total() - local) / m.total()),
            scripless: m.scripless.map(|s| 100.0 * s),
            jump,
        });
    }
    let holding = holding.split_off(holding.len().saturating_sub(12));
    Some(Balance {
        latest: month_label(&last.date),
        since: year_ago.map(|m| month_label(&m.date)),
        categories: CODES
            .iter()
            .enumerate()
            .map(|(i, c)| (c.1, 100.0 * last.local[i] / total, 100.0 * last.foreign[i] / total))
            .collect(),
        shift,
        lots: total / 100.0,
        holding,
    })
}

pub struct Holders {
    pub month: String,
    pub holders: i64,
    pub change: Option<i64>,
    pub change_pct: Option<f64>,
}

/// `rows` (month end, holder count) in any order, already limited to months up to the session. Newest first, 12 at most, plus the months whose
/// count is zero (a blank cell in the report, not a company without shareholders).
pub fn holders(mut rows: Vec<(String, i64)>) -> (Vec<Holders>, Vec<String>) {
    rows.sort();
    let skipped = rows
        .iter()
        .rev()
        .filter(|r| r.1 <= 0)
        .map(|r| month_label(&r.0))
        .collect();
    rows.retain(|r| r.1 > 0);
    let mut out: Vec<Holders> = Vec::new();
    for (i, (d, h)) in rows.iter().enumerate() {
        let previous = (i > 0).then(|| rows[i - 1].1);
        out.push(Holders {
            month: month_label(d),
            holders: *h,
            change: previous.map(|p| h - p),
            change_pct: previous.map(|p| 100.0 * (h - p) as f64 / p as f64),
        });
    }
    out.reverse();
    out.truncate(12);
    (out, skipped)
}

#[derive(Clone)]
pub struct Holder {
    pub month: String,
    pub seq: i64,
    pub investor: String,
    pub classification: Option<String>,
    pub controller: Option<String>,
    pub origin: Option<String>,
    pub scripless: Option<f64>,
    pub scrip: Option<f64>,
    pub pct: Option<f64>,
}

pub struct Change {
    pub investor: String,
    pub kind: &'static str,
    pub before: Option<f64>,
    pub after: Option<f64>,
    pub delta: f64,
}

pub struct OnePct {
    pub month: String,
    /// Largest first.
    pub rows: Vec<Holder>,
    pub total: f64,
    /// The month the changes are measured from.
    pub since: Option<String>,
    pub changes: Vec<Change>,
}

fn by_name(rows: &[&Holder]) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for r in rows {
        *out.entry(r.investor.clone()).or_insert(0.0) += r.pct.unwrap_or(0.0);
    }
    out
}

/// Newest month as the table, who entered, left or moved against the month before.
pub fn one_pct(rows: &[Holder]) -> Option<OnePct> {
    let mut months: BTreeMap<&str, Vec<&Holder>> = BTreeMap::new();
    for r in rows {
        months.entry(&r.month).or_default().push(r);
    }
    let mut newest = months.iter().rev();
    let (month, latest) = newest.next()?;
    let previous = newest.next();
    let mut table: Vec<Holder> = latest.iter().map(|r| (*r).clone()).collect();
    table.sort_by(|a, b| {
        b.pct
            .unwrap_or(0.0)
            .total_cmp(&a.pct.unwrap_or(0.0))
            .then(a.seq.cmp(&b.seq))
    });
    let mut changes = Vec::new();
    if let Some((_, previous_rows)) = previous {
        let (a, b) = (by_name(previous_rows), by_name(latest));
        let mut names: Vec<&String> = a.keys().chain(b.keys()).collect();
        names.sort();
        names.dedup();
        for name in names {
            let (before, after) = (a.get(name).copied(), b.get(name).copied());
            let kind = match (before, after) {
                (None, _) => "New above 1%",
                (_, None) => "No longer above 1%",
                (Some(x), Some(y)) if (y - x).abs() >= MIN_STEP => {
                    if y > x {
                        "Raised"
                    } else {
                        "Lowered"
                    }
                }
                _ => continue,
            };
            changes.push(Change {
                investor: name.clone(),
                kind,
                before,
                after,
                delta: after.unwrap_or(0.0) - before.unwrap_or(0.0),
            });
        }
        changes.sort_by(|x, y| {
            y.delta
                .abs()
                .total_cmp(&x.delta.abs())
                .then(x.investor.cmp(&y.investor))
        });
    }
    Some(OnePct {
        month: month_label(month),
        total: table.iter().filter_map(|r| r.pct).sum(),
        since: previous.map(|p| month_label(p.0)),
        rows: table,
        changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(date: &str, individual: f64, foreign: f64, scripless: f64) -> Month {
        let (mut local, mut f) = ([0.0; 9], [0.0; 9]);
        local[0] = individual;
        f[1] = foreign;
        Month {
            date: date.into(),
            local,
            foreign: f,
            scripless: Some(scripless),
        }
    }

    #[test]
    fn shift_is_against_a_year_earlier_and_a_deposit_is_flagged() {
        let m = [
            month("2025-11-28", 60.0, 40.0, 0.40),
            month("2026-10-30", 50.0, 50.0, 0.40),
            month("2026-11-30", 0.0, 0.0, 0.0),
            month("2026-11-30", 30.0, 70.0, 0.46),
        ];
        let b = balance(&m).unwrap();
        assert_eq!((b.latest.as_str(), b.since.as_deref()), ("Nov 2026", Some("Nov 2025")));
        assert_eq!(b.shift[0].delta, Some(30.0));
        assert_eq!(b.shift[2].delta, Some(-30.0));
        assert_eq!(
            b.holding.iter().map(|h| h.jump).collect::<Vec<_>>(),
            [false, false, true]
        );
        assert!(balance(&[month("2026-11-30", 0.0, 0.0, 0.0)]).is_none());
    }

    #[test]
    fn a_zero_holder_count_is_listed_and_skipped() {
        let (rows, skipped) = holders(vec![
            ("2026-10-31".into(), 0),
            ("2026-09-30".into(), 100),
            ("2026-11-30".into(), 150),
        ]);
        assert_eq!(skipped, ["Oct 2026"]);
        assert_eq!((rows[0].change, rows[0].change_pct), (Some(50), Some(50.0)));
        assert_eq!(rows[1].change, None);
    }

    #[test]
    fn holder_changes_are_matched_by_name() {
        let h = |month: &str, name: &str, pct: f64| Holder {
            month: month.into(),
            seq: 1,
            investor: name.into(),
            classification: None,
            controller: None,
            origin: None,
            scripless: None,
            scrip: None,
            pct: Some(pct),
        };
        let x = one_pct(&[
            h("2026-10-30", "A", 5.0),
            h("2026-10-30", "B", 2.0),
            h("2026-11-30", "A", 5.005),
            h("2026-11-30", "C", 3.0),
        ])
        .unwrap();
        assert_eq!(
            x.changes
                .iter()
                .map(|c| (c.investor.as_str(), c.kind))
                .collect::<Vec<_>>(),
            [("C", "New above 1%"), ("B", "No longer above 1%")]
        );
        assert_eq!(x.rows[0].investor, "A");
    }
}
