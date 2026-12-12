//! Insider filings (Screener, tab Insider): ownership changes that directors, commissioners and 5%+ holders reported to the exchange
//! (form rows in `disclosure_holdings`, the filing and its PDF in `disclosure_filings`). Descriptive only: nothing here is a signal.
//!
//! Rules kept from the production page:
//! * a row whose purpose or type is not a market buy or sell (repo, pledge, gift, group transfer, options; `non_market_reason`) is
//!   hidden by default, counted, and never ranked by value;
//! * estimated value is shares x the form's price; without one, shares x that day's close, marked as an estimate; without either, none;
//! * a row whose transaction table was not read shows the holding before and after only.
//!
//! Pure: the database access is in `app.rs`, the markup in `pages.rs`.

use crate::valid_date;
use std::collections::BTreeMap;
use vg_core::disclosure::non_market_reason;

pub const DEFAULT_DAYS: i64 = 30;
/// A wider range is cut to this: the table holds forms since September 2023.
pub const MAX_DAYS: i64 = 3 * 366;
pub const PER_PAGE: usize = 50;
pub const TOP_STOCKS: usize = 10;
/// Collection is complete from this day; an earlier range says so.
pub const FULL_SINCE: &str = "2026-07-01";
pub const ACTIONS: [(&str, &str); 3] = [("buy", "Bought"), ("sell", "Sold"), ("other", "Other")];
pub const ROLES: [(&str, &str); 3] = [
    ("insider", "Directors and commissioners"),
    ("holder", "5%+ holders"),
    ("controller", "Controlling holders"),
];
pub const SORTS: [(&str, &str); 3] = [
    ("date", "Newest first"),
    ("value", "Largest estimated value"),
    ("change", "Largest change in holding"),
];

/// The query string, made safe: unknown values fall back to the defaults, the range is ordered and capped.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub from: String,
    pub to: String,
    pub ticker: String,
    pub action: &'static str,
    pub role: &'static str,
    pub name: String,
    /// Only market buys and sells (the default); false lists the other rows too.
    pub market: bool,
    pub sort: &'static str,
    pub page: usize,
    default_from: String,
}

/// Days since 1970-01-01 of a valid `YYYY-MM-DD` (civil calendar, proleptic Gregorian).
fn to_days(d: &str) -> i64 {
    let (y, m, day) = (
        d[0..4].parse::<i64>().unwrap_or(1970),
        d[5..7].parse::<i64>().unwrap_or(1),
        d[8..10].parse::<i64>().unwrap_or(1),
    );
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn shift_days(date: &str, n: i64) -> String {
    from_days(to_days(date) + n)
}

fn pick<const N: usize>(items: &[(&'static str, &'static str); N], v: Option<&str>) -> Option<&'static str> {
    items.iter().map(|i| i.0).find(|k| Some(*k) == v)
}

