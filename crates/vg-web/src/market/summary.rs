//! Tab "Summary": what happened on the newest session. Same rules as production `market.py` and `today.market_raw`; the watchlist
//! (personal, writable) and the per-stock quadrant columns are not built.

use super::{change, num, pct, q, rp, text, thousands};
use crate::esc;
use crate::ui::{details, table, tile, tiles, Cell};
use std::collections::BTreeSet;
use vg_db::Source;

const LIST_SIZE: usize = 8;
const LIQUID: f64 = vg_core::technical::params::LIQUID_VALUE_IDR;
/// Sessions back for the "5 sessions" and "1 month" changes of the Composite.
const SHORT: usize = 5;
const MONTH: usize = 21;
const VALUE_SESSIONS: usize = 20;
const VALUE_MIN_SESSIONS: usize = 10;
const SESSION_FEED: usize = 40;
const FEED: usize = 10;
const UPCOMING: usize = 12;
const RECENT: usize = 5;
const IDLE_MIN: i64 = 5;
const IDLE_WINDOW_DAYS: i64 = 183;
const IDLE_SHOWN: usize = 40;
/// Foreign net of one `price_bars` row in rupiah (engine `nff_idr`, the same as the Screener): 0 when a figure is missing. Computed here
/// because the local `signal_components` does not carry the stored flow columns.
const NFF: &str = "(CASE WHEN volume <> 0 AND value IS NOT NULL AND foreign_buy_vol IS NOT NULL AND foreign_sell_vol IS NOT NULL THEN (foreign_buy_vol - foreign_sell_vol) * (value / volume) ELSE 0 END)";

