//! Tab "Calendar": the days the exchange is open or closed, and the events on them. Rules of `tradingcal.py`: the closed weekdays the
//! exchange announced, the days that really traded (`trading_calendar`), and every other weekday expected open. A year without an
//! announced list is shown as unknown, never guessed.

use super::{param, q, text};
use crate::esc;
use crate::ui::{details, table, Cell};
use std::collections::{BTreeMap, BTreeSet};
use vg_db::Source;

/// Closed weekdays announced by the exchange (the dates of `tradeflow.NON_TRADING_DAYS`) with a name for display.
const HOLIDAYS: [(&str, &str); 42] = [
    ("2026-01-01", "New Year's Day"),
    ("2026-01-16", "Isra Mi'raj of the Prophet"),
    ("2026-02-16", "Chinese New Year (joint leave)"),
    ("2026-02-17", "Chinese New Year"),
    ("2026-03-18", "Day of Silence (joint leave)"),
    ("2026-03-19", "Day of Silence (Nyepi)"),
    ("2026-03-20", "Eid al-Fitr"),
    ("2026-03-23", "Eid al-Fitr (joint leave)"),
    ("2026-03-24", "Eid al-Fitr (joint leave)"),
    ("2026-04-03", "Good Friday"),
    ("2026-05-01", "Labour Day"),
    ("2026-05-14", "Ascension of Jesus Christ"),
    ("2026-05-15", "Ascension (joint leave)"),
    ("2026-05-27", "Eid al-Adha"),
    ("2026-05-28", "Eid al-Adha (joint leave)"),
    ("2026-06-01", "Pancasila Day"),
    ("2026-06-16", "Islamic New Year"),
    ("2026-08-17", "Independence Day"),
    ("2026-08-25", "Prophet Muhammad's birthday"),
    ("2026-12-24", "Christmas (joint leave)"),
    ("2026-12-25", "Christmas"),
    ("2026-12-31", "Last day of the year (exchange closed)"),
    ("2027-01-01", "New Year's Day"),
    ("2027-01-05", "Isra Mi'raj of the Prophet"),
    ("2027-02-05", "Chinese New Year (joint leave)"),
    ("2027-03-08", "Day of Silence (Nyepi)"),
    ("2027-03-09", "Eid al-Fitr (joint leave)"),
    ("2027-03-10", "Eid al-Fitr"),
    ("2027-03-11", "Eid al-Fitr"),
    ("2027-03-12", "Eid al-Fitr (joint leave)"),
    ("2027-03-15", "Eid al-Fitr (joint leave)"),
    ("2027-03-25", "Good Friday (joint leave)"),
    ("2027-03-26", "Good Friday"),
    ("2027-05-06", "Ascension of Jesus Christ"),
    ("2027-05-17", "Eid al-Adha"),
    ("2027-05-18", "Eid al-Adha (joint leave)"),
    ("2027-05-19", "Vesak (joint leave)"),
    ("2027-05-20", "Vesak"),
    ("2027-06-01", "Pancasila Day"),
    ("2027-08-17", "Independence Day"),
    ("2027-12-24", "Christmas (joint leave)"),
    ("2027-12-31", "Last day of the year (exchange closed)"),
];
/// (key, label, short) in the order drawn. "ex" is a KSEI ex-date; the others are the day IDX published an announcement.
const GROUPS: [(&str, &str, &str); 8] = [
    ("ex", "Ex-date", "Ex"),
    ("buyback", "Buyback", "BB"),
    ("public_expose", "Public expose", "PE"),
    ("rups", "RUPS", "RUPS"),
    ("stock_split", "Stock split", "Split"),
    ("private_placement", "Private placement", "PP"),
    ("rights_issue", "Rights issue (announced)", "RI"),
    ("capital", "Capital increase", "Cap"),
];
const TICKERS_SHOWN: usize = 14;

/// The calendar group of an announcement type; None for a type the calendar does not draw.
pub fn group_of(event_type: &str) -> Option<&'static str> {
    GROUPS.iter().skip(1).map(|g| g.0).find(|g| event_type.starts_with(g))
}

fn holiday(day: &str) -> Option<&'static str> {
    HOLIDAYS.iter().find(|h| h.0 == day).map(|h| h.1)
}

/// weekend, holiday, traded, open (a weekday still to come), missing (a past weekday with no session and no announced holiday) or unknown.
pub fn state(day: &str, isodow: u8, traded: bool, today: &str, first_traded: &str) -> &'static str {
    let loaded = day.starts_with("2026") || day.starts_with("2027");
    if isodow > 5 {
        "weekend"
    } else if holiday(day).is_some() {
        "holiday"
    } else if traded {
        "traded"
    } else if !loaded || day < first_traded {
        "unknown"
    } else if day >= today {
        "open"
    } else {
        "missing"
    }
}

