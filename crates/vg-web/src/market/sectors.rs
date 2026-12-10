//! Tab "Sectors": a relative-rotation view of the IDX-IC sectors against the Composite, or of one sector's most liquid stocks against their
//! sector index. Rules of `rotation.py` (an approximation of the relative rotation graph, not the proprietary formula):
//! RS = close / benchmark close; RS-Ratio = 100 x RS / its average; RS-Momentum = 100 x RS-Ratio / its average.

use super::{num, param, q, text};
use crate::esc;
use crate::ui::{details, table, Cell};
use std::collections::BTreeMap;
use vg_db::Source;

/// (sector index, sector name as stored in `tickers.sector`, English name).
const SECTORS: [(&str, &str, &str); 11] = [
    ("IDXENERGY", "Energi", "Energy"),
    ("IDXBASIC", "Barang Baku", "Basic Materials"),
    ("IDXINDUST", "Perindustrian", "Industrials"),
    ("IDXNONCYC", "Barang Konsumen Primer", "Consumer Non-Cyclicals"),
    ("IDXCYCLIC", "Barang Konsumen Non-Primer", "Consumer Cyclicals"),
    ("IDXHEALTH", "Kesehatan", "Healthcare"),
    ("IDXFINANCE", "Keuangan", "Financials"),
    ("IDXPROPERT", "Properti & Real Estat", "Properties & Real Estate"),
    ("IDXTECHNO", "Teknologi", "Technology"),
    ("IDXINFRA", "Infrastruktur", "Infrastructures"),
    ("IDXTRANS", "Transportasi & Logistik", "Transportation & Logistics"),
];
const TAIL_DEFAULT: usize = 5;
const MAX_STOCKS: usize = 25;
const LIQUID: f64 = vg_core::technical::params::LIQUID_VALUE_IDR;
const HISTORY_DAYS: i64 = 330;
const LIQUIDITY_SESSIONS: usize = 20;

/// A close on a day; `week` is the ISO year and week of the day.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub day: String,
    pub week: String,
    pub close: f64,
}

/// The last bar of each ISO week.
pub fn weekly(series: &[Bar]) -> Vec<Bar> {
    let mut last: BTreeMap<&str, &Bar> = BTreeMap::new();
    for b in series {
        last.insert(&b.week, b);
    }
    last.into_values().cloned().collect()
}

fn sma(v: &[f64], n: usize) -> Vec<Option<f64>> {
    let mut run = 0.0;
    v.iter()
        .enumerate()
        .map(|(i, x)| {
            run += x;
            if i >= n {
                run -= v[i - n];
            }
            (i + 1 >= n).then(|| run / n as f64)
        })
        .collect()
}

/// The last `tail` (RS-Ratio, RS-Momentum) points on the days both series have; None when there is not enough history for a full tail.
pub fn points(series: &[Bar], bench: &[Bar], l_ratio: usize, l_mom: usize, tail: usize) -> Option<Vec<(f64, f64)>> {
    let b: BTreeMap<&str, f64> = bench.iter().map(|x| (x.day.as_str(), x.close)).collect();
    let rs: Vec<f64> = series
        .iter()
        .filter_map(|x| b.get(x.day.as_str()).map(|c| x.close / c))
        .collect();
    if rs.len() + 2 < l_ratio + l_mom + tail {
        return None;
    }
    let ratio: Vec<f64> = rs
        .iter()
        .zip(sma(&rs, l_ratio))
        .filter_map(|(r, m)| m.filter(|m| *m != 0.0).map(|m| 100.0 * r / m))
        .collect();
    let pts: Vec<(f64, f64)> = ratio
        .iter()
        .zip(sma(&ratio, l_mom))
        .filter_map(|(r, m)| m.filter(|m| *m != 0.0).map(|m| (*r, 100.0 * r / m)))
        .collect();
    (pts.len() >= tail).then(|| pts[pts.len() - tail..].to_vec())
}

pub fn quadrant(x: f64, y: f64) -> &'static str {
    match (x >= 100.0, y >= 100.0) {
        (true, true) => "Outperform",
        (true, false) => "Weakening",
        (false, true) => "Improving",
        (false, false) => "Underperform",
    }
}

const QUADRANTS: [&str; 4] = ["Outperform", "Improving", "Weakening", "Underperform"];

