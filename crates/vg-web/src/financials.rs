//! Stock page, tab Financials: the quarterly statements a company filed, as the data feed delivered them (`financial_statements`).
//!
//! Account names differ by sector (a bank's income statement is not a manufacturer's), so the short table picks only accounts whose own
//! name it recognises exactly, and shows a dash otherwise, never a guess. The newest period's full statements are listed as received.
//! The source does not say whether a quarter's income or cash-flow figure is for the quarter or cumulative for the year, so none is
//! derived or compared here. Nothing here is computed by the engine; it describes what the company reported and is not a signal.
//!
//! Pure: the database access is in `app.rs`, the markup in `pages.rs`.

use serde_json::Value;

/// Quarters shown in the short table.
pub const QUARTERS: usize = 8;
pub const STATEMENTS: [(&str, &str); 3] = [
    ("INCOME_STATEMENT", "Income statement"),
    ("BALANCE_SHEET", "Balance sheet"),
    ("CASH_FLOW_REPORT", "Cash flow"),
];

/// (label, statement, account names accepted). Names were read from real statements (Nov 2026); an account that does not exist for a
/// sector (a bank has no single revenue line) shows a dash.
pub const HEADLINE: [(&str, &str, &[&str]); 7] = [
    (
        "Revenue",
        "INCOME_STATEMENT",
        &[
            "penjualan_dan_pendapatan_usaha",
            "pendapatan_usaha",
            "penjualan_bersih",
            "penjualan",
        ],
    ),
    ("Profit for the period", "INCOME_STATEMENT", &["laba_rugi"]),
    (
        "Profit to parent owners",
        "INCOME_STATEMENT",
        &["laba_rugi_yang_dapat_diatribusikan_ke_entitas_induk"],
    ),
    ("Total assets", "BALANCE_SHEET", &["aset"]),
    ("Total liabilities", "BALANCE_SHEET", &["liabilitas"]),
    ("Total equity", "BALANCE_SHEET", &["ekuitas"]),
    (
        "Operating cash flow",
        "CASH_FLOW_REPORT",
        &["arus_kas_bersih_yang_diperoleh_dari_digunakan_untuk_aktivitas_operasi"],
    ),
];

/// One stored statement of one quarter.
pub struct StatementRow {
    pub report_type: String,
    pub year: i32,
    pub quarter: i32,
    pub label: String,
    pub data: Value,
}

/// An account of a statement: its path, its own name and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub path: String,
    pub name: String,
    pub value: f64,
}

