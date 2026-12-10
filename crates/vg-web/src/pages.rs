//! Page rendering on the shared `ui` components: plain structs in, HTML string out (no database, so every page is testable).

use crate::esc;
use crate::ui::{self, badge, details, sparkline, table, tabs, tile, tiles, Cell, Ctx};
use vg_record::d5::zone_from;

/// One ticker of a session as the lists show it.
pub struct SetupRow {
    pub ticker: String,
    pub arm_a: bool,
    pub arm_b: bool,
    pub arm_c: bool,
    pub status: String,
    pub flow_state: String,
    pub trend: String,
    pub close: Option<f64>,
    pub day_value: Option<f64>,
    pub bpi3: Option<f64>,
    pub overlap3: Option<usize>,
    /// (lower, upper, mid, stop); arm B only.
    pub zone: Option<(f64, f64, f64, f64)>,
}

pub struct Overview {
    pub session: String,
    pub latest_price_date: String,
    pub tickers: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub setups: Vec<SetupRow>,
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
    pub ticker: String,
    pub session: String,
    pub row: SetupRow,
    pub liquid: bool,
    pub squeeze_recent: Option<bool>,
    pub breakout: Option<bool>,
    pub buyers: Vec<Ladder>,
    pub sellers: Vec<Ladder>,
    /// Newest first: (date, close, value).
    pub history: Vec<(String, Option<f64>, Option<f64>)>,
    /// Technical indicators of the session as (name, formatted value).
    pub indicators: Vec<(String, String)>,
    /// Newest first.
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

/// One row of the dominance tables.
pub struct DomRow {
    pub ticker: String,
    pub code: String,
    pub name: String,
    pub share: f64,
    pub val: f64,
    /// The same broker's share of the other side.
    pub other: f64,
    pub value: f64,
    pub change_pct: Option<f64>,
}

pub struct Brokers {
    pub session: String,
    pub days: Vec<String>,
    pub min_value: u64,
    pub n_stocks: usize,
    pub n_shown: usize,
    pub n_below: usize,
    pub incomplete: usize,
    pub buys: Vec<DomRow>,
    pub sells: Vec<DomRow>,
}

pub struct System {
    pub latest_session: String,
    pub counts: Vec<(String, String)>,
    pub runs: Vec<Run>,
}

pub struct EvalPage {
    pub registry_approved: bool,
    pub snapshots: usize,
    pub sessions: usize,
}

fn bn(v: Option<f64>) -> Cell {
    Cell::num(v.map(|x| x / 1e9), 1)
}

fn zone_text(z: Option<(f64, f64, f64, f64)>) -> String {
    z.map_or("-".into(), |(l, u, m, s)| {
        format!("{l:.0} to {u:.0} (mid {m:.0}), stop {s:.0}")
    })
}

fn levels(z: Option<(f64, f64, f64, f64)>) -> (Cell, Cell) {
    match z {
        Some((l, u, m, s)) => {
            let e = zone_from(l, u, m, s);
            (Cell::num(Some(e.target_1r), 0), Cell::num(Some(e.target_2r), 0))
        }
        None => (Cell::num(None, 0), Cell::num(None, 0)),
    }
}

fn arms_label(r: &SetupRow) -> String {
    format!(
        "{}{}{}",
        if r.arm_a { "A " } else { "" },
        if r.arm_b { "B " } else { "" },
        if r.arm_c { "C" } else { "" }
    )
}

fn setup_table(rows: &[SetupRow], date: &str) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            let (t1, t2) = levels(r.zone);
            vec![
                Cell::link(&format!("/stock/{}?date={date}", r.ticker), &r.ticker),
                Cell::text(arms_label(r).trim()),
                Cell::text(&r.status),
                Cell::text(&r.flow_state),
                Cell::text(&r.trend),
                Cell::num(r.close, 0),
                bn(r.day_value),
                Cell::num(r.bpi3, 3),
                Cell::text(&r.overlap3.map_or("-".into(), |v| v.to_string())),
                Cell::text(&zone_text(r.zone)),
                t1,
                t2,
                Cell::raw(badge("Not tested")),
            ]
        })
        .collect();
    table(
        &[
            "Ticker",
            "Arms",
            "Status",
            "Flow",
            "Trend",
            "Close",
            "Value (Rp bn)",
            "bpi3",
            "overlap3",
            "Zone (D.3)",
            "1R",
            "2R",
            "Evidence",
        ],
        &body,
    )
}