struct Item {
    label: String,
    short: String,
    href: Option<String>,
    pts: Vec<(f64, f64)>,
}

/// (label, name on the chart, link, closes) of one drawable series.
type Series = (String, String, Option<String>, Vec<Bar>);

fn color(quad: &str) -> &'static str {
    match quad {
        "Outperform" => "var(--good)",
        "Improving" => "var(--accent)",
        "Weakening" => "var(--warn)",
        _ => "var(--bad)",
    }
}

/// Scatter of the tails around (100, 100); the newest point of each is the big dot with its name.
fn chart(items: &[Item]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let all: Vec<(f64, f64)> = items.iter().flat_map(|i| i.pts.iter().copied()).collect();
    let half = |f: fn(&(f64, f64)) -> f64| all.iter().map(|p| (f(p) - 100.0).abs()).fold(0.5, f64::max) * 1.08;
    let (hx, hy) = (half(|p| p.0), half(|p| p.1));
    let (w, h) = (960.0, 520.0);
    let x = |v: f64| w / 2.0 + (v - 100.0) / hx * (w / 2.0 - 40.0);
    let y = |v: f64| h / 2.0 - (v - 100.0) / hy * (h / 2.0 - 24.0);
    let mut s = format!("<svg class=\"chart\" width=\"100%\" viewBox=\"0 0 {w} {h}\" role=\"img\"><line x1=\"0\" x2=\"{w}\" y1=\"{0}\" y2=\"{0}\" stroke=\"currentColor\" stroke-opacity=\".3\"/><line y1=\"0\" y2=\"{h}\" x1=\"{1}\" x2=\"{1}\" stroke=\"currentColor\" stroke-opacity=\".3\"/>", h / 2.0, w / 2.0);
    for (name, tx, ty, anchor) in [
        ("Outperform", w - 6.0, 16.0, "end"),
        ("Improving", 6.0, 16.0, "start"),
        ("Weakening", w - 6.0, h - 8.0, "end"),
        ("Underperform", 6.0, h - 8.0, "start"),
    ] {
        s.push_str(&format!(
            "<text x=\"{tx}\" y=\"{ty}\" text-anchor=\"{anchor}\" fill=\"{}\" font-size=\"13\">{name}</text>",
            color(name)
        ));
    }
    for it in items {
        let Some(&(lx, ly)) = it.pts.last() else { continue };
        let c = color(quadrant(lx, ly));
        let line: Vec<String> = it.pts.iter().map(|p| format!("{:.1},{:.1}", x(p.0), y(p.1))).collect();
        s.push_str(&format!(
            "<polyline fill=\"none\" stroke=\"{c}\" stroke-opacity=\".55\" stroke-width=\"1.4\" points=\"{}\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"{c}\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"currentColor\" font-size=\"11\">{}</text>",
            line.join(" "),
            x(lx),
            y(ly),
            x(lx) + 6.0,
            y(ly) - 4.0,
            esc(&it.short)
        ));
    }
    s.push_str("</svg>");
    s
}

fn bars(rows: &[Vec<Option<String>>]) -> Result<BTreeMap<String, Vec<Bar>>, String> {
    let mut out: BTreeMap<String, Vec<Bar>> = BTreeMap::new();
    for r in rows {
        if let Some(close) = num(&r[3])?.filter(|c| *c > 0.0) {
            out.entry(text(&r[0])).or_default().push(Bar {
                day: text(&r[1]),
                week: text(&r[2]),
                close,
            });
        }
    }
    Ok(out)
}

fn index_sql(codes: &str, latest: &str) -> String {
    format!("SELECT index_code, session_date::text, to_char(session_date, 'IYYY-IW'), close::float8 FROM index_bars WHERE index_code IN ({codes}) AND session_date >= DATE '{latest}' - {HISTORY_DAYS} ORDER BY index_code, session_date")
}