/// Today's value against the average of the (up to 20) sessions before it; `hist` is newest first. None with fewer than 10 earlier ones.
pub fn against_usual(hist: &[f64]) -> Option<f64> {
    let (today, prior) = hist.split_first()?;
    let prior: Vec<f64> = prior
        .iter()
        .take(VALUE_SESSIONS)
        .copied()
        .filter(|v| *v != 0.0)
        .collect();
    if *today == 0.0 || prior.len() < VALUE_MIN_SESSIONS {
        return None;
    }
    change(Some(*today), Some(prior.iter().sum::<f64>() / prior.len() as f64))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Filing {
    pub ticker: String,
    pub date: String,
    pub title: String,
    pub party: String,
    /// Filings of this stock, day and party in the whole table.
    pub n: String,
}

/// One line per stock, day and reporting party (the party, or the title when none was parsed); rows come newest first.
pub fn fold(rows: Vec<Filing>) -> Vec<Filing> {
    let mut seen = BTreeSet::new();
    rows.into_iter()
        .filter(|f| {
            let party = if f.party.trim().is_empty() { &f.title } else { &f.party };
            seen.insert((f.ticker.clone(), f.date.clone(), party.trim().to_uppercase()))
        })
        .collect()
}

pub fn action_word(code: &str) -> String {
    match code {
        "cash_dividend" => "Cash dividend".into(),
        "stock_dividend" => "Stock dividend".into(),
        "rights" => "Rights issue".into(),
        "merger" => "Merger".into(),
        "share_count_change" => "Share count change".into(),
        "stock_split" => "Stock split".into(),
        "reverse_split" => "Reverse split".into(),
        "warrant" => "Warrant".into(),
        other => {
            let s = other.replace('_', " ");
            let mut c = s.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

/// KSEI writes a cash dividend as a bare number (rupiah per share); anything else is shown as written.
pub fn action_detail(kind: &str, exercise: &str, proceed: &str) -> String {
    let d = if proceed.is_empty() { exercise } else { proceed }.trim();
    let plain = !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
    if kind == "cash_dividend" && plain {
        if d.replace(',', "").parse::<f64>() == Ok(0.0) {
            return "No rupiah amount in the schedule".into();
        }
        return format!("Rp {d} per share");
    }
    if d.is_empty() {
        "-".into()
    } else {
        d.into()
    }
}

fn stock_link(t: &str) -> Cell {
    Cell::link(&format!("/stock/{t}"), t)
}

fn composite(src: &mut dyn Source, session: &str) -> Result<String, String> {
    let r = q(src, &format!("SELECT session_date::text, close::float8 FROM index_bars WHERE index_code = 'COMPOSITE' AND session_date <= DATE '{session}' AND close > 0 ORDER BY session_date DESC LIMIT {}", MONTH + 1))?;
    let Some(first) = r.first() else {
        return Ok(tile("Jakarta Composite", "-", "no index data"));
    };
    let closes = r.iter().map(|x| num(&x[1])).collect::<Result<Vec<_>, _>>()?;
    let mut notes = Vec::new();
    for (n, word) in [(1, "day"), (SHORT, "5 sessions"), (MONTH, "1 month")] {
        if let Some(c) = change(closes[0], closes.get(n).copied().flatten()) {
            notes.push(format!("{word} {:+.2}%", c * 100.0));
        }
    }
    // the index feed can fail on a day the price feed worked: say which day the close belongs to
    let day = text(&first[0]);
    if day != session {
        notes.push(format!("close of {day}"));
    }
    Ok(tile("Jakarta Composite", &thousands(closes[0]), &notes.join(", ")))
}

pub fn headline(src: &mut dyn Source, session: &str) -> Result<String, String> {
    let mut cells = vec![composite(src, session)?];
    let b = q(src, &format!("SELECT count(*) FILTER (WHERE close > prev), count(*) FILTER (WHERE close < prev), count(*) FILTER (WHERE close = prev), sum(value)::float8 FROM price_bars WHERE session_date = DATE '{session}' AND prev > 0 AND close > 0 AND value > 0"))?;
    if let Some(r) = b.first() {
        cells.push(tile(
            "Stocks up / down / flat",
            &format!("{} / {} / {}", text(&r[0]), text(&r[1]), text(&r[2])),
            &format!("{} traded", rp(num(&r[3])?, false)),
        ));
    }
    let f = q(src, &format!("SELECT sum({NFF})::float8, (sum({NFF}) FILTER (WHERE value > {LIQUID}))::float8 FROM price_bars WHERE session_date = DATE '{session}'"))?;
    if let Some(net) = f.first().map(|r| num(&r[0])).transpose()?.flatten() {
        let five = q(src, &format!("SELECT count(DISTINCT session_date), sum({NFF})::float8 FROM price_bars WHERE session_date IN (SELECT session_date FROM index_bars WHERE index_code = 'COMPOSITE' AND session_date <= DATE '{session}' AND close > 0 ORDER BY session_date DESC LIMIT {SHORT})"))?;
        let mut note = format!("liquid stocks {}", rp(num(&f[0][1])?, true));
        if let Some(r) = five.first().filter(|r| text(&r[0]) == SHORT.to_string()) {
            note.push_str(&format!(", {SHORT} sessions {}", rp(num(&r[1])?, true)));
        }
        cells.push(tile("Foreign net, market", &rp(Some(net), true), &note));
    }
    let hist = q(src, &format!("SELECT session_date::text, sum(value)::float8 FROM price_bars WHERE session_date <= DATE '{session}' AND session_date > DATE '{session}' - 45 AND prev > 0 AND close > 0 AND value > 0 GROUP BY session_date ORDER BY session_date DESC LIMIT {}", VALUE_SESSIONS + 1))?;
    if hist.first().is_some_and(|r| text(&r[0]) == session) {
        let values = hist
            .iter()
            .map(|r| num(&r[1]).map(|v| v.unwrap_or(0.0)))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(c) = against_usual(&values) {
            cells.push(tile(
                "Traded value against the usual",
                &format!("{:+.0}%", c * 100.0),
                "average of the 20 sessions before",
            ));
        }
    }
    Ok(tiles(&cells))
}

fn flow_list(src: &mut dyn Source, session: &str, inflow: bool) -> Result<String, String> {
    let (side, order) = if inflow { (">", "DESC") } else { ("<", "ASC") };
    // the window of the second column is the 5 exchange sessions before this one; a stock without a bar on each of them has no figure
    let r = q(src, &format!("WITH before AS (SELECT session_date FROM trading_calendar WHERE session_date < DATE '{session}' ORDER BY session_date DESC LIMIT {SHORT}), \
w AS (SELECT ticker, sum({NFF}) AS net FROM price_bars WHERE session_date IN (SELECT session_date FROM before) GROUP BY ticker HAVING count(*) = {SHORT}) \
SELECT d.ticker, d.close::float8, d.prev::float8, d.value::float8, d.net::float8, w.net::float8 FROM (SELECT ticker, close, prev, value, {NFF} AS net FROM price_bars WHERE session_date = DATE '{session}' AND value > {LIQUID}) d \
LEFT JOIN w USING (ticker) WHERE d.net {side} 0 ORDER BY d.net {order}, d.ticker LIMIT {LIST_SIZE}"))?;
    let mut body = Vec::new();
    for x in &r {
        let (close, prev) = (num(&x[1])?, num(&x[2])?);
        body.push(vec![
            stock_link(&text(&x[0])),
            Cell::text(&thousands(close)),
            pct(change(close, prev)),
            Cell::text(&rp(num(&x[3])?, false)),
            Cell::text(&rp(num(&x[4])?, true)),
            Cell::text(&rp(num(&x[5])?, true)),
        ]);
    }
    Ok(format!(
        "<h2>{}</h2>{}",
        if inflow {
            "Largest foreign net inflow (liquid stocks)"
        } else {
            "Largest foreign net outflow (liquid stocks)"
        },
        table(
            &[
                "Stock",
                "Price",
                "Day",
                "Value",
                "Foreign, session",
                "Foreign, 5 sessions before"
            ],
            &body
        )
    ))
}

fn filings(src: &mut dyn Source, filter: &str, limit: usize) -> Result<Vec<Filing>, String> {
    let party = "upper(coalesce(nullif(btrim(%.party), ''), btrim(%.title), ''))";
    let (f, g) = (party.replace('%', "f"), party.replace('%', "g"));
    Ok(q(src, &format!("SELECT f.ticker, f.filed_date::text, f.title, f.party, (SELECT count(*) FROM disclosure_filings g WHERE g.ticker = f.ticker AND g.filed_date = f.filed_date AND {g} = {f}) FROM disclosure_filings f {filter} ORDER BY f.filed_at DESC LIMIT {limit}"))?
        .iter()
        .map(|r| Filing { ticker: text(&r[0]), date: text(&r[1]), title: text(&r[2]), party: text(&r[3]), n: text(&r[4]) })
        .collect())
}

fn filing_table(rows: &[Filing]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|f| {
            vec![
                stock_link(&f.ticker),
                Cell::text(&f.date),
                Cell::text(if f.party.is_empty() { &f.title } else { &f.party }),
                Cell::text(&f.n),
            ]
        })
        .collect();
    table(&["Stock", "Date", "Reported by", "Filings that day"], &body)
}

fn halt_table(rows: &[Vec<Option<String>>]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                stock_link(&text(&r[0])),
                Cell::text(&text(&r[1])),
                Cell::text(if text(&r[3]) == "t" { "Halt" } else { "Reopening" }),
                Cell::text(&text(&r[2])),
            ]
        })
        .collect();
    table(&["Stock", "Date", "Kind", "Notice"], &body)
}