/// The numeric leaves of a nested statement, depth first in key order.
pub fn flatten(v: &Value) -> Vec<Account> {
    fn walk(v: &Value, prefix: &str, out: &mut Vec<Account>) {
        if let Value::Object(m) = v {
            for (k, x) in m {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix} / {k}")
                };
                match x {
                    Value::Object(_) => walk(x, &path, out),
                    Value::Number(n) => {
                        if let Some(f) = n.as_f64().filter(|f| f.is_finite()) {
                            out.push(Account {
                                path,
                                name: k.clone(),
                                value: f,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(v, "", &mut out);
    out
}

/// 'pendapatan_dan_beban / pendapatan_bunga' -> 'Pendapatan dan beban / pendapatan bunga'.
pub fn pretty(path: &str) -> String {
    let mut parts: Vec<String> = path
        .split(" / ")
        .map(|p| p.replace('_', " ").trim().to_string())
        .collect();
    if let Some(first) = parts.first_mut() {
        let mut c = first.chars();
        *first = c
            .next()
            .map(|h| h.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default();
    }
    parts.join(" / ")
}

/// The value of the first account (shallowest path first, then by path) whose own name is one of `names`. `None` when there is none.
pub fn pick(accounts: &[Account], names: &[&str]) -> Option<f64> {
    accounts
        .iter()
        .filter(|a| names.contains(&a.name.to_lowercase().as_str()))
        .min_by(|a, b| {
            a.path
                .matches(" / ")
                .count()
                .cmp(&b.path.matches(" / ").count())
                .then(a.path.cmp(&b.path))
        })
        .map(|a| a.value)
}

pub struct Financials {
    /// Quarter labels, newest first (at most `QUARTERS`).
    pub quarters: Vec<String>,
    /// (label, one value per quarter).
    pub headline: Vec<(&'static str, Vec<Option<f64>>)>,
    /// The newest quarter of each statement type that has one: (title, label, accounts sorted by path).
    pub latest: Vec<(&'static str, String, Vec<Account>)>,
}

pub fn build(rows: &[StatementRow]) -> Financials {
    let mut keys: Vec<(i32, i32, String)> = rows.iter().map(|r| (r.year, r.quarter, r.label.clone())).collect();
    keys.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
    keys.dedup_by(|a, b| (a.0, a.1) == (b.0, b.1));
    keys.truncate(QUARTERS);
    let flat = |report: &str, y: i32, q: i32| -> Option<Vec<Account>> {
        rows.iter()
            .find(|r| r.report_type == report && r.year == y && r.quarter == q)
            .map(|r| flatten(&r.data))
    };
    let headline = HEADLINE
        .iter()
        .map(|(label, report, names)| {
            let cells = keys
                .iter()
                .map(|(y, q, _)| flat(report, *y, *q).and_then(|a| pick(&a, names)))
                .collect();
            (*label, cells)
        })
        .collect();
    let latest = STATEMENTS
        .iter()
        .filter_map(|(report, title)| {
            let r = rows
                .iter()
                .filter(|r| r.report_type == *report)
                .max_by_key(|r| (r.year, r.quarter))?;
            let mut accounts = flatten(&r.data);
            accounts.sort_by(|a, b| a.path.cmp(&b.path));
            Some((*title, r.label.clone(), accounts))
        })
        .collect();
    Financials {
        quarters: keys.into_iter().map(|k| k.2).collect(),
        headline,
        latest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(report: &str, y: i32, q: i32, data: Value) -> StatementRow {
        StatementRow {
            report_type: report.into(),
            year: y,
            quarter: q,
            label: format!("Q{q} {y}"),
            data,
        }
    }

    #[test]
    fn flatten_keeps_numbers_only_with_their_path() {
        let a = flatten(
            &json!({"aset": {"kas": 1.0, "aset": 5, "catatan": "x", "ok": true, "dalam": {"x": 2.5}}, "total": 9}),
        );
        let got: Vec<(&str, f64)> = a.iter().map(|x| (x.path.as_str(), x.value)).collect();
        assert_eq!(
            got,
            vec![
                ("aset / aset", 5.0),
                ("aset / dalam / x", 2.5),
                ("aset / kas", 1.0),
                ("total", 9.0)
            ]
        );
        assert_eq!(a[0].name, "aset");
        assert_eq!(
            pretty("pendapatan_dan_beban / pendapatan_bunga"),
            "Pendapatan dan beban / pendapatan bunga"
        );
        assert_eq!(pretty(""), "");
    }

    #[test]
    fn pick_matches_the_exact_name_and_prefers_the_shallowest() {
        let a = flatten(
            &json!({"x": {"laba_rugi": 7.0}, "laba_rugi": 3.0, "laba_rugi_per_saham": 128.0, "y": {"laba_rugi_per_saham": 1.0}}),
        );
        assert_eq!(
            pick(&a, &["laba_rugi"]),
            Some(3.0),
            "the top-level account, not the nested one"
        );
        assert_eq!(pick(&a, &["ekuitas"]), None, "no match is a dash, never a guess");
        assert_eq!(
            pick(&a, &["laba_rugi_per"]),
            None,
            "no partial matches: profit per share is not profit"
        );
    }

    #[test]
    fn headline_is_one_value_per_quarter_newest_first() {
        let rows = vec![
            row("INCOME_STATEMENT", 2026, 2, json!({"laba_rugi": 10.0})),
            row(
                "INCOME_STATEMENT",
                2026,
                3,
                json!({"laba_rugi": 30.0, "pendapatan_usaha": 100.0}),
            ),
            row(
                "BALANCE_SHEET",
                2026,
                3,
                json!({"aset": {"aset": 500.0}, "ekuitas": 200.0}),
            ),
        ];
        let f = build(&rows);
        assert_eq!(f.quarters, vec!["Q3 2026", "Q2 2026"]);
        let get = |l: &str| f.headline.iter().find(|h| h.0 == l).unwrap().1.clone();
        assert_eq!(get("Profit for the period"), vec![Some(30.0), Some(10.0)]);
        assert_eq!(get("Revenue"), vec![Some(100.0), None]);
        assert_eq!(get("Total assets"), vec![Some(500.0), None]);
        assert_eq!(get("Total equity"), vec![Some(200.0), None]);
        assert_eq!(get("Operating cash flow"), vec![None, None]);
        assert_eq!(f.latest.len(), 2, "only the statement types that exist");
        assert_eq!(f.latest[0].1, "Q3 2026");
    }

    #[test]
    fn no_rows_is_an_empty_model() {
        let f = build(&[]);
        assert!(f.quarters.is_empty() && f.latest.is_empty());
        assert!(f.headline.iter().all(|h| h.1.is_empty()));
    }
}