pub fn view(src: &mut dyn Source, query: &str) -> Result<String, String> {
    let latest = q(
        src,
        "SELECT max(session_date)::text FROM index_bars WHERE index_code = 'COMPOSITE'",
    )?;
    let Some(latest) = latest.first().and_then(|r| r[0].clone()) else {
        return Ok("<p class=\"mute\">No index data in this database.</p>".into());
    };
    let sector = param(query, "sector").and_then(|c| SECTORS.iter().find(|s| s.0 == c));
    let is_weekly = param(query, "freq") == Some("weekly");
    let tail = param(query, "tail")
        .and_then(|t| t.parse::<usize>().ok())
        .unwrap_or(TAIL_DEFAULT)
        .clamp(3, 15);
    let (l_ratio, l_mom) = if is_weekly { (10, 5) } else { (20, 10) };
    let freq = |b: Vec<Bar>| if is_weekly { weekly(&b) } else { b };

    let (bench, series): (Vec<Bar>, Vec<Series>) = match sector {
        None => {
            let codes: Vec<String> = SECTORS
                .iter()
                .map(|s| format!("'{}'", s.0))
                .chain(["'COMPOSITE'".to_string()])
                .collect();
            let mut all = bars(&q(src, &index_sql(&codes.join(","), &latest))?)?;
            let bench = all.remove("COMPOSITE").unwrap_or_default();
            let series = SECTORS
                .iter()
                .filter_map(|s| {
                    all.remove(s.0).map(|b| {
                        (
                            s.2.to_string(),
                            s.0.trim_start_matches("IDX").to_string(),
                            Some(format!("/market?tab=sectors&sector={}", s.0)),
                            b,
                        )
                    })
                })
                .collect();
            (bench, series)
        }
        Some(s) => {
            let bench = bars(&q(src, &index_sql(&format!("'{}'", s.0), &latest))?)?
                .remove(s.0)
                .unwrap_or_default();
            let r = q(src, &format!("SELECT b.ticker, b.session_date::text, to_char(b.session_date, 'IYYY-IW'), (b.close * coalesce(a.split_factor, 1))::float8, b.value::float8 FROM price_bars b JOIN tickers t ON t.ticker = b.ticker LEFT JOIN price_adj a ON a.session_date = b.session_date AND a.ticker = b.ticker WHERE t.sector = '{}' AND b.session_date >= DATE '{latest}' - {HISTORY_DAYS} AND b.close > 0 ORDER BY b.ticker, b.session_date", s.1))?;
            let mut values: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for x in &r {
                values.entry(text(&x[0])).or_default().push(num(&x[4])?.unwrap_or(0.0));
            }
            // the most liquid stocks only: average traded value over the last 20 sessions
            let mut liquid: Vec<(String, f64)> = values
                .into_iter()
                .map(|(t, v)| {
                    let recent = &v[v.len().saturating_sub(LIQUIDITY_SESSIONS)..];
                    (t, recent.iter().sum::<f64>() / recent.len() as f64)
                })
                .filter(|x| x.1 >= LIQUID)
                .collect();
            liquid.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            liquid.truncate(MAX_STOCKS);
            let mut all = bars(&r)?;
            let series = liquid
                .into_iter()
                .filter_map(|(t, _)| {
                    all.remove(&t)
                        .map(|b| (t.clone(), t.clone(), Some(format!("/stock/{t}")), b))
                })
                .collect();
            (bench, series)
        }
    };
    let bench = freq(bench);
    let (mut items, mut dropped) = (Vec::new(), Vec::new());
    for (label, short, href, b) in series {
        match points(&freq(b), &bench, l_ratio, l_mom, tail) {
            Some(pts) => items.push(Item {
                label,
                short,
                href,
                pts,
            }),
            None => dropped.push(label),
        }
    }
    let last = |i: &Item| i.pts.last().copied().unwrap_or((100.0, 100.0));
    items.sort_by(|a, b| {
        let rank = |i: &Item| QUADRANTS.iter().position(|q| *q == quadrant(last(i).0, last(i).1));
        rank(a)
            .cmp(&rank(b))
            .then(last(b).0.total_cmp(&last(a).0))
            .then(a.label.cmp(&b.label))
    });

    let base = format!(
        "/market?tab=sectors{}",
        sector.map_or(String::new(), |s| format!("&sector={}", s.0))
    );
    let chip = |href: String, label: &str, on: bool| {
        format!(
            "<a href=\"{}\"{}>{}</a>",
            esc(&href),
            if on { " class=\"on\"" } else { "" },
            esc(label)
        )
    };
    let fq = if is_weekly { "weekly" } else { "daily" };
    let mut s = String::from("<div class=\"tabs\">");
    s.push_str(&chip(
        format!("/market?tab=sectors&freq={fq}"),
        "All sectors",
        sector.is_none(),
    ));
    for x in SECTORS {
        s.push_str(&chip(
            format!("/market?tab=sectors&sector={}&freq={fq}", x.0),
            x.2,
            sector.is_some_and(|c| c.0 == x.0),
        ));
    }
    s.push_str("</div><div class=\"tabs\">");
    s.push_str(&chip(format!("{base}&freq=daily&tail={tail}"), "Daily", !is_weekly));
    s.push_str(&chip(format!("{base}&freq=weekly&tail={tail}"), "Weekly", is_weekly));
    for n in [3, 5, 10, 15] {
        s.push_str(&chip(
            format!("{base}&freq={fq}&tail={n}"),
            &format!("Tail {n}"),
            tail == n,
        ));
    }
    s.push_str("</div>");
    s.push_str(&format!(
        "<p class=\"mute\">Up to {}: {} against {}, averages of {l_ratio} and {l_mom} {}.</p>",
        esc(&latest),
        sector.map_or("sectors".to_string(), |x| format!("{} stocks", x.2)),
        sector.map_or("the Jakarta Composite".to_string(), |x| format!("the {} index", x.0)),
        if is_weekly { "weeks" } else { "sessions" }
    ));
    s.push_str(&chart(&items));
    let body: Vec<Vec<Cell>> = items
        .iter()
        .map(|i| {
            let (x, y) = last(i);
            let first = i.pts.first().copied().unwrap_or((x, y));
            vec![
                i.href
                    .as_ref()
                    .map_or(Cell::text(&i.label), |h| Cell::link(h, &i.label)),
                Cell::text(quadrant(x, y)),
                Cell::num(Some(x), 1),
                Cell::num(Some(y), 1),
                Cell::text(&format!("{:+.1}", x - first.0)),
                Cell::text(&format!("{:+.1}", y - first.1)),
            ]
        })
        .collect();
    s.push_str(&table(
        &[
            if sector.is_some() { "Stock" } else { "Sector" },
            "Quadrant",
            "RS-Ratio",
            "RS-Momentum",
            "Ratio over the tail",
            "Momentum over the tail",
        ],
        &body,
    ));
    if !dropped.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">Not enough history: {}.</p>",
            esc(&dropped.join(", "))
        ));
    }
    s.push_str(&details("How to read", "<p>Above 100 on RS-Ratio: stronger than its own recent norm against the benchmark. Above 100 on RS-Momentum: that strength is still rising. For one sector, only the stocks averaging at least Rp5B a day (up to 25) are shown, with splits adjusted. An approximation of the relative rotation graph. Descriptive, <b>not tested</b> as a signal.</p>"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(n: usize, f: impl Fn(usize) -> f64) -> Vec<Bar> {
        (0..n)
            .map(|i| Bar {
                day: format!("d{i:03}"),
                week: format!("w{:02}", i / 5),
                close: f(i),
            })
            .collect()
    }

    #[test]
    fn a_flat_ratio_sits_at_100_and_a_riser_is_above() {
        let bench = series(60, |_| 100.0);
        let flat = points(&series(60, |_| 50.0), &bench, 20, 10, 5).unwrap();
        assert!(flat
            .iter()
            .all(|p| (p.0 - 100.0).abs() < 1e-9 && (p.1 - 100.0).abs() < 1e-9));
        let up = points(&series(60, |i| 100.0 * 1.01f64.powi(i as i32)), &bench, 20, 10, 5).unwrap();
        assert!(up[4].0 > 100.0);
    }

    #[test]
    fn short_history_is_never_stretched() {
        let bench = series(40, |_| 100.0);
        assert!(points(&series(32, |_| 1.0), &bench, 20, 10, 5).is_none()); // needs 20 + 10 - 2 + 5 = 33
        assert!(points(&series(33, |_| 1.0), &bench, 20, 10, 5).is_some());
    }

    #[test]
    fn weekly_keeps_the_last_day_of_each_week() {
        let w = weekly(&series(12, |i| i as f64));
        assert_eq!(w.iter().map(|b| b.close).collect::<Vec<_>>(), [4.0, 9.0, 11.0]);
        assert_eq!(quadrant(100.0, 99.0), "Weakening");
        assert_eq!(quadrant(99.0, 100.0), "Improving");
    }
}