fn hsc_table(rows: &[Vec<Option<String>>]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                stock_link(&text(&r[0])),
                Cell::text(&text(&r[2])),
                Cell::text(&text(&r[1])),
                Cell::text(&text(&r[3])),
            ]
        })
        .collect();
    table(&["Stock", "Date", "Change", "Notice"], &body)
}

fn events(src: &mut dyn Source, session: &str) -> Result<String, String> {
    let on = fold(filings(
        src,
        &format!("WHERE f.filed_date = DATE '{session}'"),
        SESSION_FEED,
    )?);
    let newest = filings(src, "", FEED)?;
    let other: Vec<Filing> = fold(newest).into_iter().filter(|f| f.date != session).collect();
    let halt_sql = "SELECT ticker, filed_date::text, title, is_halt::text FROM trading_halts";
    let halt = |src: &mut dyn Source, filter: &str, n: usize| {
        q(src, &format!("{halt_sql} {filter} ORDER BY filed_at DESC LIMIT {n}"))
    };
    let mut halts_on = halt(src, &format!("WHERE filed_date = DATE '{session}'"), SESSION_FEED)?;
    let mut halts_other = halt(src, "", FEED)?;
    halts_other.retain(|r| text(&r[1]) != session);
    let hsc_sql = "SELECT ticker, action, event_at::date::text, description FROM hsc_events";
    let hsc = |src: &mut dyn Source, filter: &str, n: usize| {
        q(src, &format!("{hsc_sql} {filter} ORDER BY event_at DESC LIMIT {n}"))
    };
    let hsc_on = hsc(
        src,
        &format!("WHERE event_at >= DATE '{session}' AND event_at < DATE '{session}' + 1"),
        SESSION_FEED,
    )?;
    let mut hsc_other = hsc(src, "", FEED)?;
    hsc_other.retain(|r| text(&r[2]) != session);
    // `is_halt::text` gives true / false
    for r in halts_on.iter_mut().chain(halts_other.iter_mut()) {
        r[3] = r[3].as_deref().map(|v| if v == "true" { "t" } else { "f" }.to_string());
    }
    let mut s = format!("<h2>Exchange events dated {}</h2>", esc(session));
    s.push_str(&format!(
        "<h3>Ownership filings</h3>{}<h3>Trading halts</h3>{}<h3>High shareholding concentration</h3>{}",
        filing_table(&on),
        halt_table(&halts_on),
        hsc_table(&hsc_on)
    ));
    s.push_str(&details(
        "The newest events from other days",
        &format!(
            "<h3>Ownership filings</h3>{}<h3>Trading halts</h3>{}<h3>High shareholding concentration</h3>{}",
            filing_table(&other),
            halt_table(&halts_other),
            hsc_table(&hsc_other)
        ),
    ));
    Ok(s)
}