pub fn home(ctx: &Ctx, o: &Overview) -> String {
    let mut s = tiles(&[
        tile("Session", &o.session, &format!("{} tickers", o.tickers)),
        tile("A: flow accumulating, liquid", &o.a.to_string(), ""),
        tile("B: PRIME", &o.b.to_string(), "B is inside A and C"),
        tile("C: technical only", &o.c.to_string(), ""),
    ]);
    s.push_str(&format!(
        "<p class=\"mute\">Latest price data in this database: {}.</p>",
        esc(&o.latest_price_date)
    ));
    s.push_str("<h2>B setups of the session</h2>");
    s.push_str(&setup_table(&o.setups, &o.session));
    s.push_str(&format!(
        "<p><a href=\"/setups?date={}\">All setups of the session</a></p>",
        esc(&o.session)
    ));
    ui::page(
        ctx,
        "Today",
        "What does the recorded state say about the latest session?",
        &s,
    )
}

/// `arm` is a, b or c; `counts` = (a, b, c).
pub fn setups(ctx: &Ctx, session: &str, arm: &str, counts: (usize, usize, usize), rows: &[SetupRow]) -> String {
    let (la, lb, lc) = (
        format!("A ({})", counts.0),
        format!("B ({})", counts.1),
        format!("C ({})", counts.2),
    );
    let items = [("b", lb.as_str()), ("a", la.as_str()), ("c", lc.as_str())];
    let (t, _) = tabs("/setups", &format!("date={session}"), &items, Some(arm));
    let mut s = t;
    s.push_str(&setup_table(rows, session));
    s.push_str(&details(
        "How to read",
        "<p>A: flow ACCUMULATING and liquid (day value at least Rp5 billion). B: status PRIME. C: technical only. B is inside A and C. \
The zone and the 1R and 2R levels are the frozen D.3 rule on the session close; they are a description, not an order. The trigger state needs later sessions and is not shown here.</p>",
    ));
    ui::page(
        ctx,
        &format!("Setups {session}"),
        "Which tickers are in each arm on this session?",
        &s,
    )
}

fn ladder(title: &str, rows: &[Ladder]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::text(&format!("{} {}", r.code, r.name)),
                Cell::num(r.val, 0),
                Cell::num(r.avg_price, 1),
            ]
        })
        .collect();
    format!(
        "<h2>{}</h2>{}",
        esc(title),
        table(&["Broker", "Value", "Avg price"], &body)
    )
}

