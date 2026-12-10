//! Page rendering: plain structs in, HTML string out.

use crate::esc;

pub struct Setup {
    pub ticker: String,
    pub close: Option<f64>,
    pub zone: Option<(f64, f64, f64, f64)>,
    pub bpi3: Option<f64>,
    pub overlap3: Option<usize>,
}

pub struct Home {
    pub banner: String,
    pub session: String,
    pub latest_price_date: String,
    pub tickers: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub setups: Vec<Setup>,
}

pub struct Ladder {
    pub code: String,
    pub name: String,
    pub val: Option<f64>,
    pub avg_price: Option<f64>,
}

/// (date, bpi3, overlap3, flow state)
pub type FlowDay = (String, Option<f64>, Option<usize>, String);

pub struct Stock {
    pub banner: String,
    pub ticker: String,
    pub session: String,
    pub liquid: bool,
    pub flow_state: String,
    pub bpi3: Option<f64>,
    pub overlap3: Option<usize>,
    pub trend: String,
    pub squeeze_recent: Option<bool>,
    pub breakout: Option<bool>,
    pub status: String,
    pub arms: (bool, bool, bool),
    pub close: Option<f64>,
    pub day_value: Option<f64>,
    pub zone: Option<(f64, f64, f64, f64)>,
    pub buyers: Vec<Ladder>,
    pub sellers: Vec<Ladder>,
    /// Newest first: (date, close, value).
    pub history: Vec<(String, Option<f64>, Option<f64>)>,
    /// Technical indicators of the session as (name, formatted value).
    pub indicators: Vec<(String, String)>,
    /// Newest first: (date, bpi3, overlap3, flow state).
    pub flow_history: Vec<FlowDay>,
    /// Consecutive sessions, up to the session shown, whose flow state was ACCUMULATING.
    pub streak: usize,
}

pub struct Run {
    pub session: String,
    pub status: String,
    pub rows: String,
    pub at: String,
}

pub struct Health {
    pub banner: String,
    pub latest_session: String,
    pub runs: Vec<Run>,
}

pub struct EvalPage {
    pub banner: String,
    pub registry_approved: bool,
    pub snapshots: usize,
    pub sessions: usize,
}

fn n(v: Option<f64>, d: usize) -> String {
    v.map_or("-".into(), |x| format!("{x:.d$}"))
}

fn b(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "yes",
        Some(false) => "no",
        None => "-",
    }
}

fn zone(z: Option<(f64, f64, f64, f64)>) -> String {
    z.map_or("-".into(), |(l, u, m, s)| {
        format!("{l:.0} to {u:.0} (mid {m:.0}), stop {s:.0}")
    })
}

