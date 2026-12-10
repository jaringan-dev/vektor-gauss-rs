//! Tab "Indices": every IDX index with its 1-day, 1-week (5 sessions), 1-month (21 sessions) and year-to-date change, from its own closes,
//! and the history of one. An index whose last bar is older than the newest session is listed apart as stopped. Rules of `indices.py`.

use super::{change, num, param, pct, q, rp, text, thousands};
use crate::esc;
use crate::ui::{details, table, Cell};
use vg_db::Source;

const GROUPS: [(&str, &str, &[&str]); 7] = [
    ("market", "Market", &["COMPOSITE"]),
    (
        "blue",
        "Liquid and blue-chip",
        &[
            "LQ45",
            "IDX30",
            "IDX80",
            "KOMPAS100",
            "BISNIS-27",
            "IDXLQ45LCL",
            "MNC36",
            "INFOBANK15",
            "Investor33",
            "PEFINDO25",
            "SMinfra18",
            "IDXBUMN20",
            "IDXMESBUMN",
            "PRIMBANK10",
            "IDXSMC-LIQ",
            "IDXSMC-COM",
        ],
    ),
    (
        "sector",
        "Sectors (IDX-IC)",
        &[
            "IDXENERGY",
            "IDXBASIC",
            "IDXINDUST",
            "IDXNONCYC",
            "IDXCYCLIC",
            "IDXHEALTH",
            "IDXFINANCE",
            "IDXPROPERT",
            "IDXTECHNO",
            "IDXINFRA",
            "IDXTRANS",
        ],
    ),
    (
        "factor",
        "Style and theme",
        &[
            "IDXG30",
            "IDXV30",
            "IDXQ30",
            "IDXHIDIV20",
            "IDXVESTA28",
            "IDXCMDTY20",
            "ECONOMIC30",
            "IDXSHAGROW",
            "I-GRADE",
        ],
    ),
    ("esg", "ESG", &["SRI-KEHATI", "ESGQKEHATI", "ESGSKEHATI", "IDXESGL"]),
    ("sharia", "Sharia", &["ISSI", "JII", "JII70"]),
    ("board", "Listing boards", &["MBX", "DBX", "ABX"]),
];
/// (label, calendar days) of the history ranges.
const RANGES: [(&str, i64); 6] = [
    ("1M", 31),
    ("3M", 92),
    ("6M", 183),
    ("1Y", 366),
    ("3Y", 1096),
    ("All", 20000),
];
const WEEK: usize = 5;
const MONTH: usize = 21;

/// (group position, position inside the group); unknown codes go after the known ones.
fn order_of(code: &str) -> (usize, usize) {
    GROUPS
        .iter()
        .enumerate()
        .find_map(|(g, x)| x.2.iter().position(|c| *c == code).map(|i| (g, i)))
        .unwrap_or((GROUPS.len(), 999))
}

fn group_label(code: &str) -> &'static str {
    GROUPS.get(order_of(code).0).map_or("Other", |g| g.1)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Index {
    pub code: String,
    pub date: String,
    pub last: f64,
    pub value: Option<f64>,
    pub d1: Option<f64>,
    pub w1: Option<f64>,
    pub m1: Option<f64>,
    pub ytd: Option<f64>,
}

/// One index from its closes, oldest first: (date, close, traded value).
pub(crate) fn summarize(code: &str, s: &[(String, f64, Option<f64>)]) -> Option<Index> {
    let (date, last, value) = s.last()?.clone();
    let back = |n: usize| s.len().checked_sub(1 + n).map(|i| s[i].1);
    let year = date.get(..4)?.to_string();
    let prev_year = s.iter().rev().find(|x| x.0[..4] < year[..]).map(|x| x.1);
    Some(Index {
        code: code.to_string(),
        d1: change(Some(last), back(1)),
        w1: change(Some(last), back(WEEK)),
        m1: change(Some(last), back(MONTH)),
        ytd: change(Some(last), prev_year),
        date,
        last,
        value,
    })
}