pub fn stock(ctx: &Ctx, x: &Stock, tab: Option<&str>) -> String {
    let items = [
        ("overview", "Overview"),
        ("flow", "Broker flow"),
        ("evidence", "Setup and evidence"),
    ];
    let (t, shown) = tabs(
        &format!("/stock/{}", x.ticker),
        &format!("date={}", x.session),
        &items,
        tab,
    );
    let mut s = t;
    match shown {
        "flow" => {
            s.push_str(&format!(
                "<p>Consecutive ACCUMULATING sessions up to {}: <b>{}</b>.</p>",
                esc(&x.session),
                x.streak
            ));
            let rows: Vec<Vec<Cell>> = x
                .flow_history
                .iter()
                .map(|(d, b3, ov, st)| {
                    vec![
                        Cell::text(d),
                        Cell::text(st),
                        Cell::num(*b3, 3),
                        Cell::text(&ov.map_or("-".into(), |v| v.to_string())),
                    ]
                })
                .collect();
            s.push_str(&table(&["Date", "State", "bpi3", "overlap3"], &rows));
            s.push_str(&ladder("Top buyers", &x.buyers));
            s.push_str(&ladder("Top sellers", &x.sellers));
        }
        "evidence" => {
            let r = &x.row;
            let rows = vec![
                vec![Cell::text("Status"), Cell::text(&r.status)],
                vec![
                    Cell::text("Arms A / B / C"),
                    Cell::text(&format!("{} / {} / {}", r.arm_a, r.arm_b, r.arm_c)),
                ],
                vec![Cell::text("Entry zone (D.3, B only)"), Cell::text(&zone_text(r.zone))],
                vec![Cell::text("Evidence"), Cell::raw(badge("Not tested"))],
            ];
            s.push_str(&table(&["Item", "Value"], &rows));
            s.push_str(&details(
                "What this means",
                "<p>The arms and the zone follow the frozen 2.0.0 rules. None of them has a forward result yet, so each carries <b>Not tested</b>. \
Past tests of the production patterns say nothing about these arms.</p>",
            ));
        }
        _ => {
            let r = &x.row;
            s.push_str(&tiles(&[
                tile("Close", &r.close.map_or("-".into(), |c| format!("{c:.0}")), ""),
                tile(
                    "Day value (Rp bn)",
                    &r.day_value.map_or("-".into(), |v| format!("{:.1}", v / 1e9)),
                    if x.liquid { "liquid" } else { "not liquid" },
                ),
                tile(
                    "Flow",
                    &r.flow_state,
                    &format!(
                        "bpi3 {} / overlap3 {}",
                        r.bpi3.map_or("-".into(), |v| format!("{v:.3}")),
                        r.overlap3.map_or("-".into(), |v| v.to_string())
                    ),
                ),
                tile(
                    "Trend",
                    &r.trend,
                    &format!("squeeze recent {}, breakout {}", yn(x.squeeze_recent), yn(x.breakout)),
                ),
            ]));
            let closes: Vec<Option<f64>> = x.history.iter().rev().map(|h| h.1).collect();
            s.push_str(&format!(
                "<p>Close, last {} sessions: {}</p>",
                closes.len(),
                sparkline(&closes)
            ));
            let ind: Vec<Vec<Cell>> = x
                .indicators
                .iter()
                .map(|(k, v)| vec![Cell::text(k), Cell::text(v)])
                .collect();
            s.push_str("<h2>Technical indicators</h2>");
            s.push_str(&table(&["Indicator", "Value"], &ind));
            let hist: Vec<Vec<Cell>> = x
                .history
                .iter()
                .map(|(d, c, v)| vec![Cell::text(d), Cell::num(*c, 0), bn(*v)])
                .collect();
            s.push_str("<h2>Last sessions</h2>");
            s.push_str(&table(&["Date", "Close", "Value (Rp bn)"], &hist));
        }
    }
    ui::page(
        ctx,
        &x.ticker,
        &format!("Session {}: what is the recorded state of this ticker?", x.session),
        &s,
    )
}

fn yn(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "yes",
        Some(false) => "no",
        None => "-",
    }
}

fn dom_table(rows: &[DomRow], date: &str) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::link(&format!("/stock/{}?date={date}&tab=flow", r.ticker), &r.ticker),
                Cell::text(&format!("{} {}", r.code, r.name)),
                Cell::text(&format!("{:.0}%", r.share * 100.0)),
                Cell::num(Some(r.val / 1e9), 2),
                Cell::text(&format!(
                    "{:.0}%{}",
                    r.other * 100.0,
                    if r.other > crate::brokers::DOMINANT_SHARE {
                        " (both sides)"
                    } else {
                        ""
                    }
                )),
                Cell::num(Some(r.value / 1e9), 2),
                Cell::pct(r.change_pct),
            ]
        })
        .collect();
    table(
        &[
            "Stock",
            "Broker",
            "Share",
            "Broker value (Rp bn)",
            "Same broker, other side",
            "Day value (Rp bn)",
            "Change",
        ],
        &body,
    )
}