pub fn shell(title: &str, banner: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{t} - Vektor Gauss v2 (local)</title>\
<style>body{{font:14px/1.4 sans-serif;margin:0;color:#222}}main{{max-width:960px;margin:0 auto;padding:12px}}\
.banner{{background:#a33;color:#fff;padding:6px 12px;font-weight:bold}}nav a{{margin-right:12px}}table{{border-collapse:collapse}}\
td,th{{border-bottom:1px solid #ddd;padding:3px 10px;text-align:right}}td:first-child,th:first-child{{text-align:left}}\
.note{{color:#666}}</style></head><body><div class=\"banner\">{bn}</div><main><nav><a href=\"/\">Today</a><a href=\"/eval\">Evaluation</a><a href=\"/health\">Health</a></nav>\
<h1>{t}</h1>{body}<p class=\"note\">Not tested: every figure here is a description of recorded state, not evidence of an edge. Read-only; no trade advice.</p></main></body></html>",
        t = esc(title),
        bn = esc(banner),
    )
}

pub fn home(h: &Home) -> String {
    let mut s = format!(
        "<p>Session <b>{}</b> ({} tickers). Latest price data: {}.</p><table><tr><th>Arm</th><th>Tickers</th></tr>\
<tr><td>A flow accumulating, liquid</td><td>{}</td></tr><tr><td>B PRIME</td><td>{}</td></tr><tr><td>C technical only</td><td>{}</td></tr></table>",
        esc(&h.session),
        h.tickers,
        esc(&h.latest_price_date),
        h.a,
        h.b,
        h.c
    );
    s.push_str("<h2>B setups of the session</h2>");
    if h.setups.is_empty() {
        s.push_str("<p>None.</p>");
    } else {
        s.push_str("<table><tr><th>Ticker</th><th>Close</th><th>Zone (D.3)</th><th>bpi3</th><th>overlap3</th></tr>");
        for x in &h.setups {
            s.push_str(&format!(
                "<tr><td><a href=\"/stock/{t}?date={d}\">{t}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                n(x.close, 0),
                esc(&zone(x.zone)),
                n(x.bpi3, 3),
                x.overlap3.map_or("-".into(), |v| v.to_string()),
                t = esc(&x.ticker),
                d = esc(&h.session)
            ));
        }
        s.push_str("</table>");
    }
    shell("Today", &h.banner, &s)
}

fn ladder(title: &str, rows: &[Ladder]) -> String {
    let mut s = format!(
        "<h2>{}</h2><table><tr><th>Broker</th><th>Value</th><th>Avg price</th></tr>",
        esc(title)
    );
    for r in rows {
        s.push_str(&format!(
            "<tr><td>{} {}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.code),
            esc(&r.name),
            n(r.val, 0),
            n(r.avg_price, 1)
        ));
    }
    s.push_str("</table>");
    s
}

pub fn stock(x: &Stock) -> String {
    let mut s = format!(
        "<p>Session <b>{}</b>. Liquid: {}. Close {} / day value {}.</p><table>\
<tr><td>Flow state</td><td>{}</td></tr><tr><td>bpi3 / overlap3</td><td>{} / {}</td></tr><tr><td>Trend</td><td>{}</td></tr>\
<tr><td>Squeeze recent</td><td>{}</td></tr><tr><td>Breakout</td><td>{}</td></tr><tr><td>Status</td><td>{}</td></tr>\
<tr><td>Arms A / B / C</td><td>{} / {} / {}</td></tr><tr><td>Entry zone (D.3, B only)</td><td>{}</td></tr></table>",
        esc(&x.session),
        if x.liquid { "yes" } else { "no" },
        n(x.close, 0),
        n(x.day_value, 0),
        esc(&x.flow_state),
        n(x.bpi3, 3),
        x.overlap3.map_or("-".into(), |v| v.to_string()),
        esc(&x.trend),
        b(x.squeeze_recent),
        b(x.breakout),
        esc(&x.status),
        x.arms.0,
        x.arms.1,
        x.arms.2,
        esc(&zone(x.zone))
    );
    s.push_str("<h2>Technical indicators</h2><table>");
    for (k, v) in &x.indicators {
        s.push_str(&format!("<tr><td>{}</td><td>{}</td></tr>", esc(k), esc(v)));
    }
    s.push_str("</table>");
    s.push_str(&format!(
        "<h2>Flow, last sessions</h2><p>Consecutive ACCUMULATING sessions up to {}: <b>{}</b>.</p><table><tr><th>Date</th><th>State</th><th>bpi3</th><th>overlap3</th></tr>",
        esc(&x.session),
        x.streak
    ));
    for (d, b3, ov, st) in &x.flow_history {
        s.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(d),
            esc(st),
            n(*b3, 3),
            ov.map_or("-".into(), |v| v.to_string())
        ));
    }
    s.push_str("</table>");
    s.push_str(&ladder("Top buyers", &x.buyers));
    s.push_str(&ladder("Top sellers", &x.sellers));
    s.push_str("<h2>Last sessions</h2><table><tr><th>Date</th><th>Close</th><th>Value</th></tr>");
    for (d, c, v) in &x.history {
        s.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(d),
            n(*c, 0),
            n(*v, 0)
        ));
    }
    s.push_str("</table>");
    shell(&x.ticker, &x.banner, &s)
}

pub fn health(h: &Health) -> String {
    let mut s = format!("<p>Latest session in this database: <b>{}</b>.</p><table><tr><th>Session</th><th>Status</th><th>Rows</th><th>At</th></tr>", esc(&h.latest_session));
    for r in &h.runs {
        s.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.session),
            esc(&r.status),
            esc(&r.rows),
            esc(&r.at)
        ));
    }
    s.push_str("</table>");
    shell("Health", &h.banner, &s)
}

