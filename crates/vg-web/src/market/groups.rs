//! Tab "Groups": a hand-kept list of the listed companies of the large business groups, and how each group traded on the newest session.
//! The list is NOT official data (stock codes read on 2026-11-12 from the public conglomerate map of Sectors.app). Rules of `groups.py`.

use super::{change, num, param, pct, q, rp, text, thousands};
use crate::esc;
use crate::ui::{details, table, Cell};
use std::collections::BTreeMap;
use vg_db::Source;

pub const GROUPS: [(&str, &str, &[&str]); 8] = [
    (
        "astra",
        "Astra",
        &["ASII", "UNTR", "AALI", "AUTO", "ASGR", "HEAL", "HERO", "ACST", "ARKO"],
    ),
    (
        "salim",
        "Salim",
        &[
            "INDF", "ICBP", "SIMP", "LSIP", "IMAS", "PANI", "AMMN", "EMTK", "MEDC", "BRMS", "BUMI", "DEWA", "INET",
            "DCII", "MEGA", "JECC", "UNIC", "BINA", "IMJS", "FAST",
        ],
    ),
    (
        "sinarmas",
        "Sinarmas",
        &[
            "DSSA", "SMAR", "INKP", "TKIM", "BSDE", "DMAS", "DUTI", "SMMA", "SMDM", "GEMS", "LIFE", "PLIN", "BSIM",
            "EXCL", "PYFA",
        ],
    ),
    (
        "lippo",
        "Lippo",
        &[
            "LPKR", "LPCK", "LPPF", "SILO", "MLPL", "MLPT", "LPPS", "LPLI", "LPGI", "GMTD", "NOBU", "LPIN", "MPPA",
            "KBLV",
        ],
    ),
    (
        "bakrie",
        "Bakrie",
        &[
            "BUMI", "BRMS", "ENRG", "DEWA", "ELTY", "UNSP", "VKTR", "BTEL", "BNBR", "VIVA", "MDIA",
        ],
    ),
    (
        "djarum",
        "Djarum",
        &[
            "BBCA", "TOWR", "BELI", "SSIA", "ARKO", "DATA", "HEAL", "IBST", "SUPR", "RANC",
        ],
    ),
    (
        "barito",
        "Barito",
        &["BREN", "TPIA", "BRPT", "CUAN", "CDIA", "PTRO", "RATU", "SSIA"],
    ),
    (
        "mnc",
        "MNC",
        &["MNCN", "BMTR", "BHIT", "BCAP", "KPIG", "MSIN", "IPTV", "IATA", "BABP"],
    ),
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bar {
    pub close: Option<f64>,
    pub prev: Option<f64>,
    pub value: Option<f64>,
    pub shares: Option<f64>,
}

impl Bar {
    pub fn market_cap(&self) -> Option<f64> {
        match (self.close, self.shares) {
            (Some(c), Some(s)) if c > 0.0 && s > 0.0 => Some(c * s),
            _ => None,
        }
    }
    pub fn change(&self) -> Option<f64> {
        change(self.close.filter(|c| *c != 0.0), self.prev)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub n: usize,
    /// Members with both a change and a market value: what the weighted change covers.
    pub n_chg: usize,
    pub mcap: f64,
    pub value: f64,
    pub change: Option<f64>,
}

/// Totals of one group; the one-day change is weighted by market value. Shares held by two groups are counted in both.
pub fn summarize(members: &[&str], bars: &BTreeMap<String, Bar>) -> Summary {
    let rows: Vec<Bar> = members.iter().filter_map(|m| bars.get(*m).copied()).collect();
    let with: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|b| Some((b.change()?, b.market_cap()?)))
        .collect();
    let weight: f64 = with.iter().map(|x| x.1).sum();
    Summary {
        n: members.len(),
        n_chg: with.len(),
        mcap: rows.iter().filter_map(Bar::market_cap).sum(),
        value: rows.iter().filter_map(|b| b.value).sum(),
        change: (weight != 0.0).then(|| with.iter().map(|x| x.0 * x.1).sum::<f64>() / weight),
    }
}

fn money(v: f64) -> Cell {
    Cell::text(&rp((v != 0.0).then_some(v), false))
}

pub fn view(src: &mut dyn Source, query: &str) -> Result<String, String> {
    let r = q(src, "SELECT max(session_date)::text FROM price_bars")?;
    let Some(session) = r.first().and_then(|r| r[0].clone()) else {
        return Ok("<p class=\"mute\">No price bars in this database.</p>".into());
    };
    let codes: Vec<String> = GROUPS
        .iter()
        .flat_map(|g| g.2.iter().map(|c| format!("'{c}'")))
        .collect();
    let codes = codes.join(",");
    let mut bars = BTreeMap::new();
    for x in q(src, &format!("SELECT ticker, close::float8, prev::float8, value::float8, listed_shares::float8 FROM price_bars WHERE session_date = DATE '{session}' AND ticker IN ({codes})"))? {
        bars.insert(text(&x[0]), Bar { close: num(&x[1])?, prev: num(&x[2])?, value: num(&x[3])?, shares: num(&x[4])? });
    }
    let names: BTreeMap<String, String> = q(
        src,
        &format!("SELECT ticker, name FROM tickers WHERE ticker IN ({codes})"),
    )?
    .iter()
    .map(|x| (text(&x[0]), text(&x[1])))
    .collect();
    let mut all: Vec<(&str, &str, &[&str], Summary)> =
        GROUPS.iter().map(|g| (g.0, g.1, g.2, summarize(g.2, &bars))).collect();
    let sort = param(query, "sort")
        .filter(|s| ["name", "n", "mcap", "chg"].contains(s))
        .unwrap_or("value");
    all.sort_by(|a, b| match sort {
        "name" => a.1.cmp(b.1),
        "n" => b.3.n.cmp(&a.3.n),
        "mcap" => b.3.mcap.total_cmp(&a.3.mcap),
        "chg" => {
            a.3.change
                .is_none()
                .cmp(&b.3.change.is_none())
                .then(b.3.change.unwrap_or(0.0).total_cmp(&a.3.change.unwrap_or(0.0)))
        }
        _ => b.3.value.total_cmp(&a.3.value),
    });
    let mut s = format!("<p class=\"mute\">Session {}.</p><div class=\"tabs\">", esc(&session));
    for (k, l) in [
        ("value", "By traded value"),
        ("mcap", "Market value"),
        ("chg", "1-day change"),
        ("n", "Stocks"),
        ("name", "Name"),
    ] {
        s.push_str(&format!(
            "<a href=\"/market?tab=groups&amp;sort={k}\"{}>{l}</a>",
            if k == sort { " class=\"on\"" } else { "" }
        ));
    }
    s.push_str("</div>");
    let body: Vec<Vec<Cell>> = all
        .iter()
        .map(|g| {
            vec![
                Cell::link(&format!("/market?tab=groups&group={}&sort={sort}", g.0), g.1),
                Cell::text(&g.3.n.to_string()),
                money(g.3.mcap),
                money(g.3.value),
                pct(g.3.change),
                Cell::text(&format!("{} of {}", g.3.n_chg, g.3.n)),
            ]
        })
        .collect();
    s.push_str(&table(
        &[
            "Group",
            "Stocks",
            "Market value",
            "Traded value",
            "1-day change",
            "Covered by the change",
        ],
        &body,
    ));
    if let Some(g) = param(query, "group").and_then(|k| all.iter().find(|g| g.0 == k)) {
        let mut members: Vec<(&str, Bar)> =
            g.2.iter()
                .map(|c| (*c, bars.get(*c).copied().unwrap_or_default()))
                .collect();
        members.sort_by(|a, b| {
            b.1.market_cap()
                .unwrap_or(0.0)
                .total_cmp(&a.1.market_cap().unwrap_or(0.0))
        });
        let body: Vec<Vec<Cell>> = members
            .iter()
            .map(|(code, b)| {
                let others: Vec<&str> = GROUPS
                    .iter()
                    .filter(|o| o.0 != g.0 && o.2.contains(code))
                    .map(|o| o.1)
                    .collect();
                vec![
                    Cell::link(&format!("/stock/{code}"), code),
                    Cell::text(names.get(*code).map_or("", String::as_str)),
                    Cell::text(&thousands(b.close)),
                    pct(b.change()),
                    money(b.market_cap().unwrap_or(0.0)),
                    money(b.value.unwrap_or(0.0)),
                    Cell::text(&others.join(", ")),
                ]
            })
            .collect();
        s.push_str(&format!("<h2>{}</h2>", esc(g.1)));
        s.push_str(&table(
            &[
                "Stock",
                "Name",
                "Close",
                "Day",
                "Market value",
                "Traded value",
                "Also in",
            ],
            &body,
        ));
    }
    s.push_str(&details("How to read", "<p>The membership list is curated by hand from the conglomerate map of Sectors.app (codes only, read 2026-11-12). It is not official, \"affiliated\" includes minority stakes, and a group not listed here still exists. Market values of stocks in two groups are counted in both.</p>"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_is_weighted_by_market_value() {
        let bar = |close: f64, prev: f64, shares: f64| Bar {
            close: Some(close),
            prev: Some(prev),
            value: Some(1.0),
            shares: Some(shares),
        };
        let bars = BTreeMap::from([
            ("A".to_string(), bar(110.0, 100.0, 3.0)),
            ("B".to_string(), bar(100.0, 125.0, 1.0)),
        ]);
        let s = summarize(&["A", "B", "C"], &bars);
        assert_eq!((s.n, s.n_chg), (3, 2));
        assert_eq!((s.mcap, s.value), (430.0, 2.0));
        assert!((s.change.unwrap() - (0.1 * 330.0 - 0.2 * 100.0) / 430.0).abs() < 1e-12);
        assert_eq!(summarize(&["C"], &bars).change, None);
    }
}