pub fn brokers(ctx: &Ctx, b: &Brokers, tab: Option<&str>) -> String {
    let items = [("dominant", "One broker over half")];
    let (t, _) = tabs(
        "/brokers",
        &format!("date={}&min={}", b.session, b.min_value),
        &items,
        tab,
    );
    let mut s = t;
    let mut form = String::from("<form method=\"get\" action=\"/brokers\"><select name=\"date\">");
    for d in &b.days {
        form.push_str(&format!(
            "<option value=\"{0}\"{1}>{0}</option>",
            esc(d),
            if *d == b.session { " selected" } else { "" }
        ));
    }
    form.push_str("</select> <select name=\"min\">");
    for (v, label) in crate::brokers::MIN_VALUES {
        form.push_str(&format!(
            "<option value=\"{v}\"{}>{}</option>",
            if v == b.min_value { " selected" } else { "" },
            esc(label)
        ));
    }
    form.push_str("</select> <button type=\"submit\">Show</button></form>");
    s.push_str(&form);
    s.push_str(&format!(
        "<p class=\"mute\">Session {}: {} stocks with a complete broker table, {} at the chosen minimum value; {} below the minimum are hidden; {} stock-days left out because bought and sold totals differ by more than 1%.</p>",
        esc(&b.session),
        b.n_stocks,
        b.n_shown,
        b.n_below,
        b.incomplete
    ));
    s.push_str("<h2>Bought more than 50% by one broker</h2>");
    s.push_str(&dom_table(&b.buys, &b.session));
    s.push_str("<h2>Sold more than 50% by one broker</h2>");
    s.push_str(&dom_table(&b.sells, &b.session));
    s.push_str(&details(
        "How to read",
        "<p>A broker code is many clients, not one party. Thinly traded stocks put more than half of a side with one broker easily, so the list starts at Rp1B of day value. \
This describes what happened; whether it precedes a price move is <b>Not tested</b>. The note for crossing days (negotiated-market trades) from production is not shown in the local build.</p>",
    ));
    ui::page(
        ctx,
        "Brokers",
        "On which stocks did one broker buy or sell more than half of the day's value?",
        &s,
    )
}

pub fn system(ctx: &Ctx, h: &System) -> String {
    let mut s = tiles(&[tile("Latest session", &h.latest_session, "in this database")]);
    let counts: Vec<Vec<Cell>> = h
        .counts
        .iter()
        .map(|(k, v)| vec![Cell::text(k), Cell::text(v)])
        .collect();
    s.push_str("<h2>Rows</h2>");
    s.push_str(&table(&["Table", "Rows"], &counts));
    let runs: Vec<Vec<Cell>> = h
        .runs
        .iter()
        .map(|r| {
            vec![
                Cell::text(&r.session),
                Cell::text(&r.status),
                Cell::text(&r.rows),
                Cell::text(&r.at),
            ]
        })
        .collect();
    s.push_str("<h2>Recorder runs in this database</h2>");
    s.push_str(&table(&["Session", "Status", "Rows", "At"], &runs));
    ui::page(
        ctx,
        "System",
        "Is the data here complete and is the recorder running?",
        &s,
    )
}

/// Return figures are never computed here: forward evidence comes only from the VPS recorder rows, evaluated by `vg-record eval` on a VPS export.
pub fn eval(ctx: &Ctx, e: &EvalPage, tab: Option<&str>) -> String {
    let items = [("forward", "Forward A/B/C"), ("sealed", "Sealed retrospective test")];
    let (t, shown) = tabs("/eval", "", &items, tab);
    let mut s = t;
    if shown == "sealed" {
        s.push_str(
            "<p>The sealed period 2025-01-01 to 2026-12-02 was opened once. Arm B had 153 signals and the result was <b>Inconclusive</b>. \
It is not repeated and not used to tune anything (docs/registry/SEALED-TEST-1.md).</p>",
        );
        s.push_str(&badge("Inconclusive"));
    } else {
        s.push_str(&format!(
            "<p>This database holds {} recorded snapshots over {} sessions. They are local and are <b>not</b> forward evidence.</p>\
<p>Pre-registration (FORWARD-QUESTIONS-1): {}.</p>\
<p><b>Returns withheld.</b> No return figure is shown on this page. The forward evaluation runs from the VPS export with <code>vg-record eval --tsv</code>, \
and even there returns stay hidden until 300 B signals over 60 days.</p>",
            e.snapshots,
            e.sessions,
            if e.registry_approved { "approved" } else { "not approved yet" }
        ));
    }
    ui::page(ctx, "Evaluation", "Do the arms have evidence yet?", &s)
}

pub fn not_found(ctx: &Ctx) -> String {
    ui::page(ctx, "Not found", "", "<p>No such page, ticker or session.</p>")
}