/// A line through the values on their own scale (an index level never starts at 0).
fn line(values: &[f64]) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let lo = values.iter().copied().fold(f64::MAX, f64::min);
    let hi = values.iter().copied().fold(f64::MIN, f64::max);
    let span = if hi > lo { hi - lo } else { 1.0 };
    let (w, h) = (720.0, 240.0);
    let pts: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{:.1},{:.1}",
                i as f64 / (values.len() - 1) as f64 * (w - 2.0) + 1.0,
                h - 8.0 - (v - lo) / span * (h - 16.0)
            )
        })
        .collect();
    format!(
        "<svg class=\"chart\" width=\"100%\" viewBox=\"0 0 {w} {h}\" role=\"img\"><polyline fill=\"none\" stroke=\"var(--accent)\" stroke-width=\"1.6\" points=\"{}\"/></svg>",
        pts.join(" ")
    )
}

/// (date, close, traded value) of one index, oldest first.
type Closes = Vec<(String, f64, Option<f64>)>;

fn detail(src: &mut dyn Source, code: &str, range: &str, days: i64) -> Result<String, String> {
    // `code` is one of the codes read from the database, so it is safe inside the quotes
    let r = q(src, &format!("SELECT session_date::text, close::float8 FROM index_bars WHERE index_code = '{code}' AND close > 0 AND session_date >= (SELECT max(session_date) FROM index_bars) - {days} ORDER BY session_date"))?;
    let closes = r
        .iter()
        .map(|x| num(&x[1]).map(|v| v.unwrap_or(0.0)))
        .collect::<Result<Vec<_>, _>>()?;
    if closes.len() < 2 {
        return Ok(format!(
            "<h2>{}</h2><p class=\"mute\">Not enough history in this range.</p>",
            esc(code)
        ));
    }
    let mut s = format!("<h2>{}</h2><div class=\"tabs\">", esc(code));
    for (k, _) in RANGES {
        s.push_str(&format!(
            "<a href=\"/market?tab=indices&amp;code={0}&amp;range={k}\"{1}>{k}</a>",
            esc(code),
            if k == range { " class=\"on\"" } else { "" }
        ));
    }
    let (lo, hi) = (
        closes.iter().copied().fold(f64::MAX, f64::min),
        closes.iter().copied().fold(f64::MIN, f64::max),
    );
    s.push_str(&format!(
        "</div>{}<p class=\"mute\">{} to {}, {} sessions: low {}, high {}, change {:+.2}%.</p>",
        line(&closes),
        esc(&text(&r[0][0])),
        esc(&text(&r[r.len() - 1][0])),
        closes.len(),
        thousands(Some(lo)),
        thousands(Some(hi)),
        (closes[closes.len() - 1] / closes[0] - 1.0) * 100.0
    ));
    Ok(s)
}

fn index_table(rows: &[&Index], with_date: bool) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|i| {
            let mut row = vec![
                Cell::link(&format!("/market?tab=indices&code={}", i.code), &i.code),
                Cell::text(group_label(&i.code)),
                Cell::num(Some(i.last), 2),
                pct(i.d1),
                pct(i.w1),
                pct(i.m1),
                pct(i.ytd),
                Cell::text(&rp(i.value, false)),
            ];
            if with_date {
                row.push(Cell::text(&i.date));
            }
            row
        })
        .collect();
    let mut head = vec![
        "Index",
        "Group",
        "Last",
        "1 day",
        "1 week",
        "1 month",
        "Year to date",
        "Traded value",
    ];
    if with_date {
        head.push("Last bar");
    }
    table(&head, &body)
}