fn actions(src: &mut dyn Source, session: &str, upcoming: bool) -> Result<String, String> {
    let (cmp, order, limit) = if upcoming {
        (">=", "ex_date", UPCOMING)
    } else {
        ("<", "ex_date DESC", RECENT)
    };
    // KSEI's schedule covers securities that never trade on the exchange: keep only codes with a price bar
    let r = q(src, &format!("SELECT ticker, ex_date::text, type, coalesce(exercise_ratio, ''), coalesce(proceed_ratio, '') FROM corp_actions a WHERE ex_date {cmp} DATE '{session}' AND EXISTS (SELECT 1 FROM price_bars p WHERE p.ticker = a.ticker) ORDER BY {order}, ticker LIMIT {}", limit * 3))?;
    let mut seen = BTreeSet::new();
    let body: Vec<Vec<Cell>> = r
        .iter()
        .filter(|x| seen.insert((text(&x[0]), text(&x[1]), text(&x[2]))))
        .take(limit)
        .map(|x| {
            vec![
                stock_link(&text(&x[0])),
                Cell::text(&text(&x[1])),
                Cell::text(&action_word(&text(&x[2]))),
                Cell::text(&action_detail(&text(&x[2]), &text(&x[3]), &text(&x[4]))),
            ]
        })
        .collect();
    Ok(table(&["Stock", "Ex-date", "Action", "Detail"], &body))
}