/// Return figures are never computed here: forward evidence comes only from the VPS recorder rows, evaluated by `vg-record eval` on a VPS export.
pub fn eval(e: &EvalPage) -> String {
    let s = format!(
        "<p>This database holds {} recorded snapshots over {} sessions. They are local and are <b>not</b> forward evidence.</p>\
<p>Pre-registration (FORWARD-QUESTIONS-1): {}.</p>\
<p><b>Returns withheld.</b> No return figure is shown on this page. The forward evaluation runs from the VPS export with <code>vg-record eval --tsv</code>, \
and even there returns stay hidden until 300 B signals over 60 days.</p>",
        e.snapshots,
        e.sessions,
        if e.registry_approved { "approved" } else { "not approved yet" }
    );
    shell("Evaluation", &e.banner, &s)
}

pub fn not_found(banner: &str) -> String {
    shell("Not found", banner, "<p>No such page, ticker or session.</p>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_text_is_escaped_everywhere() {
        let evil = "<img src=x onerror=alert(1)>";
        let h = Home {
            banner: evil.into(),
            session: evil.into(),
            latest_price_date: evil.into(),
            tickers: 1,
            a: 0,
            b: 1,
            c: 0,
            setups: vec![Setup {
                ticker: evil.into(),
                close: None,
                zone: None,
                bpi3: None,
                overlap3: None,
            }],
        };
        let html = home(&h);
        assert!(!html.contains("<img"), "{html}");
        assert!(html.contains("LOCAL") || html.contains("&lt;img"));
        let st = Stock {
            banner: evil.into(),
            ticker: evil.into(),
            session: evil.into(),
            liquid: true,
            flow_state: evil.into(),
            bpi3: None,
            overlap3: None,
            trend: evil.into(),
            squeeze_recent: None,
            breakout: None,
            status: evil.into(),
            arms: (false, false, false),
            close: None,
            day_value: None,
            zone: None,
            buyers: vec![Ladder {
                code: evil.into(),
                name: evil.into(),
                val: None,
                avg_price: None,
            }],
            sellers: vec![],
            history: vec![(evil.into(), None, None)],
            indicators: vec![(evil.into(), evil.into())],
            flow_history: vec![(evil.into(), None, None, evil.into())],
            streak: 0,
        };
        assert!(!stock(&st).contains("<img"));
        let hl = Health {
            banner: evil.into(),
            latest_session: evil.into(),
            runs: vec![Run {
                session: evil.into(),
                status: evil.into(),
                rows: evil.into(),
                at: evil.into(),
            }],
        };
        assert!(!health(&hl).contains("<img"));
    }

    #[test]
    fn eval_page_never_carries_return_figures() {
        let html = eval(&EvalPage {
            banner: "LOCAL SANDBOX".into(),
            registry_approved: true,
            snapshots: 834,
            sessions: 1,
        });
        assert!(html.contains("Returns withheld"));
        assert!(html.contains("LOCAL SANDBOX"));
        assert!(!html.contains('%'));
    }

    #[test]
    fn every_page_has_the_banner() {
        let b = "LOCAL SANDBOX, not forward evidence";
        assert!(not_found(b).contains(b));
        assert!(health(&Health {
            banner: b.into(),
            latest_session: "x".into(),
            runs: vec![]
        })
        .contains(b));
    }
}