pub fn view(src: &mut dyn Source, query: &str) -> Result<String, String> {
    let latest = q(src, "SELECT max(session_date)::text FROM index_bars")?;
    let Some(latest) = latest.first().and_then(|r| r[0].clone()) else {
        return Ok("<p class=\"mute\">No index data in this database.</p>".into());
    };
    // from 1 December of the year before: enough for year to date
    let year: i32 = latest.get(..4).and_then(|y| y.parse().ok()).ok_or("bad date")?;
    let r = q(src, &format!("SELECT index_code, session_date::text, close::float8, value::float8 FROM index_bars WHERE session_date >= DATE '{}-12-01' AND close > 0 ORDER BY index_code, session_date", year - 1))?;
    let mut series: Vec<(String, Closes)> = Vec::new();
    for x in &r {
        let code = text(&x[0]);
        if series.last().is_none_or(|s| s.0 != code) {
            series.push((code, Vec::new()));
        }
        if let Some(s) = series.last_mut() {
            s.1.push((text(&x[1]), num(&x[2])?.unwrap_or(0.0), num(&x[3])?));
        }
    }
    let mut all: Vec<Index> = series.iter().filter_map(|(c, s)| summarize(c, s)).collect();
    all.sort_by(|a, b| order_of(&a.code).cmp(&order_of(&b.code)).then(a.code.cmp(&b.code)));
    let sort = param(query, "sort").unwrap_or("default");
    let key = |i: &Index| match sort {
        "d1" => i.d1,
        "w1" => i.w1,
        "m1" => i.m1,
        "ytd" => i.ytd,
        "value" => i.value,
        _ => None,
    };
    if ["d1", "w1", "m1", "ytd", "value"].contains(&sort) {
        all.sort_by(|a, b| {
            let (x, y) = (key(a), key(b));
            x.is_none()
                .cmp(&y.is_none())
                .then(y.unwrap_or(0.0).total_cmp(&x.unwrap_or(0.0)))
        });
    }
    let (live, stopped): (Vec<&Index>, Vec<&Index>) = all.iter().partition(|i| i.date == latest);
    let mut s = format!(
        "<p class=\"mute\">Session {}: {} indices.</p>",
        esc(&latest),
        live.len()
    );
    let code = param(query, "code").unwrap_or("");
    if let Some(found) = all.iter().find(|i| i.code == code) {
        let range = param(query, "range").unwrap_or("1Y");
        let (range, days) = RANGES.iter().find(|r| r.0 == range).copied().unwrap_or(("1Y", 366));
        s.push_str(&detail(src, &found.code, range, days)?);
    }
    s.push_str("<div class=\"tabs\">");
    for (k, l) in [
        ("default", "By group"),
        ("d1", "1 day"),
        ("w1", "1 week"),
        ("m1", "1 month"),
        ("ytd", "Year to date"),
        ("value", "Traded value"),
    ] {
        let on = k == sort || (k == "default" && !["d1", "w1", "m1", "ytd", "value"].contains(&sort));
        s.push_str(&format!(
            "<a href=\"/market?tab=indices&amp;sort={k}\"{}>{l}</a>",
            if on { " class=\"on\"" } else { "" }
        ));
    }
    s.push_str("</div>");
    s.push_str(&index_table(&live, false));
    if !stopped.is_empty() {
        s.push_str(&details(
            "Stopped indices (no bar on the newest session)",
            &index_table(&stopped, true),
        ));
    }
    s.push_str(&details("How to read", "<p>Changes are computed from each index's own closes: 1 week is 5 sessions back, 1 month 21, year to date the last close of the year before. Index constituents are not in the data. Descriptive only.</p>"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_come_from_the_series_itself() {
        let mut s = vec![("2025-12-30".to_string(), 100.0, None)];
        for i in 1..=25 {
            s.push((format!("2026-01-{i:02}"), 100.0 + i as f64, Some(1.0)));
        }
        let i = summarize("X", &s).unwrap();
        assert!((i.d1.unwrap() - (125.0 / 124.0 - 1.0)).abs() < 1e-12);
        assert!((i.w1.unwrap() - (125.0 / 120.0 - 1.0)).abs() < 1e-12);
        assert!((i.m1.unwrap() - (125.0 / 104.0 - 1.0)).abs() < 1e-12);
        assert!((i.ytd.unwrap() - 0.25).abs() < 1e-12);
        let short = summarize("X", &s[24..]).unwrap();
        assert_eq!((short.w1, short.ytd), (None, None));
    }

    #[test]
    fn known_codes_come_first_in_group_order() {
        assert!(order_of("COMPOSITE") < order_of("LQ45"));
        assert!(order_of("ABX") < order_of("ZZZ"));
        assert_eq!(group_label("ZZZ"), "Other");
    }
}