fn idle(src: &mut dyn Source, session: &str) -> Result<String, String> {
    let r = q(src, &format!(
        "WITH w AS (SELECT ticker, session_date, volume FROM price_bars WHERE session_date <= DATE '{session}' AND session_date > DATE '{session}' - {IDLE_WINDOW_DAYS}), \
lt AS (SELECT ticker, max(session_date) FILTER (WHERE volume > 0) AS last_traded FROM w GROUP BY ticker), sess AS MATERIALIZED (SELECT DISTINCT session_date FROM w) \
SELECT p.ticker, lt.last_traded::text, (SELECT count(*) FROM sess WHERE lt.last_traded IS NOT NULL AND sess.session_date > lt.last_traded), h.filed_date::text, h.is_halt::text \
FROM w p JOIN lt ON lt.ticker = p.ticker LEFT JOIN LATERAL (SELECT filed_date, is_halt FROM trading_halts t WHERE t.ticker = p.ticker AND t.filed_date <= DATE '{session}' ORDER BY filed_date DESC, filed_at DESC LIMIT 1) h ON true \
WHERE p.session_date = DATE '{session}' AND coalesce(p.volume, 0) = 0 ORDER BY lt.last_traded DESC NULLS LAST, p.ticker"
    ))?;
    let mut older = 0;
    let mut body = Vec::new();
    for x in &r {
        if x[1].is_none() {
            older += 1;
            continue;
        }
        let n: i64 = text(&x[2]).parse().unwrap_or(0);
        if n < IDLE_MIN {
            continue;
        }
        let notice = match &x[3] {
            None => "No notice in our data".to_string(),
            Some(d) if x[4].as_deref() == Some("true") => format!("Halt notice {d}"),
            Some(d) => format!("Reopening notice {d}"),
        };
        body.push(vec![
            stock_link(&text(&x[0])),
            Cell::text(&text(&x[1])),
            Cell::text(&n.to_string()),
            Cell::text(&notice),
        ]);
    }
    let more = body.len().saturating_sub(IDLE_SHOWN);
    body.truncate(IDLE_SHOWN);
    Ok(format!(
        "<h2>Not traded for {IDLE_MIN} sessions or more</h2><p class=\"mute\">An estimate from price rows with volume 0: a suspended, a very quiet and a delisted stock look the same. {more} more not shown; {older} had no trade at all in about six months.</p>{}",
        table(&["Stock", "Last traded", "Sessions idle", "Notice"], &body)
    ))
}

pub fn view(src: &mut dyn Source) -> Result<String, String> {
    let r = q(src, "SELECT max(session_date)::text FROM price_bars")?;
    let Some(session) = r.first().and_then(|r| r[0].clone()) else {
        return Ok("<p class=\"mute\">No price bars in this database.</p>".into());
    };
    let mut s = format!(
        "<p class=\"mute\">Session {}. End of day, not live. Gainers, losers and most traded are in <a href=\"/screener?tab=movers\">Screener, Price movers</a>.</p>",
        esc(&session)
    );
    s.push_str(&headline(src, &session)?);
    s.push_str(&flow_list(src, &session, true)?);
    s.push_str(&flow_list(src, &session, false)?);
    s.push_str(&events(src, &session)?);
    s.push_str(&format!(
        "<h2>Corporate actions still to come</h2>{}<h2>The last few done</h2>{}",
        actions(src, &session, true)?,
        actions(src, &session, false)?
    ));
    s.push_str(&idle(src, &session)?);
    s.push_str(&details("How to read", "<p>Foreign net is IDX's account domicile figure (shares bought minus sold times the day's average price). Events are as the exchange and KSEI published them. IPOs and new listings are not shown: there is no feed for them. Nothing here is a forecast or a signal.</p>"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_value_needs_ten_earlier_sessions() {
        let mut h = vec![150.0];
        h.extend([100.0; 9]);
        assert_eq!(against_usual(&h), None);
        h.push(100.0);
        assert!((against_usual(&h).unwrap() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn filings_fold_by_stock_day_and_party() {
        let f = |t: &str, d: &str, title: &str, party: &str| Filing {
            ticker: t.into(),
            date: d.into(),
            title: title.into(),
            party: party.into(),
            n: "1".into(),
        };
        let out = fold(vec![
            f("A", "1", "t", "Budi"),
            f("A", "1", "u", " BUDI "),
            f("A", "2", "t", "Budi"),
            f("A", "1", "Other", ""),
        ]);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn corporate_action_words_and_details() {
        assert_eq!(action_word("cash_dividend"), "Cash dividend");
        assert_eq!(action_word("bonus_shares"), "Bonus shares");
        assert_eq!(action_detail("cash_dividend", "1", "55"), "Rp 55 per share");
        assert_eq!(
            action_detail("cash_dividend", "1", "0"),
            "No rupiah amount in the schedule"
        );
        assert_eq!(action_detail("rights", "5 : 1", ""), "5 : 1");
        assert_eq!(action_detail("rights", "", ""), "-");
    }
}