/// Percent-decoding of a query value (`+` is a space); invalid UTF-8 is replaced.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if b.len() >= i + 3 => match std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(v) => {
                    out.push(v);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Params {
    pub fn clean(get: impl Fn(&str) -> Option<String>, today: &str) -> Params {
        let ok = |k: &str| get(k).filter(|d| valid_date(d));
        let to = ok("to")
            .filter(|d| d.as_str() <= today)
            .unwrap_or_else(|| today.to_string());
        let default_from = shift_days(&to, -DEFAULT_DAYS);
        let mut from = ok("from").unwrap_or_else(|| default_from.clone());
        let mut to = to;
        if from > to {
            std::mem::swap(&mut from, &mut to);
        }
        if to_days(&to) - to_days(&from) > MAX_DAYS {
            from = shift_days(&to, -MAX_DAYS);
        }
        let ticker = get("ticker").unwrap_or_default().trim().to_uppercase();
        let ticker = if crate::valid_ticker(&ticker) {
            ticker
        } else {
            String::new()
        };
        let name = decode(&get("name").unwrap_or_default());
        let name: String = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase()
            .chars()
            .take(80)
            .collect();
        Params {
            default_from: shift_days(&to, -DEFAULT_DAYS),
            from,
            to,
            ticker,
            action: pick(&ACTIONS, get("action").as_deref()).unwrap_or(""),
            role: pick(&ROLES, get("role").as_deref()).unwrap_or(""),
            name,
            market: get("market").as_deref() != Some("0"),
            sort: pick(&SORTS, get("sort").as_deref()).unwrap_or("date"),
            page: get("page")
                .and_then(|p| p.parse::<usize>().ok())
                .filter(|p| *p >= 1)
                .unwrap_or(1),
        }
    }

    /// Link to this view with `over` applied; defaults are left out, and changing anything but the page returns to page 1.
    pub fn link(&self, over: &[(&str, String)]) -> String {
        let mut p = self.clone();
        let mut page = self.page.to_string();
        for (k, v) in over {
            match *k {
                "from" => p.from = v.clone(),
                "to" => p.to = v.clone(),
                "ticker" => p.ticker = v.clone(),
                "name" => p.name = v.clone(),
                "action" => p.action = pick(&ACTIONS, Some(v)).unwrap_or(""),
                "role" => p.role = pick(&ROLES, Some(v)).unwrap_or(""),
                "sort" => p.sort = pick(&SORTS, Some(v)).unwrap_or("date"),
                "market" => p.market = v != "0",
                "page" => page = v.clone(),
                _ => {}
            }
        }
        if over.iter().any(|(k, _)| *k != "page") {
            page = "1".into();
        }
        let mut q = vec!["tab=insider".to_string()];
        if p.from != p.default_from {
            q.push(format!("from={}", p.from));
        }
        if p.to != self.to || over.iter().any(|(k, _)| *k == "to") {
            q.push(format!("to={}", p.to));
        }
        for (k, v) in [("ticker", &p.ticker), ("name", &encode(&p.name))] {
            if !v.is_empty() {
                q.push(format!("{k}={v}"));
            }
        }
        for (k, v) in [("action", p.action), ("role", p.role)] {
            if !v.is_empty() {
                q.push(format!("{k}={v}"));
            }
        }
        if !p.market {
            q.push("market=0".into());
        }
        if p.sort != "date" {
            q.push(format!("sort={}", p.sort));
        }
        if page != "1" {
            q.push(format!("page={page}"));
        }
        format!("/screener?{}", q.join("&"))
    }
}