/// `YYYY-MM` between 2020 and 2035, else None.
pub fn month_of(raw: &str) -> Option<(i32, u32)> {
    let (y, m) = raw.split_once('-')?;
    if y.len() != 4 || m.len() != 2 {
        return None;
    }
    let (y, m): (i32, u32) = (y.parse().ok()?, m.parse().ok()?);
    ((2020..=2035).contains(&y) && (1..=12).contains(&m)).then_some((y, m))
}

fn shift((y, m): (i32, u32), n: i32) -> (i32, u32) {
    let i = y * 12 + m as i32 - 1 + n;
    (i.div_euclid(12), i.rem_euclid(12) as u32 + 1)
}

type DayEvents = BTreeMap<String, BTreeMap<&'static str, BTreeSet<String>>>;

pub fn view(src: &mut dyn Source, query: &str) -> Result<String, String> {
    let r = q(src, "SELECT (now() AT TIME ZONE 'Asia/Jakarta')::date::text")?;
    let today = r.first().map(|r| text(&r[0])).unwrap_or_default();
    let month = param(query, "month")
        .and_then(month_of)
        .or_else(|| today.get(..7).and_then(month_of))
        .ok_or("no date")?;
    let first = format!("{:04}-{:02}-01", month.0, month.1);
    // the grid: whole weeks, Monday first, covering the month
    let days = q(src, &format!("SELECT d::date::text, extract(isodow FROM d)::text FROM generate_series(DATE '{first}' - (extract(isodow FROM DATE '{first}')::int - 1), (DATE '{first}' + interval '1 month - 1 day')::date + (7 - extract(isodow FROM (DATE '{first}' + interval '1 month - 1 day'))::int), interval '1 day') AS d ORDER BY 1"))?;
    let r = q(src, "SELECT min(session_date)::text FROM trading_calendar")?;
    let first_traded = r.first().map(|r| text(&r[0])).unwrap_or_default();
    let in_month = format!("BETWEEN DATE '{first}' AND (DATE '{first}' + interval '1 month - 1 day')::date");
    let traded: BTreeSet<String> = q(
        src,
        &format!("SELECT session_date::text FROM trading_calendar WHERE session_date {in_month}"),
    )?
    .iter()
    .map(|r| text(&r[0]))
    .collect();

    let mut events: DayEvents = BTreeMap::new();
    for x in q(src, &format!("SELECT ex_date::text, ticker FROM corp_actions a WHERE ex_date {in_month} AND source = 'ksei_ca_schedule' AND type IN ('cash_dividend', 'rights', 'stock_dividend', 'bonus') AND EXISTS (SELECT 1 FROM price_bars p WHERE p.ticker = a.ticker)"))? {
        events.entry(text(&x[0])).or_default().entry("ex").or_default().insert(text(&x[1]).trim().to_string());
    }
    for x in q(
        src,
        &format!("SELECT announced_date::text, ticker, event_type FROM corp_events WHERE announced_date {in_month}"),
    )? {
        let (day, ticker) = (text(&x[0]), text(&x[1]).trim().to_string());
        if let Some(g) = group_of(&text(&x[2])) {
            if !ticker.is_empty() {
                events.entry(day).or_default().entry(g).or_default().insert(ticker);
            }
        }
    }

    let (prev, next) = (shift(month, -1), shift(month, 1));
    let link = |m: (i32, u32), label: &str| {
        format!(
            "<a href=\"/market?tab=calendar&amp;month={:04}-{:02}\">{label}</a>",
            m.0, m.1
        )
    };
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut s = format!(
        "<div class=\"tabs\">{}<a class=\"on\" href=\"/market?tab=calendar\">{} {}</a>{}</div>",
        link(prev, "&larr; Previous"),
        NAMES[month.1 as usize - 1],
        month.0,
        link(next, "Next &rarr;")
    );
    s.push_str(&format!("<p class=\"mute\">Today (WIB) is {}.", esc(&today)));
    if let Some(n) = HOLIDAYS.iter().find(|h| h.0 >= today.as_str()) {
        s.push_str(&format!(" Next closed weekday: {} ({}).", n.0, esc(n.1)));
    }
    if month.0 != 2026 && month.0 != 2027 {
        s.push_str(" No holiday list is loaded for this year.");
    }
    s.push_str("</p><div class=\"scroll\"><table><tr>");
    for d in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
        s.push_str(&format!("<th>{d}</th>"));
    }
    s.push_str("</tr>");
    let mut gaps = Vec::new();
    for week in days.chunks(7) {
        s.push_str("<tr>");
        for x in week {
            let day = text(&x[0]);
            if day.get(..7) != first.get(..7) {
                s.push_str("<td></td>");
                continue;
            }
            let dow: u8 = text(&x[1]).parse().unwrap_or(0);
            let st = state(&day, dow, traded.contains(&day), &today, &first_traded);
            let note = match st {
                "holiday" => holiday(&day).unwrap_or("Closed").to_string(),
                "traded" => "traded".into(),
                "open" => "open".into(),
                "missing" => "no data".into(),
                _ => String::new(),
            };
            if st == "missing" {
                gaps.push(day.clone());
            }
            let marks: Vec<String> = GROUPS
                .iter()
                .filter_map(|g| {
                    events
                        .get(&day)
                        .and_then(|e| e.get(g.0))
                        .map(|t| format!("{} {}", g.2, t.len()))
                })
                .collect();
            let class = match st {
                "holiday" => "dn",
                "traded" | "open" => "",
                _ => "mute",
            };
            s.push_str(&format!(
                "<td><b{}>{}</b> <span class=\"{class}\">{}</span><br><small class=\"mute\">{}</small></td>",
                if day == today { " class=\"up\"" } else { "" },
                day.get(8..).unwrap_or(""),
                esc(&note),
                esc(&marks.join(" · "))
            ));
        }
        s.push_str("</tr>");
    }
    s.push_str("</table></div>");
    if !gaps.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">No session in our data on: {}. A gap in the data or an unannounced closure.</p>",
            esc(&gaps.join(", "))
        ));
    }
    let rows: Vec<Vec<Cell>> = events
        .iter()
        .flat_map(|(day, by)| {
            GROUPS.iter().filter_map(move |g| {
                by.get(g.0).map(|t| {
                    let mut names: Vec<&str> = t.iter().take(TICKERS_SHOWN).map(String::as_str).collect();
                    let more = t.len().saturating_sub(TICKERS_SHOWN);
                    let extra = format!("+{more} more");
                    if more > 0 {
                        names.push(&extra);
                    }
                    vec![
                        Cell::text(day),
                        Cell::text(g.1),
                        Cell::text(if g.0 == "ex" { "Ex-date" } else { "Announced" }),
                        Cell::text(&t.len().to_string()),
                        Cell::text(&names.join(", ")),
                    ]
                })
            })
        })
        .collect();
    s.push_str("<h2>Events of the month</h2>");
    s.push_str(&table(&["Date", "Event", "Date kind", "Stocks", "Codes"], &rows));
    let year = format!("{}", month.0);
    let closed: Vec<Vec<Cell>> = HOLIDAYS
        .iter()
        .filter(|h| h.0.starts_with(&year))
        .map(|h| vec![Cell::text(h.0), Cell::text(h.1)])
        .collect();
    s.push_str(&details(
        &format!("Closed weekdays of {year}"),
        &table(&["Date", "Reason"], &closed),
    ));
    s.push_str(&details("How to read", "<p>Ex-dates come from KSEI's schedule and are the dates the market uses. The other events are dated on the day IDX published the announcement, not the day of the meeting or action.</p>"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_states() {
        let st = |d: &str, dow, traded| state(d, dow, traded, "2026-12-10", "2020-01-02");
        assert_eq!(st("2026-12-12", 6, false), "weekend");
        assert_eq!(st("2026-12-25", 5, false), "holiday");
        assert_eq!(st("2026-12-09", 3, true), "traded");
        assert_eq!(st("2026-12-08", 2, false), "missing");
        assert_eq!(st("2026-12-14", 1, false), "open");
        assert_eq!(st("2028-03-01", 3, false), "unknown");
        assert_eq!(state("2026-01-02", 5, false, "2026-12-10", "2026-02-01"), "unknown");
    }

    #[test]
    fn months_and_groups() {
        assert_eq!(month_of("2026-12"), Some((2026, 12)));
        assert_eq!(month_of("2026-13"), None);
        assert_eq!(month_of("1999-01"), None);
        assert_eq!(month_of("x"), None);
        assert_eq!(shift((2026, 12), 1), (2027, 1));
        assert_eq!(shift((2026, 1), -1), (2025, 12));
        assert_eq!(group_of("buyback_plan"), Some("buyback"));
        assert_eq!(group_of("other"), None);
        assert!(HOLIDAYS.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