pub fn error_page(ctx: &Ctx) -> String {
    ui::page(
        ctx,
        "Error",
        "",
        "<p>The page could not be built; see the server log.</p>",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIL: &str = "<img src=x onerror=alert(1)>";

    fn ctx() -> Ctx<'static> {
        Ctx {
            banner: "LOCAL SANDBOX",
            active: "",
        }
    }

    fn row(t: &str) -> SetupRow {
        SetupRow {
            ticker: t.into(),
            arm_a: true,
            arm_b: true,
            arm_c: true,
            status: EVIL.into(),
            flow_state: EVIL.into(),
            trend: EVIL.into(),
            close: Some(340.0),
            day_value: Some(6.3e9),
            bpi3: Some(0.25),
            overlap3: Some(0),
            zone: Some((316.0, 324.0, 320.0, 304.0)),
        }
    }

    #[test]
    fn hostile_text_is_escaped_everywhere() {
        let o = Overview {
            session: EVIL.into(),
            latest_price_date: EVIL.into(),
            tickers: 1,
            a: 1,
            b: 1,
            c: 1,
            setups: vec![row(EVIL)],
        };
        assert!(!home(&ctx(), &o).contains("<img"));
        assert!(!setups(&ctx(), EVIL, EVIL, (1, 1, 1), &[row(EVIL)]).contains("<img"));
        let st = Stock {
            ticker: EVIL.into(),
            session: EVIL.into(),
            row: row(EVIL),
            liquid: true,
            squeeze_recent: None,
            breakout: None,
            buyers: vec![Ladder {
                code: EVIL.into(),
                name: EVIL.into(),
                val: None,
                avg_price: None,
            }],
            sellers: vec![],
            history: vec![(EVIL.into(), None, None)],
            indicators: vec![(EVIL.into(), EVIL.into())],
            flow_history: vec![(EVIL.into(), None, None, EVIL.into())],
            streak: 0,
        };
        for tab in [None, Some("flow"), Some("evidence"), Some(EVIL)] {
            assert!(!stock(&ctx(), &st, tab).contains("<img"), "{tab:?}");
        }
        let br = Brokers {
            session: EVIL.into(),
            days: vec![EVIL.into()],
            min_value: 0,
            n_stocks: 1,
            n_shown: 1,
            n_below: 0,
            incomplete: 0,
            buys: vec![DomRow {
                ticker: EVIL.into(),
                code: EVIL.into(),
                name: EVIL.into(),
                share: 0.6,
                val: 1.0,
                other: 0.7,
                value: 2.0,
                change_pct: Some(1.0),
            }],
            sells: vec![],
        };
        for tab in [None, Some(EVIL)] {
            assert!(!brokers(&ctx(), &br, tab).contains("<img"));
        }
        let h = System {
            latest_session: EVIL.into(),
            counts: vec![(EVIL.into(), EVIL.into())],
            runs: vec![Run {
                session: EVIL.into(),
                status: EVIL.into(),
                rows: EVIL.into(),
                at: EVIL.into(),
            }],
        };
        assert!(!system(&ctx(), &h).contains("<img"));
    }

    #[test]
    fn levels_follow_the_frozen_zone() {
        let (t1, t2) = levels(Some((316.0, 324.0, 320.0, 304.0)));
        assert_eq!(t1.0, "336"); // mid 320 + R 16
        assert_eq!(t2.0, "352");
        assert_eq!(levels(None).0 .0, "-");
    }

    #[test]
    fn eval_page_never_carries_return_figures() {
        for tab in [None, Some("sealed")] {
            let html = eval(
                &ctx(),
                &EvalPage {
                    registry_approved: true,
                    snapshots: 834,
                    sessions: 1,
                },
                tab,
            );
            assert!(!ui::visible(&html).contains('%'));
        }
        let f = eval(
            &ctx(),
            &EvalPage {
                registry_approved: true,
                snapshots: 834,
                sessions: 1,
            },
            None,
        );
        assert!(f.contains("Returns withheld"));
    }

    #[test]
    fn every_page_has_the_banner() {
        let b = "LOCAL SANDBOX";
        assert!(not_found(&ctx()).contains(b));
        assert!(error_page(&ctx()).contains(b));
    }
}