/// One form row as the database returns it (text and numbers already cast).
#[derive(Clone, Debug, Default)]
pub struct RawRow {
    pub no: String,
    pub ticker: String,
    pub filed: String,
    pub name: Option<String>,
    pub insider: Option<bool>,
    pub position: Option<String>,
    pub controller: bool,
    pub vr_before: Option<f64>,
    pub vr_after: Option<f64>,
    pub ttype: Option<String>,
    pub direction: Option<String>,
    pub qty: Option<f64>,
    pub price: Option<f64>,
    pub tdate: Option<String>,
    pub purpose: Option<String>,
    pub pdf: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RowView {
    pub ticker: String,
    pub filed: String,
    pub tdate: Option<String>,
    /// Days from the transaction to the filing.
    pub late: Option<i64>,
    pub name: String,
    pub role: String,
    pub insider: Option<bool>,
    pub controller: bool,
    /// "buy", "sell" or "other".
    pub action: &'static str,
    pub action_word: &'static str,
    pub qty: Option<f64>,
    pub price: Option<f64>,
    pub value: Option<f64>,
    pub estimated: bool,
    /// Change of the holding in percentage points.
    pub change: Option<f64>,
    pub holding: Option<(f64, f64)>,
    pub purpose: String,
    pub not_market: Option<&'static str>,
    pub pdf: Option<String>,
}

fn role_of(insider: Option<bool>, position: Option<&str>) -> String {
    match insider {
        None => "Reporter type not read".into(),
        Some(false) => "Substantial holder (5%+)".into(),
        Some(true) => match position.unwrap_or("") {
            "Direksi" => "Director".into(),
            "Dewan Komisaris" => "Commissioner".into(),
            _ => "Director / commissioner".into(),
        },
    }
}

/// A link target taken from the database: only plain web addresses are ever linked.
pub fn safe_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && !u.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn row_view(r: &RawRow, closes: &BTreeMap<(String, String), f64>) -> RowView {
    let (mut value, mut estimated) = (None, false);
    if let (Some(q), Some(p)) = (r.qty, r.price.filter(|p| *p > 0.0)) {
        value = Some(q * p);
    } else if let (Some(q), Some(d)) = (r.qty, r.tdate.as_ref()) {
        if let Some(c) = closes.get(&(r.ticker.clone(), d.clone())) {
            value = Some(q * c);
            estimated = true;
        }
    }
    let holding = r.vr_before.zip(r.vr_after);
    let (action, word) = match r.direction.as_deref() {
        _ if r.qty.is_none() => ("other", "Not read"),
        Some("buy") => ("buy", "Bought"),
        Some("sell") => ("sell", "Sold"),
        _ => ("other", "Other"),
    };
    let purpose = r.purpose.clone().unwrap_or_default().trim().to_string();
    RowView {
        ticker: r.ticker.clone(),
        filed: r.filed.clone(),
        tdate: r.tdate.clone(),
        late: r
            .tdate
            .as_ref()
            .map(|d| to_days(&r.filed) - to_days(d))
            .filter(|n| *n >= -400 && *n <= 4000),
        name: r
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .unwrap_or("(no name)")
            .to_string(),
        role: role_of(r.insider, r.position.as_deref()),
        insider: r.insider,
        controller: r.controller,
        action,
        action_word: word,
        qty: r.qty,
        price: r.price.filter(|p| *p > 0.0),
        value,
        estimated,
        change: holding.map(|(b, a)| (a - b) * 100.0),
        holding: holding.map(|(b, a)| (b * 100.0, a * 100.0)),
        not_market: non_market_reason(Some(&purpose), r.ttype.as_deref()),
        purpose,
        pdf: r.pdf.clone().filter(|u| safe_url(u)),
    }
}

fn keep(r: &RowView, p: &Params) -> bool {
    (p.action.is_empty() || r.action == p.action)
        && match p.role {
            "insider" => r.insider == Some(true),
            "holder" => r.insider == Some(false),
            "controller" => r.controller,
            _ => true,
        }
}

pub struct StockTotals {
    pub ticker: String,
    pub buy_n: usize,
    pub sell_n: usize,
    pub buy_v: f64,
    pub sell_v: f64,
    pub no_value: usize,
}

pub struct View {
    pub rows: Vec<RowView>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub n_shown: usize,
    pub n_stocks: usize,
    pub n_hidden: usize,
    pub reasons: Vec<(&'static str, usize)>,
    pub n_unread: usize,
    pub unparsed: usize,
    pub stocks: Vec<StockTotals>,
    pub partial: bool,
}

/// Per stock, the market rows' reported buys and sells with their estimated value; largest total first.
fn stocks(rows: &[RowView]) -> Vec<StockTotals> {
    let mut by: BTreeMap<&str, StockTotals> = BTreeMap::new();
    for r in rows {
        if r.not_market.is_some() || r.qty.is_none() || r.action == "other" {
            continue;
        }
        let s = by.entry(&r.ticker).or_insert_with(|| StockTotals {
            ticker: r.ticker.clone(),
            buy_n: 0,
            sell_n: 0,
            buy_v: 0.0,
            sell_v: 0.0,
            no_value: 0,
        });
        let buy = r.action == "buy";
        if buy {
            s.buy_n += 1;
        } else {
            s.sell_n += 1;
        }
        match r.value {
            None => s.no_value += 1,
            Some(v) if buy => s.buy_v += v,
            Some(v) => s.sell_v += v,
        }
    }
    let mut out: Vec<StockTotals> = by.into_values().collect();
    out.sort_by(|a, b| {
        (b.buy_v + b.sell_v)
            .total_cmp(&(a.buy_v + a.sell_v))
            .then(a.ticker.cmp(&b.ticker))
    });
    out.truncate(TOP_STOCKS);
    out
}

pub fn build(raw: &[RawRow], closes: &BTreeMap<(String, String), f64>, unparsed: usize, p: &Params) -> View {
    let rows: Vec<RowView> = raw.iter().map(|r| row_view(r, closes)).filter(|r| keep(r, p)).collect();
    let hidden = rows.iter().filter(|r| r.not_market.is_some()).count();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    for r in rows.iter().filter_map(|r| r.not_market) {
        *reasons.entry(r).or_default() += 1;
    }
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut shown: Vec<&RowView> = rows.iter().filter(|r| !p.market || r.not_market.is_none()).collect();
    // rows without a value or change go last; a non-market row (only listed when asked for) never outranks a market row
    match p.sort {
        "value" => shown.sort_by(|a, b| {
            (a.not_market.is_some(), a.value.is_none())
                .cmp(&(b.not_market.is_some(), b.value.is_none()))
                .then(b.value.unwrap_or(0.0).total_cmp(&a.value.unwrap_or(0.0)))
        }),
        "change" => shown.sort_by(|a, b| {
            (a.not_market.is_some(), a.change.is_none())
                .cmp(&(b.not_market.is_some(), b.change.is_none()))
                .then(b.change.unwrap_or(0.0).abs().total_cmp(&a.change.unwrap_or(0.0).abs()))
        }),
        _ => {}
    }
    let pages = shown.len().div_ceil(PER_PAGE).max(1);
    let page = p.page.min(pages);
    let slice: Vec<RowView> = shown
        .iter()
        .skip((page - 1) * PER_PAGE)
        .take(PER_PAGE)
        .map(|r| (*r).clone())
        .collect();
    View {
        n_unread: shown.iter().filter(|r| r.qty.is_none()).count(),
        rows: slice,
        page,
        pages,
        total: rows.len(),
        n_shown: shown.len(),
        n_stocks: rows
            .iter()
            .map(|r| r.ticker.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        n_hidden: hidden,
        reasons,
        unparsed: if p.name.is_empty() { unparsed } else { 0 },
        stocks: stocks(&rows),
        partial: p.from.as_str() < FULL_SINCE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(kv: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| kv.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
    }

    fn raw(t: &str, dir: &str, qty: Option<f64>, price: Option<f64>) -> RawRow {
        RawRow {
            no: "n".into(),
            ticker: t.into(),
            filed: "2026-12-09".into(),
            name: Some("A B".into()),
            insider: Some(true),
            position: Some("Direksi".into()),
            direction: Some(dir.into()),
            qty,
            price,
            tdate: Some("2026-12-08".into()),
            vr_before: Some(0.10),
            vr_after: Some(0.11),
            ..Default::default()
        }
    }

    #[test]
    fn date_arithmetic_round_trips() {
        assert_eq!(shift_days("2026-12-09", -30), "2026-11-09");
        assert_eq!(shift_days("2026-03-01", -1), "2026-02-28");
        assert_eq!(shift_days("2024-03-01", -1), "2024-02-29");
        assert_eq!(shift_days("2026-12-31", 1), "2027-01-01");
        assert_eq!(to_days("1970-01-02"), 1);
    }

    #[test]
    fn params_are_made_safe() {
        let p = Params::clean(
            get(&[
                ("to", "2030-01-01"),
                ("ticker", "bbca"),
                ("action", "x"),
                ("sort", "value"),
                ("page", "0"),
            ]),
            "2026-12-09",
        );
        assert_eq!(
            (p.to.as_str(), p.from.as_str()),
            ("2026-12-09", "2026-11-09"),
            "a future end is today"
        );
        assert_eq!((p.ticker.as_str(), p.action, p.sort, p.page), ("BBCA", "", "value", 1));
        let p = Params::clean(
            get(&[
                ("from", "2026-12-01"),
                ("to", "2026-11-01"),
                ("ticker", "A B;"),
                ("name", "a%20%3Cb%3E++c"),
            ]),
            "2026-12-09",
        );
        assert_eq!(
            (p.from.as_str(), p.to.as_str()),
            ("2026-11-01", "2026-12-01"),
            "swapped"
        );
        assert_eq!(p.ticker, "");
        assert_eq!(p.name, "A <B> C");
        let p = Params::clean(get(&[("from", "2020-01-01")]), "2026-12-09");
        assert_eq!(to_days(&p.to) - to_days(&p.from), MAX_DAYS, "a wide range is cut");
        let p = Params::clean(get(&[("from", "not-a-date")]), "2026-12-09");
        assert_eq!(p.from, "2026-11-09");
    }

    #[test]
    fn links_leave_out_defaults_and_reset_the_page() {
        let p = Params::clean(get(&[("page", "3"), ("sort", "value")]), "2026-12-09");
        assert_eq!(
            p.link(&[("page", "4".into())]),
            "/screener?tab=insider&sort=value&page=4"
        );
        assert_eq!(
            p.link(&[("ticker", "AVIA".into())]),
            "/screener?tab=insider&ticker=AVIA&sort=value"
        );
        assert_eq!(
            p.link(&[("market", "0".into())]),
            "/screener?tab=insider&market=0&sort=value"
        );
        assert_eq!(
            p.link(&[("name", "A B&C".into())]),
            "/screener?tab=insider&name=A%20B%26C&sort=value"
        );
        assert_eq!(Params::clean(get(&[]), "2026-12-09").link(&[]), "/screener?tab=insider");
        assert_eq!(decode(&encode("A B&C é")), "A B&C é");
        assert_eq!(decode("%é%4"), "%é%4", "a bad escape is kept, never a panic");
    }

    #[test]
    fn value_uses_the_form_price_then_the_close_and_never_guesses() {
        let none = BTreeMap::new();
        let v = row_view(&raw("AAAA", "buy", Some(1000.0), Some(50.0)), &none);
        assert_eq!((v.value, v.estimated), (Some(50_000.0), false));
        let closes = BTreeMap::from([(("AAAA".to_string(), "2026-12-08".to_string()), 40.0)]);
        let v = row_view(&raw("AAAA", "buy", Some(1000.0), None), &closes);
        assert_eq!((v.value, v.estimated), (Some(40_000.0), true));
        let v = row_view(&raw("AAAA", "buy", Some(1000.0), None), &none);
        assert_eq!(v.value, None);
        let v = row_view(&raw("AAAA", "buy", None, None), &none);
        assert_eq!((v.action, v.action_word, v.value), ("other", "Not read", None));
        assert_eq!(v.holding.map(|(b, a)| (b.round(), a.round())), Some((10.0, 11.0)));
        assert!((v.change.unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn non_market_rows_are_hidden_counted_and_never_ranked() {
        let none = BTreeMap::new();
        let mut repo = raw("BBBB", "buy", Some(1e9), Some(1000.0));
        repo.purpose = Some("Repo transaction".into());
        let rows = vec![
            repo,
            raw("AAAA", "buy", Some(10.0), Some(10.0)),
            raw("CCCC", "sell", Some(20.0), None),
        ];
        let p = Params::clean(get(&[]), "2026-12-09");
        let v = build(&rows, &none, 7, &p);
        assert_eq!((v.total, v.n_shown, v.n_hidden, v.unparsed), (3, 2, 1, 7));
        assert!(v.reasons.iter().all(|(_, n)| *n == 1) && v.reasons.len() == 1);
        assert!(
            v.stocks.iter().all(|s| s.ticker != "BBBB"),
            "a repo is not a stock total"
        );
        let p = Params::clean(get(&[("market", "0"), ("sort", "value")]), "2026-12-09");
        let v = build(&rows, &none, 0, &p);
        assert_eq!(v.n_shown, 3);
        assert_eq!(v.rows[0].ticker, "AAAA", "market rows with a value come first");
        assert_eq!(v.rows[2].ticker, "BBBB", "the repo never outranks them");
        let p = Params::clean(get(&[("action", "sell")]), "2026-12-09");
        assert_eq!(build(&rows, &none, 0, &p).n_shown, 1);
    }

    #[test]
    fn pages_are_cut_and_clamped() {
        let none = BTreeMap::new();
        let rows: Vec<RawRow> = (0..120).map(|_| raw("AAAA", "buy", Some(1.0), Some(1.0))).collect();
        let p = Params::clean(get(&[("page", "99")]), "2026-12-09");
        let v = build(&rows, &none, 0, &p);
        assert_eq!((v.pages, v.page, v.rows.len()), (3, 3, 20));
    }

    #[test]
    fn only_plain_web_addresses_are_linked() {
        assert!(safe_url("https://www.idx.co.id/a.pdf"));
        assert!(!safe_url("javascript:alert(1)"));
        assert!(!safe_url("https://x.y/a b"));
    }
}
