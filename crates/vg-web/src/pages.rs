//! Page rendering on the shared `ui` components: plain structs in, HTML string out (no database, so every page is testable).

use crate::esc;
use crate::ui::{
    self, badge, bar_chart, details, price_chart, sparkline, table, tabs, tile, tiles, Cell, Ctx, LINE_COLORS,
};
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
    /// Tickers of the session with stored broker flow.
    pub with_flow: usize,
    /// The market line (built by the Market page, already escaped).
    pub market: String,
    /// Largest arm A stocks by day value.
    pub top_a: Vec<SetupRow>,
}

pub struct Ladder {
    pub code: String,
    pub name: String,
    pub val: Option<f64>,
    pub avg_price: Option<f64>,
}

/// One session of the flow history; a session without stored flow has no figures and state UNKNOWN.
pub struct FlowDay {
    pub date: String,
    pub bpi3: Option<f64>,
    pub overlap3: Option<usize>,
    pub state: String,
    /// As stored (not adjusted).
    pub close: Option<f64>,
    pub value: Option<f64>,
}

/// One point of the price chart, on adjusted prices.
pub struct ChartDay {
    pub date: String,
    pub close: f64,
    pub ema20: Option<f64>,
    pub ema50: Option<f64>,
}

/// Broker tables of the stock over the window: the transaction chart (by group) and the inventory (by house).
pub struct StockBrokers {
    pub n_period: usize,
    /// Sessions of the period that have broker rows.
    pub stored: usize,
    /// Sessions with a complete table.
    pub days: usize,
    pub period: Vec<String>,
    pub closes: Vec<Option<f64>>,
    pub tx: Option<crate::txchart::Tx>,
    /// Over the complete sessions only.
    pub inventory: Vec<InvLine>,
}

pub struct IndRow {
    pub group: String,
    pub name: String,
    pub value: String,
    pub note: String,
}

/// Session windows offered on the Overview chart and the flow history; the second is the default.
pub const STOCK_WINDOWS: [usize; 3] = [60, 120, 250];

pub fn clean_window(raw: Option<&str>) -> usize {
    raw.and_then(|v| v.parse().ok())
        .filter(|n| STOCK_WINDOWS.contains(n))
        .unwrap_or(STOCK_WINDOWS[1])
}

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
    /// Technical indicators of the session, grouped.
    pub indicators: Vec<IndRow>,
    /// Sessions shown by the chart and the flow history.
    pub window: usize,
    /// Oldest first; filled for the Overview tab only.
    pub chart: Vec<ChartDay>,
    /// Newest first.
    pub flow_history: Vec<FlowDay>,
    /// Consecutive sessions, up to the session shown, whose flow state was ACCUMULATING.
    pub streak: usize,
    /// Loaded for the Broker flow tab only.
    pub brokers: Option<StockBrokers>,
    /// Loaded only for its own tab.
    pub ownership: Option<Ownership>,
    pub season: Option<SeasonTab>,
    /// Loaded only for the Tape tab: `Some(None)` where this database has no tape tables.
    pub tape: Option<Option<TapeTab>>,
    /// Loaded only for the Financials tab: `Some(None)` where this database has no statements table.
    pub financials: Option<Option<crate::financials::Financials>>,
}

pub struct TapeTab {
    /// Sessions with minute rows for the stock, newest first.
    pub days: Vec<String>,
    pub day: String,
    pub summary: crate::tape::Day,
    pub big: Vec<crate::tape::Big>,
    pub big_n: usize,
}

pub struct Ownership {
    pub balance: Option<crate::ownership::Balance>,
    pub holders: Vec<crate::ownership::Holders>,
    pub holders_skipped: Vec<String>,
    pub one_pct: Option<crate::ownership::OnePct>,
}

pub struct SeasonTab {
    pub years: u32,
    pub index: bool,
    pub season: crate::season::Season,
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
    /// Set for the Coverage tab; the other fields are then empty.
    pub coverage: Option<Coverage>,
    /// Set for the Pipeline tab: `Some(None)` when this database has no `run_log` to read.
    pub pipeline: Option<Option<crate::pipeline::Pipeline>>,
    pub latest_session: String,
    pub counts: Vec<(String, String)>,
    pub runs: Vec<Run>,
    /// The stage 6 shadow compute; `None` where this database has no `v2.shadow_runs`.
    pub shadow: Option<Shadow>,
}

/// Rust against Python, one row per night (`vg-record shadow`).
pub struct Shadow {
    pub same_days: String,
    pub different_days: String,
    /// Newest first: session, status, rust tickers, python tickers, different cells, tag differences, finished (WIB).
    pub rows: Vec<Vec<String>>,
}

pub struct EvalPage {
    pub registry_approved: bool,
    /// Newest first.
    pub recorded: Vec<crate::evidence::Recorded>,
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

/// Arm A stocks listed on Today, by day value.
pub const TODAY_A_SHOWN: usize = 10;

pub fn home(ctx: &Ctx, o: &Overview) -> String {
    let mut s = format!(
        "<p class=\"mute\">Session {}: {} tickers, broker flow stored for {}. Latest price data in this database: {}.</p>",
        esc(&o.session),
        o.tickers,
        o.with_flow,
        esc(&o.latest_price_date)
    );
    if o.with_flow == 0 {
        s.push_str("<p><b>No broker flow is stored for this session.</b> A and B cannot appear, so their zeros do not mean that no stock qualified.</p>");
    }
    s.push_str("<h2>Market</h2>");
    s.push_str(&o.market);
    s.push_str("<p><a href=\"/market\">More on the market</a></p><h2>Setups</h2>");
    s.push_str(&tiles(&[
        tile("A: flow accumulating, liquid", &o.a.to_string(), ""),
        tile("B: PRIME", &o.b.to_string(), "B is inside A and C"),
        tile("C: technical only", &o.c.to_string(), ""),
    ]));
    s.push_str("<h2>B setups of the session</h2>");
    s.push_str(&setup_table(&o.setups, &o.session));
    s.push_str(&format!(
        "<h2>Arm A, the largest by day value ({} of {})</h2>",
        o.top_a.len(),
        o.a
    ));
    s.push_str(&setup_table(&o.top_a, &o.session));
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

fn lots(shares: Option<f64>) -> String {
    let Some(lots) = shares.filter(|v| *v != 0.0).map(|v| v / 100.0) else {
        return "-".into();
    };
    for (div, suffix) in [(1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if lots >= div {
            return format!("{:.1}{suffix} lot", lots / div);
        }
    }
    format!("{lots:.0} lot")
}

fn plain(v: f64) -> Cell {
    Cell::text(&format!("{v:.1}%"))
}

fn ownership_body(o: &Ownership) -> String {
    let mut s = String::from("<h2>Ownership by month (KSEI)</h2>");
    match &o.balance {
        None => s.push_str("<p class=\"mute\">No KSEI ownership detail for this stock.</p>"),
        Some(b) => {
            s.push_str(&format!(
                "<p>Latest month {}: {} registered at KSEI{}.</p>",
                esc(&b.latest),
                esc(&lots(Some(b.lots * 100.0))),
                b.since
                    .as_ref()
                    .map_or(String::new(), |m| format!(", compared with {}", esc(m)))
            ));
            let shift: Vec<Vec<Cell>> = b
                .shift
                .iter()
                .map(|g| {
                    vec![
                        Cell::text(g.label),
                        plain(g.now),
                        g.then.map_or(Cell::text("-"), plain),
                        Cell::text(&g.delta.map_or("-".into(), |d| format!("{d:+.1} pts"))),
                    ]
                })
                .collect();
            s.push_str(&table(&["Group", "Now", "A year before", "Change"], &shift));
            let categories: Vec<Vec<Cell>> = b
                .categories
                .iter()
                .map(|(label, local, foreign)| vec![Cell::text(label), plain(*local), plain(*foreign)])
                .collect();
            s.push_str("<h3>Holder categories, latest month</h3>");
            s.push_str(&table(&["Category", "Local", "Foreign"], &categories));
            let foreign: Vec<Option<f64>> = b.holding.iter().map(|h| Some(h.foreign_pct)).collect();
            s.push_str(&format!(
                "<h3>Local and foreign, month by month</h3><p>Foreign share: {}</p>",
                sparkline(&foreign)
            ));
            let holding: Vec<Vec<Cell>> = b
                .holding
                .iter()
                .rev()
                .map(|h| {
                    vec![
                        Cell::text(&h.month),
                        plain(h.local_pct),
                        plain(h.foreign_pct),
                        h.scripless.map_or(Cell::text("-"), plain),
                        Cell::text(if h.jump { "scripless jump" } else { "" }),
                    ]
                })
                .collect();
            s.push_str(&table(&["Month", "Local", "Foreign", "Scripless", "Note"], &holding));
        }
    }
    s.push_str("<h2>Number of shareholders</h2>");
    let holders: Vec<Vec<Cell>> = o
        .holders
        .iter()
        .map(|h| {
            vec![
                Cell::text(&h.month),
                Cell::text(&grouped(Some(h.holders as f64))),
                Cell::text(&h.change.map_or("-".into(), |c| {
                    format!(
                        "{}{}",
                        if c < 0 { "-" } else { "+" },
                        grouped(Some(c.unsigned_abs() as f64))
                    )
                })),
                Cell::pct(h.change_pct),
            ]
        })
        .collect();
    s.push_str(&table(&["Month", "Holders", "Change", "Change %"], &holders));
    if !o.holders_skipped.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">Months left out because the report shows zero holders: {}.</p>",
            esc(&o.holders_skipped.join(", "))
        ));
    }
    s.push_str("<h2>Shareholders above 1%</h2>");
    match &o.one_pct {
        None => s.push_str("<p class=\"mute\">No list on file for this stock.</p>"),
        Some(p) => {
            s.push_str(&format!(
                "<p>Data per {}: {} holders, together {:.2}%.</p>",
                esc(&p.month),
                p.rows.len(),
                p.total
            ));
            let rows: Vec<Vec<Cell>> = p
                .rows
                .iter()
                .map(|r| {
                    vec![
                        Cell::text(&r.investor),
                        Cell::text(&r.pct.map_or("-".into(), |v| format!("{v:.2}%"))),
                        Cell::text(&lots(r.scrip)),
                        Cell::text(&lots(r.scripless)),
                        Cell::text(r.classification.as_deref().unwrap_or("-")),
                        Cell::text(match r.origin.as_deref() {
                            Some("L") => "Local",
                            Some("F") => "Foreign",
                            _ => "-",
                        }),
                        Cell::text(match r.controller.as_deref() {
                            Some("CONTROLLER") => "Controller",
                            Some("AFFILIATE OF THE CONTROLLER") => "Controller's affiliate",
                            _ => "-",
                        }),
                    ]
                })
                .collect();
            s.push_str(&table(
                &[
                    "Investor",
                    "Holding",
                    "Scrip",
                    "Scripless",
                    "Type",
                    "Local / foreign",
                    "Status",
                ],
                &rows,
            ));
            if let Some(since) = &p.since {
                s.push_str(&format!("<h3>Changes since {}</h3>", esc(since)));
                let pc = |v: Option<f64>| Cell::text(&v.map_or("-".into(), |v| format!("{v:.2}%")));
                let changes: Vec<Vec<Cell>> = p
                    .changes
                    .iter()
                    .map(|c| {
                        vec![
                            Cell::text(&c.investor),
                            Cell::text(c.kind),
                            pc(c.before),
                            pc(c.after),
                            Cell::text(&format!("{:+.2} pts", c.delta)),
                        ]
                    })
                    .collect();
                s.push_str(&table(&["Investor", "Change", "Before", "Now", "Difference"], &changes));
            }
        }
    }
    s.push_str(&details("How to read", "<p>KSEI publishes after month-end, so the newest month lags. A scripless jump means old certificates were deposited at KSEI: the split between local and foreign can move with nobody trading. Holder counts come from the issuer's registry report. Names above 1% are matched by name between two months; a holder falling under 1% only leaves the list. Directors\' and large holders\' own reports are on the Insider filings tab of the Screener. None of this is a signal.</p>"));
    s
}

fn season_body(x: &Stock, t: &SeasonTab) -> String {
    let name = if t.index { "COMPOSITE" } else { &x.ticker };
    let link = |years: u32, index: bool, label: &str, on: bool| {
        let href = format!(
            "/stock/{}?date={}&tab=season&years={years}{}",
            x.ticker,
            x.session,
            if index { "&of=index" } else { "" }
        );
        if on {
            format!("<b>{}</b>", esc(label))
        } else {
            format!("<a href=\"{}\">{}</a>", esc(&href), esc(label))
        }
    };
    let mut s = format!(
        "<p>Show: {} | {} &nbsp; Years: {}</p>",
        link(t.years, false, &x.ticker, !t.index),
        link(t.years, true, "COMPOSITE (index)", t.index),
        crate::season::YEARS
            .iter()
            .map(|y| link(*y, t.index, &y.to_string(), *y == t.years))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let Some((first, last)) = &t.season.span else {
        s.push_str("<p class=\"mute\">No usable closes.</p>");
        return s;
    };
    s.push_str(&format!(
        "<p>{}: {} sessions, {} to {}. Asked for {} years; the data may hold less. A description of the past, not a forecast. <b>Not tested</b>.</p>",
        esc(name),
        t.season.n_days,
        esc(first),
        esc(last),
        t.years
    ));
    for (title, head, buckets) in [
        ("By weekday", "Weekday", &t.season.weekdays),
        ("By month", "Month", &t.season.months),
    ] {
        let share = |v: Option<f64>| Cell::text(&v.map_or("-".into(), |v| format!("{:.1}%", v * 100.0)));
        let rows: Vec<Vec<Cell>> = buckets
            .iter()
            .map(|b| {
                let thin = if b.n > 0 && b.n < crate::season::THIN {
                    " thin"
                } else {
                    ""
                };
                vec![
                    Cell::text(b.label),
                    share(b.up),
                    share(b.down),
                    share(b.up.zip(b.down).map(|(u, d)| (1.0 - u - d).max(0.0))),
                    Cell::pct(b.mean.map(|v| v * 100.0)),
                    Cell::text(&format!("{}{thin}", b.n)),
                ]
            })
            .collect();
        s.push_str(&format!("<h2>{title}</h2>"));
        s.push_str(&table(
            &[
                head,
                "Closed up",
                "Closed down",
                "Unchanged",
                "Average return",
                "Observations",
            ],
            &rows,
        ));
    }
    s.push_str(&details("How to read", "<p>Average return is the plain mean of close-to-close returns. Days within three days of a share-count change are left out, and no return crosses them. Rights issues and dividends are not adjusted. A month has one observation per year; fewer than 5 is marked thin. The first and last month of the range are partial and not counted.</p>"));
    s
}

fn stock_brokers_body(x: &Stock, b: &StockBrokers) -> String {
    let mut s = String::from("<h2>Transaction chart</h2>");
    let Some(tx) = &b.tx else {
        s.push_str(&format!(
            "<p class=\"mute\">{}</p>",
            if b.stored > 0 {
                "Fewer than 80% of the days with broker rows have a complete table, so nothing is shown."
            } else {
                "No broker data for this stock in this database."
            }
        ));
        return s;
    };
    let (first, last) = (
        b.period.first().map_or("", |d| d.as_str()),
        b.period.last().map_or("", |d| d.as_str()),
    );
    let gaps = if b.days < b.n_period {
        " The others are gaps and their net is not counted."
    } else {
        ""
    };
    s.push_str(&format!(
        "<p class=\"mute\">{} to {}: {} of {} traded sessions have a complete table.{gaps}</p>",
        esc(first),
        esc(last),
        b.days,
        b.n_period
    ));
    let mut lines: Vec<(Vec<f64>, bool)> = tx.groups.iter().map(|g| (g.clone(), false)).collect();
    lines.push((tx.sultan.clone(), true));
    s.push_str(&ui::lines_chart(&lines));
    let end = |v: &[f64]| v.iter().rev().copied().find(|x| x.is_finite());
    let swatch = |i: usize, label: &str| {
        Cell::raw(format!(
            "<span style=\"color:{}\">&#9632;</span> {}",
            LINE_COLORS[i],
            esc(label)
        ))
    };
    let houses: Vec<String> = tx
        .sultan_codes
        .iter()
        .map(|(c, v)| format!("{c} ({:+.1})", v / 1e9))
        .collect();
    let mut rows: Vec<Vec<Cell>> = crate::txchart::GROUPS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            vec![
                swatch(i, name),
                Cell::num(end(&tx.groups[i]).map(|v| v / 1e9), 1),
                Cell::text(""),
            ]
        })
        .collect();
    rows.push(vec![
        swatch(3, "Sultan (dashed)"),
        Cell::num(end(&tx.sultan).map(|v| v / 1e9), 1),
        Cell::text(&houses.join(", ")),
    ]);
    s.push_str(&table(&["Group", "Net (Rp bn)", "Houses"], &rows));
    s.push_str(&format!(
        "<p class=\"mute\">Close, same sessions (as stored, not adjusted):</p>{}",
        price_chart(&[("currentColor", b.closes.clone())], first, last)
    ));
    s.push_str(&details(
        "How to read",
        "<p>Each line adds up bought minus sold value from zero on the first day. A group is the house a trade went through, never the end client, so every group is an estimate. \
Sultan is not a fourth group: it is the three houses that ended with the largest net purchase, picked after the fact, so it ends high by construction and says nothing about what comes next.</p>",
    ));
    if !b.inventory.is_empty() {
        s.push_str("<h2>Broker inventory</h2>");
        s.push_str(&format!(
            "<p class=\"mute\">The five biggest net buyers and net sellers (Rp bn) over the {} complete sessions; incomplete days are left off this axis. <a href=\"/brokers?tab=inventory&amp;ticker={}\">Lots, investor filter and other periods (to the latest session)</a>.</p>",
            b.days,
            esc(&x.ticker)
        ));
        s.push_str(&inventory_view(&b.inventory, false));
    }
    s
}

fn window_links(x: &Stock, tab: &str) -> String {
    let mut s = String::from("<div class=\"tabs\">");
    for n in STOCK_WINDOWS {
        s.push_str(&format!(
            "<a class=\"{}\" href=\"/stock/{}?date={}&amp;tab={tab}&amp;n={n}\">{n} sessions</a>",
            if n == x.window { "on" } else { "" },
            esc(&x.ticker),
            esc(&x.session)
        ));
    }
    s.push_str("</div>");
    s
}

pub fn stock(ctx: &Ctx, x: &Stock, tab: Option<&str>) -> String {
    let items = [
        ("overview", "Overview"),
        ("flow", "Broker flow"),
        ("evidence", "Setup and evidence"),
        ("ownership", "Ownership"),
        ("season", "Seasonality"),
        ("tape", "Tape"),
        ("financials", "Financials"),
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
            s.push_str(&window_links(x, "flow"));
            let at_least = if x.streak == x.flow_history.len() && x.streak > 0 {
                "at least "
            } else {
                ""
            };
            s.push_str(&format!(
                "<p>Consecutive ACCUMULATING sessions up to {}: <b>{at_least}{}</b>.</p>",
                esc(&x.session),
                x.streak
            ));
            let count = |state: &str| x.flow_history.iter().filter(|d| d.state == state).count();
            s.push_str(&format!(
                "<p>Of the last {} sessions: ACCUMULATING {}, DISTRIBUTING {}, WASH {}, NEUTRAL {}, UNKNOWN {}.</p>",
                x.flow_history.len(),
                count("ACCUMULATING"),
                count("DISTRIBUTING"),
                count("WASH"),
                count("NEUTRAL"),
                count("UNKNOWN")
            ));
            let bars: Vec<(Option<f64>, &str)> = x
                .flow_history
                .iter()
                .rev()
                .map(|d| {
                    let colour = match d.state.as_str() {
                        "ACCUMULATING" => "var(--good)",
                        "DISTRIBUTING" => "var(--bad)",
                        _ => "var(--mute)",
                    };
                    (d.bpi3, colour)
                })
                .collect();
            if let (Some(newest), Some(oldest)) = (x.flow_history.first(), x.flow_history.last()) {
                s.push_str("<h2>bpi3 by session</h2>");
                s.push_str(&bar_chart(&bars, &oldest.date, &newest.date));
            }
            s.push_str(&details(
                "How to read",
                "<p>bpi3 is the share of one day's value held by the top three buyers minus that of the top three sellers. A bar above zero means buying was more concentrated than selling. \
Green marks ACCUMULATING and red DISTRIBUTING under the frozen 2.0.0 rules; grey is any other state; an empty slot is a session without stored flow. It describes the past and predicts nothing.</p>",
            ));
            if let Some(b) = &x.brokers {
                s.push_str(&stock_brokers_body(x, b));
            }
            s.push_str(&ladder("Top buyers", &x.buyers));
            s.push_str(&ladder("Top sellers", &x.sellers));
            let rows: Vec<Vec<Cell>> = x
                .flow_history
                .iter()
                .map(|d| {
                    vec![
                        Cell::text(&d.date),
                        Cell::text(&d.state),
                        Cell::num(d.bpi3, 3),
                        Cell::text(&d.overlap3.map_or("-".into(), |v| v.to_string())),
                        Cell::num(d.close, 0),
                        bn(d.value),
                    ]
                })
                .collect();
            s.push_str("<h2>Sessions</h2>");
            s.push_str(&table(
                &["Date", "State", "bpi3", "overlap3", "Close", "Value (Rp bn)"],
                &rows,
            ));
        }
        "ownership" => {
            if let Some(o) = &x.ownership {
                s.push_str(&ownership_body(o));
                s.push_str(&format!(
                    "<p><a href=\"{}\">Insider filings for {}</a></p>",
                    esc(&format!("/screener?tab=insider&ticker={}", x.ticker)),
                    esc(&x.ticker)
                ));
            }
        }
        "season" => {
            if let Some(t) = &x.season {
                s.push_str(&season_body(x, t));
            }
        }
        "tape" => {
            if let Some(t) = &x.tape {
                s.push_str(&tape_body(x, t));
            }
        }
        "financials" => {
            if let Some(f) = &x.financials {
                s.push_str(&financials_body(x, f));
            }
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
            s.push_str("<h2>Price</h2>");
            s.push_str(&window_links(x, "overview"));
            if let (Some(first), Some(last)) = (x.chart.first(), x.chart.last()) {
                s.push_str(&price_chart(
                    &[
                        ("currentColor", x.chart.iter().map(|d| Some(d.close)).collect()),
                        (LINE_COLORS[1], x.chart.iter().map(|d| d.ema20).collect()),
                        (LINE_COLORS[2], x.chart.iter().map(|d| d.ema50).collect()),
                    ],
                    &first.date,
                    &last.date,
                ));
                s.push_str(&format!(
                    "<p class=\"mute\">{} traded sessions. Close, <span style=\"color:{}\">EMA20</span>, <span style=\"color:{}\">EMA50</span>. \
Prices are adjusted for corporate actions, so older ones differ from the closes in the table below.</p>",
                    x.chart.len(),
                    LINE_COLORS[1],
                    LINE_COLORS[2]
                ));
            } else {
                s.push_str("<p class=\"mute\">No price history to draw.</p>");
            }
            let ind: Vec<Vec<Cell>> = x
                .indicators
                .iter()
                .map(|i| {
                    vec![
                        Cell::text(&i.group),
                        Cell::text(&i.name),
                        Cell::text(&i.value),
                        Cell::text(&i.note),
                    ]
                })
                .collect();
            s.push_str("<h2>Technical indicators</h2>");
            s.push_str(&table(&["Group", "Indicator", "Value", "Definition"], &ind));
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

pub const BROKER_TABS: [(&str, &str); 4] = [
    ("dominant", "One broker over half"),
    ("stalker", "Broker stalker"),
    ("inventory", "Broker inventory"),
    ("retail", "Retail flow"),
];

/// The tab to show: an unknown value falls back to the first.
pub fn broker_tab(raw: Option<&str>) -> &'static str {
    BROKER_TABS
        .iter()
        .map(|t| t.0)
        .find(|k| Some(*k) == raw)
        .unwrap_or(BROKER_TABS[0].0)
}

pub fn brokers_shell(ctx: &Ctx, tab: &str, body: &str) -> String {
    let (t, _) = tabs("/brokers", "", &BROKER_TABS, Some(tab));
    ui::page(
        ctx,
        "Brokers",
        "What did the brokers do: over half of a stock, one house, one stock over time?",
        &format!("{t}{body}"),
    )
}

pub struct RetailPage {
    pub sort: &'static str,
    /// First and last session of the window and how many it has; empty when there is no broker data.
    pub start: String,
    pub end: String,
    pub n_days: usize,
    pub built: crate::retail::Built,
}

fn retail_table(rows: &[crate::retail::Row], selling: bool, end: &str) -> String {
    if rows.is_empty() {
        return "<p class=\"mute\">No stock reaches either listing rule on this side.</p>".into();
    }
    let pct = |v: Option<f64>| Cell::pct(v.map(|x| x * 100.0));
    let price = |v: Option<f64>| grouped(v.filter(|x| *x != 0.0));
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            let mut last = format!("{:+.2}", r.last_net / 1e9);
            if r.last_day != end {
                last.push_str(&format!(" ({})", r.last_day));
            }
            vec![
                Cell::link(&format!("/stock/{}?tab=flow", r.ticker), &r.ticker),
                Cell::text(&format!("{:+.2}", r.net / 1e9)),
                Cell::text(&format!(
                    "{:+.1}%{}",
                    r.share * 100.0,
                    if r.rupiah_only { " (Rp rule)" } else { "" }
                )),
                Cell::text(&format!(
                    "{} of {}",
                    if selling { r.sold_days } else { r.bought_days },
                    r.days
                )),
                Cell::text(&format!("{} to {}", price(r.price.before), price(r.price.now))),
                pct(r.price.change),
                Cell::text(&format!("{} / {}", price(r.avg_buy), price(r.avg_sell))),
                pct(r.vs_avg),
                Cell::text(&last),
                Cell::num(Some(r.value / 1e9), 1),
            ]
        })
        .collect();
    table(
        &[
            "Stock",
            "Retail net (Rp bn)",
            "% of value",
            if selling { "Sold on" } else { "Bought on" },
            "Price before / now",
            "Change",
            "Retail avg buy / sell",
            if selling {
                "Now vs retail avg sell"
            } else {
                "Now vs retail avg buy"
            },
            "Last session (Rp bn)",
            "Value (Rp bn)",
        ],
        &body,
    )
}

pub fn retail_body(p: &RetailPage) -> String {
    if p.n_days == 0 {
        return "<p class=\"mute\">No broker table in this database.</p>".into();
    }
    let b = &p.built;
    let mut s = format!(
        "<p class=\"mute\">{} sessions, {} to {}. Retail brokers (a heuristic list; one broker serves many kinds of clients): {}. {} stocks have data; {} traded too little and {} have too few sessions.</p>",
        p.n_days,
        esc(&p.start),
        esc(&p.end),
        vg_core::cohort::brokers::RETAIL_BROKERS.join(", "),
        b.n_stocks,
        b.small,
        b.thin
    );
    s.push_str("<p><b>Tested, no edge.</b> Production tested this rule on 2023 to Nov 2026 (in-sample, 5-session return against stocks of the same size and liquidity): after sector and momentum controls neither list differs significantly from its peers, and both are far below trading costs. Not re-run here. Who traded, not a signal.</p>");
    s.push_str("<div class=\"tabs\">");
    for (k, l) in [("rp", "Sort by rupiah net"), ("share", "Sort by share of value")] {
        s.push_str(&format!(
            "<a href=\"/brokers?tab=retail&amp;sort={k}\"{}>{l}</a>",
            if k == p.sort { " class=\"on\"" } else { "" }
        ));
    }
    s.push_str("</div>");
    s.push_str(&format!(
        "<h2>Retail net selling ({})</h2>{}",
        b.sell.len(),
        retail_table(&b.sell, true, &p.end)
    ));
    s.push_str(&format!(
        "<h2>Retail net buying ({})</h2>{}",
        b.buy.len(),
        retail_table(&b.buy, false, &p.end)
    ));
    s.push_str(&details("How to read", "<p>Listed when the retail net is at least 5% of the stock's traded value or at least Rp50B (marked \"Rp rule\"), it traded at least Rp1B a session on average, and it has a broker table on at least 10 of the sessions. \"Before\" is the reference price before the first session; the change is chained day by day. \"Retail avg\" is the average price those brokers paid and received. A negative \"now vs avg\" means the stock trades below that price.</p>"));
    s
}

pub fn brokers(ctx: &Ctx, b: &Brokers) -> String {
    brokers_shell(ctx, "dominant", &dominant_body(b))
}

pub fn dominant_body(b: &Brokers) -> String {
    let mut s = String::new();
    let mut form = String::from("<form method=\"get\" action=\"/brokers\"><input type=\"hidden\" name=\"tab\" value=\"dominant\"><select name=\"date\">");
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
    s
}

pub struct StalkerPage {
    pub broker: Option<String>,
    pub window: usize,
    pub foreign_only: bool,
    /// (code, label) of the brokers offered.
    pub options: Vec<(String, String)>,
    pub days: Vec<String>,
    pub missing: Vec<String>,
    pub n_pairs: usize,
    pub n_complete: usize,
    pub buys: Vec<crate::stalker::Row>,
    pub sells: Vec<crate::stalker::Row>,
    pub n_buys: usize,
    pub n_sells: usize,
    pub total_net: Option<f64>,
}

fn stalk_table(rows: &[crate::stalker::Row]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::link(&format!("/stock/{}?tab=flow", r.ticker), &r.ticker),
                Cell::num(Some(r.net / 1e9), 2),
                Cell::num(Some(r.buy / 1e9), 2),
                Cell::num(Some(r.sell / 1e9), 2),
                Cell::num(r.avg_buy, 0),
                Cell::num(r.avg_sell, 0),
                Cell::text(&format!("{}/{}", r.side_days, r.days)),
                Cell::text(if r.steady() { "steady" } else { "" }),
            ]
        })
        .collect();
    table(
        &[
            "Stock",
            "Net (Rp bn)",
            "Bought",
            "Sold",
            "Avg buy",
            "Avg sell",
            "Days on its side",
            "",
        ],
        &body,
    )
}

pub fn stalker_body(p: &StalkerPage) -> String {
    let mut f = String::from("<form method=\"get\" action=\"/brokers\"><input type=\"hidden\" name=\"tab\" value=\"stalker\"><select name=\"broker\"><option value=\"\">Pick a broker</option>");
    for (code, label) in &p.options {
        f.push_str(&format!(
            "<option value=\"{0}\"{2}>{1}</option>",
            esc(code),
            esc(label),
            if p.broker.as_deref() == Some(code.as_str()) {
                " selected"
            } else {
                ""
            }
        ));
    }
    f.push_str("</select> <select name=\"window\">");
    for (n, label) in crate::stalker::WINDOWS {
        f.push_str(&format!(
            "<option value=\"{n}\"{}>{}</option>",
            if n == p.window { " selected" } else { "" },
            esc(label)
        ));
    }
    f.push_str(&format!("</select> <label><input type=\"checkbox\" name=\"foreign\" value=\"1\"{}> foreign houses only</label> <button type=\"submit\">Show</button></form>", if p.foreign_only { " checked" } else { "" }));
    let mut s = f;
    let Some(code) = &p.broker else {
        s.push_str(
            "<p class=\"mute\">Pick a broker and a window to see the stocks it bought and sold the most, net.</p>",
        );
        return s;
    };
    if p.days.is_empty() {
        s.push_str("<p class=\"mute\">No broker table in this database.</p>");
        return s;
    }
    s.push_str(&format!(
        "<p class=\"mute\">{} to {} ({} sessions with broker data; {} stock-days, {} complete).</p>",
        esc(p.days.first().map_or("", |d| d.as_str())),
        esc(p.days.last().map_or("", |d| d.as_str())),
        p.days.len(),
        p.n_pairs,
        p.n_complete
    ));
    if !p.missing.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">Sessions in the span with no broker table at all: {}.</p>",
            esc(&p.missing.join(", "))
        ));
    }
    if !crate::stalker::covered(p.n_pairs, p.n_complete) {
        s.push_str("<p><b>Not shown:</b> fewer than half of the window's stock-days have a complete broker table, so a few stocks would pass for the market.</p>");
        return s;
    }
    s.push_str(&format!(
        "<p>Broker <b>{}</b>: {} net-bought stocks, {} net-sold; total net {} Rp bn.</p>",
        esc(code),
        p.n_buys,
        p.n_sells,
        p.total_net.map_or("-".into(), |v| format!("{:.2}", v / 1e9))
    ));
    s.push_str(&format!(
        "<h2>Bought the most (top {})</h2>{}",
        p.buys.len(),
        stalk_table(&p.buys)
    ));
    s.push_str(&format!(
        "<h2>Sold the most (top {})</h2>{}",
        p.sells.len(),
        stalk_table(&p.sells)
    ));
    s.push_str(&details("How to read", "<p>Net = bought minus sold over complete stock-days of the window. A broker code is many clients, not one party. It shows what one house did, not why, and not what happens next: <b>Not tested</b>.</p>"));
    s
}

pub struct InvLine {
    pub code: String,
    pub name: String,
    pub buyer: bool,
    pub foreign: bool,
    pub steady: bool,
    pub last: f64,
    pub on_side: usize,
    pub days: usize,
    pub extreme: f64,
    pub vals: Vec<f64>,
}

pub struct InventoryPage {
    pub ticker: String,
    pub range: String,
    pub lots: bool,
    pub investor: String,
    pub n_all: usize,
    pub n_period: usize,
    pub days: Vec<String>,
    pub lines: Vec<InvLine>,
}

/// Running-net lines and their table.
fn inventory_view(lines_in: &[InvLine], lots: bool) -> String {
    let mut s = String::new();
    let lines: Vec<(Vec<f64>, bool)> = lines_in.iter().map(|l| (l.vals.clone(), !l.buyer)).collect();
    s.push_str(&ui::lines_chart(&lines));
    let div = if lots { 1.0 } else { 1e9 };
    let rows: Vec<Vec<Cell>> = lines_in
        .iter()
        .enumerate()
        .map(|(i, l)| {
            vec![
                Cell::raw(format!(
                    "<span style=\"color:{}\">&#9632;</span> {}",
                    ui::LINE_COLORS[i % ui::LINE_COLORS.len()],
                    esc(&format!("{} {}", l.code, l.name))
                )),
                Cell::text(if l.buyer { "Net buyer" } else { "Net seller" }),
                Cell::text(if l.foreign { "Foreign" } else { "Domestic" }),
                Cell::num(Some(l.last / div), if lots { 0 } else { 2 }),
                Cell::text(&format!("{}/{}", l.on_side, l.days)),
                Cell::num(Some(l.extreme / div), if lots { 0 } else { 2 }),
                Cell::text(if l.steady { "steady" } else { "" }),
            ]
        })
        .collect();
    s.push_str(&table(
        &[
            "Broker",
            "Side",
            "House",
            if lots { "Net (lots)" } else { "Net (Rp bn)" },
            "Days on its side",
            "Furthest (peak or trough)",
            "",
        ],
        &rows,
    ));
    s.push_str(&details(
        "How to read",
        "<p>The running net of the five biggest net buyers (solid lines) and five biggest net sellers (dashed) from zero on the first day. It is what each house added or gave up while we watched, not its holding. \
Steady: on its side on at least 70% of the sessions it traded and present on at least 60% of the sessions shown. Descriptive only: <b>Not tested</b>.</p>",
    ));
    s
}

pub fn inventory_body(p: &InventoryPage) -> String {
    let mut f = format!(
        "<form method=\"get\" action=\"/brokers\"><input type=\"hidden\" name=\"tab\" value=\"inventory\"><input name=\"ticker\" value=\"{}\" maxlength=\"4\" size=\"6\"> <select name=\"range\">",
        esc(&p.ticker)
    );
    for (k, _) in crate::inventory::RANGES {
        f.push_str(&format!(
            "<option{}>{k}</option>",
            if k == p.range { " selected" } else { "" }
        ));
    }
    f.push_str(&format!(
        "</select> <select name=\"unit\"><option value=\"value\"{}>Value</option><option value=\"lot\"{}>Lot</option></select> <select name=\"investor\">",
        if p.lots { "" } else { " selected" },
        if p.lots { " selected" } else { "" }
    ));
    for (k, l) in [
        ("all", "All"),
        ("domestic", "Domestic brokers"),
        ("foreign", "Foreign brokers"),
    ] {
        f.push_str(&format!(
            "<option value=\"{k}\"{}>{l}</option>",
            if k == p.investor { " selected" } else { "" }
        ));
    }
    f.push_str("</select> <button type=\"submit\">Show</button></form>");
    let mut s = f;
    if p.days.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">{}: {}</p>",
            esc(&p.ticker),
            if p.n_all > 0 {
                "fewer than 80% of the days with broker rows have a complete table, so nothing is shown."
            } else {
                "no broker data for this stock in this database."
            }
        ));
        return s;
    }
    s.push_str(&format!(
        "<p class=\"mute\">{}: {} complete sessions, {} to {} ({} traded sessions in the period; {} without a complete table are not on the chart).</p>",
        esc(&p.ticker),
        p.days.len(),
        esc(&p.days[0]),
        esc(p.days.last().map_or("", |d| d.as_str())),
        p.n_period,
        p.n_period.saturating_sub(p.days.len())
    ));
    s.push_str(&inventory_view(&p.lines, p.lots));
    s
}

pub const SCREENER_TABS: [(&str, &str); 5] = [
    ("setup", "Setup"),
    ("foreign", "Foreign flow"),
    ("brokers", "Broker flow"),
    ("movers", "Price movers"),
    ("insider", "Insider filings"),
];

pub fn screener_tab(raw: Option<&str>) -> &'static str {
    SCREENER_TABS
        .iter()
        .map(|t| t.0)
        .find(|k| Some(*k) == raw)
        .unwrap_or(SCREENER_TABS[0].0)
}

pub struct ScreenerPage {
    pub tab: &'static str,
    pub horizon: &'static str,
    pub session: String,
    pub sessions: Vec<String>,
    /// The sessions the horizon covers, oldest first.
    pub days: Vec<String>,
    pub foreign_buy: Vec<crate::screener::Listed>,
    pub foreign_sell: Vec<crate::screener::Listed>,
    pub n_buy: usize,
    pub n_sell: usize,
    /// Broker flow: (stocks ranked from, rows of (ticker, net)) for foreign buying and selling, retail buying and selling.
    pub brokers: [(usize, Vec<(String, f64)>); 4],
    pub movers: Movers,
    pub setup: Option<SetupScreen>,
}

pub struct SetupScreen {
    pub filter: crate::setupscreen::Filter,
    /// Stocks that traded on the session, before any filter.
    pub n_all: usize,
    pub counts: (usize, usize, usize),
    /// (row, day change as a fraction).
    pub rows: Vec<(vg_record::compute::Row, Option<f64>)>,
}

#[derive(Default)]
pub struct Movers {
    pub board: &'static str,
    pub liquid: bool,
    pub regular: bool,
    /// Stocks with a close on the session.
    pub n_stocks: usize,
    pub rows: Vec<crate::movers::Ranked>,
    /// Per board, its first few stocks under the same switches.
    pub leaders: Vec<Vec<crate::movers::Ranked>>,
}

fn screener_form(p: &ScreenerPage) -> String {
    let mut f = format!("<form method=\"get\" action=\"/screener\"><input type=\"hidden\" name=\"tab\" value=\"{}\"><select name=\"date\">", p.tab);
    for d in &p.sessions {
        f.push_str(&format!(
            "<option value=\"{0}\"{1}>{0}</option>",
            esc(d),
            if *d == p.session { " selected" } else { "" }
        ));
    }
    if let Some(x) = &p.setup {
        let f_ = x.filter;
        f.push_str("</select>");
        let mut select = |name: &str, any: &str, options: &[(&str, &str)], current: &str| {
            f.push_str(&format!(" <select name=\"{name}\">"));
            if !any.is_empty() {
                f.push_str(&format!("<option value=\"\">{any}</option>"));
            }
            for (k, l) in options {
                f.push_str(&format!(
                    "<option value=\"{k}\"{}>{l}</option>",
                    if *k == current { " selected" } else { "" }
                ));
            }
            f.push_str("</select>");
        };
        let same = |v: &[&'static str]| v.iter().map(|x| (*x, *x)).collect::<Vec<_>>();
        select(
            "status",
            "Any status",
            &same(&crate::setupscreen::STATUSES),
            f_.status.unwrap_or(""),
        );
        select(
            "state",
            "Any flow state",
            &same(&crate::setupscreen::STATES),
            f_.state.unwrap_or(""),
        );
        select(
            "trend",
            "Any trend",
            &same(&crate::setupscreen::TRENDS),
            f_.trend.unwrap_or(""),
        );
        select(
            "liquid",
            "",
            &[("1", "Liquid only (Rp5B)"), ("0", "All stocks")],
            if f_.liquid { "1" } else { "0" },
        );
        select("sort", "", &crate::setupscreen::SORTS, f_.sort);
        f.push_str(" <button type=\"submit\">Show</button></form>");
        return f;
    }
    if p.tab == "movers" {
        f.push_str("</select>");
        f.push_str(&format!(
            "<input type=\"hidden\" name=\"board\" value=\"{}\">",
            p.movers.board
        ));
        for (name, on) in [("liquid", p.movers.liquid), ("reg", p.movers.regular)] {
            if on {
                f.push_str(&format!("<input type=\"hidden\" name=\"{name}\" value=\"1\">"));
            }
        }
        f.push_str(" <button type=\"submit\">Show</button></form>");
        return f;
    }
    f.push_str("</select> <select name=\"h\">");
    for (k, l) in [("1d", "The session itself"), ("5d", "5 sessions before it")] {
        f.push_str(&format!(
            "<option value=\"{k}\"{}>{l}</option>",
            if k == p.horizon { " selected" } else { "" }
        ));
    }
    f.push_str("</select> <button type=\"submit\">Show</button></form>");
    f
}

fn rp_bn(v: f64) -> String {
    format!("{:+.2}", v / 1e9)
}

fn listed_table(rows: &[crate::screener::Listed]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::link(&format!("/stock/{}?tab=flow", r.ticker), &r.ticker),
                Cell::text(&rp_bn(r.net)),
                Cell::num(Some(r.share * 100.0), 1),
                Cell::num(r.close, 0),
                Cell::num(r.day_change().map(|c| c * 100.0), 1),
            ]
        })
        .collect();
    table(&["Stock", "Net (Rp bn)", "% of traded value", "Close", "Day %"], &body)
}

fn broker_list(title: &str, total: usize, rows: &[(String, f64)]) -> String {
    let body: Vec<Vec<Cell>> = rows
        .iter()
        .map(|(t, v)| vec![Cell::link(&format!("/stock/{t}?tab=flow"), t), Cell::text(&rp_bn(*v))])
        .collect();
    format!(
        "<h2>{}</h2><p class=\"mute\">{} stocks with a complete broker table on every day.</p>{}",
        esc(title),
        total,
        table(&["Stock", "Net (Rp bn)"], &body)
    )
}

fn grouped(v: Option<f64>) -> String {
    let Some(v) = v else { return "-".into() };
    let digits = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0.0 {
        format!("-{out}")
    } else {
        out
    }
}

fn movers_href(p: &ScreenerPage, board: &str, liquid: bool, regular: bool) -> String {
    let mut h = format!("/screener?tab=movers&date={}&board={board}", p.session);
    if liquid {
        h.push_str("&liquid=1");
    }
    if regular {
        h.push_str("&reg=1");
    }
    h
}

fn movers_body(p: &ScreenerPage) -> String {
    let m = &p.movers;
    let chip = |href: String, label: &str, on: bool| {
        format!(
            "<a href=\"{}\"{}>{}</a>",
            esc(&href),
            if on { " class=\"on\"" } else { "" },
            esc(label)
        )
    };
    let mut s = String::from("<div class=\"tabs\">");
    for (k, l) in crate::movers::BOARDS {
        s.push_str(&chip(movers_href(p, k, m.liquid, m.regular), l, k == m.board));
    }
    s.push_str("</div><div class=\"tabs\">");
    s.push_str(&chip(
        movers_href(p, m.board, !m.liquid, m.regular),
        "Liquid only",
        m.liquid,
    ));
    s.push_str(&chip(
        movers_href(p, m.board, m.liquid, !m.regular),
        "Regular board only",
        m.regular,
    ));
    s.push_str("</div>");
    s.push_str(&format!(
        "<p class=\"mute\">Session {}: {} stocks with a close. End of day, not live.</p>",
        esc(&p.session),
        m.n_stocks
    ));
    let leaders: Vec<Vec<Cell>> = crate::movers::BOARDS
        .iter()
        .zip(&m.leaders)
        .map(|((k, l), top)| {
            let mut row = vec![Cell::link(&movers_href(p, k, m.liquid, m.regular), l)];
            for i in 0..crate::movers::PREVIEW {
                row.push(top.get(i).map_or(Cell::text("-"), |r| {
                    Cell::link(&format!("/stock/{}", r.stock.ticker), &r.stock.ticker)
                }));
            }
            row
        })
        .collect();
    s.push_str("<h2>Leaders of every ranking</h2>");
    s.push_str(&table(&["Ranking", "1", "2", "3"], &leaders));
    let body: Vec<Vec<Cell>> = m
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let cap = r.stock.market_cap();
            let turn = match (r.traded.value, cap) {
                (Some(v), Some(c)) => Some(v / c * 100.0),
                _ => None,
            };
            vec![
                Cell::num(Some((i + 1) as f64), 0),
                Cell::link(&format!("/stock/{}", r.stock.ticker), &r.stock.ticker),
                Cell::text(&grouped(r.stock.close)),
                Cell::pct(r.stock.change().map(|c| c * 100.0)),
                Cell::num(r.traded.value.map(|v| v / 1e9), 2),
                Cell::text(&grouped(r.traded.volume.map(|v| v / 100.0))),
                Cell::text(&grouped(r.traded.freq)),
                Cell::text(&grouped(cap.map(|c| c / 1e9))),
                Cell::num(turn, 2),
            ]
        })
        .collect();
    let label = crate::movers::BOARDS
        .iter()
        .find(|b| b.0 == m.board)
        .map_or("", |b| b.1);
    s.push_str(&format!("<h2>{}</h2>", esc(label)));
    if body.is_empty() {
        s.push_str("<p class=\"mute\">No stock qualifies for this ranking on this session.</p>");
    } else {
        s.push_str(&table(
            &[
                "#",
                "Stock",
                "Price",
                "Change",
                "Value (Rp bn)",
                "Volume (lots)",
                "Frequency",
                "Market cap (Rp bn)",
                "Turnover %",
            ],
            &body,
        ));
    }
    s.push_str(&details("How to read", "<p>A plain sort of the day's numbers from the IDX stock summary, not a pattern or a score: <b>Not tested</b> as a signal. Liquid only keeps stocks that traded more than Rp5B that day. Regular board only takes the negotiated and cash board off value, volume and frequency. Market cap is close times listed shares; turnover is value traded divided by market cap.</p>"));
    s
}

fn setup_body(p: &ScreenerPage, x: &SetupScreen) -> String {
    let (a, b, c) = x.counts;
    let mut s = format!(
        "<p class=\"mute\">Session {}: {} of {} traded stocks pass the filters. Arms on this session: A {a}, B {b}, C {c} (<a href=\"/setups?date={0}\">zone and levels</a>). <b>Not tested</b>.</p>",
        esc(&p.session),
        x.rows.len(),
        x.n_all
    );
    let body: Vec<Vec<Cell>> = x
        .rows
        .iter()
        .map(|(r, change)| {
            let arms: String = [(r.arm_a, "A"), (r.arm_b, "B"), (r.arm_c, "C")]
                .iter()
                .filter(|a| a.0)
                .map(|a| a.1)
                .collect::<Vec<_>>()
                .join(" ");
            vec![
                Cell::link(
                    &format!("/stock/{}?tab=evidence&date={}", r.ticker, p.session),
                    &r.ticker,
                ),
                Cell::text(&grouped(r.close)),
                Cell::pct(change.map(|v| v * 100.0)),
                Cell::num(r.day_value.map(|v| v / 1e9), 1),
                Cell::text(r.flow_state),
                Cell::num(r.bpi3, 3),
                Cell::text(&r.overlap3.map_or("-".into(), |v| v.to_string())),
                Cell::text(r.trend.unwrap_or("-")),
                Cell::text(r.status),
                Cell::text(&arms),
            ]
        })
        .collect();
    s.push_str(&table(
        &[
            "Stock",
            "Close",
            "Day",
            "Value (Rp bn)",
            "Flow state",
            "BPI 3",
            "Overlap 3",
            "Trend",
            "Status",
            "Arms",
        ],
        &body,
    ));
    s.push_str(&details("How to read", "<p>Flow state and BPI come from the stored broker ladder; trend from the EMAs of the adjusted close; status and arms from the frozen D rules, the same as the Setups page. UNKNOWN means a figure the rule needs is missing: no stored flow for the stock on that day, or too little price history for the indicators. Production's HAKA, tags and divergence columns are not built.</p>"));
    s
}

pub fn screener(ctx: &Ctx, p: &ScreenerPage) -> String {
    let (t, _) = tabs(
        "/screener",
        &format!("date={}&h={}", p.session, p.horizon),
        &SCREENER_TABS,
        Some(p.tab),
    );
    let mut s = t;
    s.push_str(&screener_form(p));
    if p.days.is_empty() {
        s.push_str("<p class=\"mute\">No sessions in this database.</p>");
        return ui::page(
            ctx,
            "Screener",
            "Which stocks were bought or sold most by foreign and retail flow?",
            &s,
        );
    }
    if let Some(x) = &p.setup {
        s.push_str(&setup_body(p, x));
        return ui::page(ctx, "Screener", "Which stocks are in which setup state?", &s);
    }
    if p.tab == "movers" {
        s.push_str(&movers_body(p));
        return ui::page(ctx, "Screener", "What moved the most?", &s);
    }
    s.push_str(&format!(
        "<p class=\"mute\">Window: {} to {} ({} sessions). Session {}.</p>",
        esc(&p.days[0]),
        esc(p.days.last().map_or("", |d| d.as_str())),
        p.days.len(),
        esc(&p.session)
    ));
    if p.tab == "brokers" {
        s.push_str(&broker_list(
            "Foreign brokers buying most",
            p.brokers[0].0,
            &p.brokers[0].1,
        ));
        s.push_str(&broker_list(
            "Foreign brokers selling most",
            p.brokers[1].0,
            &p.brokers[1].1,
        ));
        s.push_str(&broker_list(
            "Retail brokers buying most",
            p.brokers[2].0,
            &p.brokers[2].1,
        ));
        s.push_str(&broker_list(
            "Retail brokers selling most",
            p.brokers[3].0,
            &p.brokers[3].1,
        ));
        s.push_str(&details("How to read", "<p>Net of the houses in the shared foreign and retail broker lists, from the complete broker table (every house, buying and selling). A stock is ranked only when it has a complete table on every day of the window. A broker code is many clients. Describes who traded, not what happens next: <b>Not tested</b>.</p>"));
    } else {
        s.push_str(&format!(
            "<p>{} stocks net bought and {} net sold by foreign accounts pass the listing rules; top {} of each.</p>",
            p.n_buy,
            p.n_sell,
            crate::screener::LIMIT
        ));
        s.push_str(&format!(
            "<h2>Foreign net buying</h2>{}<h2>Foreign net selling</h2>{}",
            listed_table(&p.foreign_buy),
            listed_table(&p.foreign_sell)
        ));
        s.push_str(&details("How to read", "<p>Foreign net as IDX reports it (accounts, not broker codes): shares bought minus sold times the day's average price. Listed when the stock traded at least Rp1B a session on average and the net is at least 5% of traded value or at least Rp50B. The \"5 sessions before it\" window leaves out the session itself, as in production. Descriptive only: <b>Not tested</b>.</p>"));
    }
    ui::page(
        ctx,
        "Screener",
        "Which stocks were bought or sold most by foreign and retail flow?",
        &s,
    )
}

pub struct Coverage {
    pub window: usize,
    /// Oldest first.
    pub days: Vec<String>,
    /// In the order of `coverage::SOURCES`.
    pub sources: Vec<crate::coverage::Source>,
    /// The cell that was asked about: (source key, day, reference day, missing codes).
    pub missing: Option<(&'static str, String, Option<String>, Vec<String>)>,
}

const SYSTEM_TABS: [(&str, &str); 3] = [("status", "Status"), ("coverage", "Coverage"), ("pipeline", "Pipeline")];

fn pipeline_body(p: &Option<crate::pipeline::Pipeline>) -> String {
    use crate::pipeline::{is_bad, FEED_DAYS};
    let Some(p) = p else {
        return "<p class=\"mute\">This database has no stage log (<code>run_log</code>) or feed log (<code>feed_call_log</code>) to read.</p>".into();
    };
    let col = p.reference().unwrap_or(0);
    let (ran, bad) = p.counts_at(col);
    let newest = p.dates.get(col).map_or("-", String::as_str);
    let note = if col > 0 {
        "newer dates are not finished"
    } else {
        "in the stage log"
    };
    let mut s = tiles(&[
        tile("Newest finished batch", newest, note),
        tile("Stages that ran", &ran.to_string(), "on that date"),
        tile("Ended badly", &bad.to_string(), "error or blocked"),
    ]);
    let rows: Vec<Vec<Cell>> = p
        .stages
        .iter()
        .map(|st| {
            let mut row = vec![Cell::text(&st.phase)];
            row.extend(st.cells.iter().map(|c| match c {
                None => Cell::text("-"),
                Some(o) => {
                    let again = if o.attempts > 1 {
                        format!(" x{}", o.attempts)
                    } else {
                        String::new()
                    };
                    let label = if o.status == "ok" {
                        format!("ok {}{again}", o.rows)
                    } else {
                        format!("{}{again}", o.status.to_uppercase())
                    };
                    if is_bad(&o.status) {
                        Cell::raw(format!("<span class=\"dn\">{}</span>", esc(&label)))
                    } else {
                        Cell::text(&label)
                    }
                }
            }));
            row
        })
        .collect();
    let mut head = vec!["Stage"];
    head.extend(p.dates.iter().map(String::as_str));
    s.push_str("<h2>Stages of the nightly batch</h2>");
    s.push_str(&table(&head, &rows));
    let feed: Vec<Vec<Cell>> = p
        .feed
        .iter()
        .take(FEED_DAYS)
        .map(|f| {
            vec![
                Cell::text(&f.day),
                Cell::text(&f.calls),
                Cell::text(&f.failed),
                Cell::text(&f.commands),
            ]
        })
        .collect();
    s.push_str("<h2>Feed calls per day</h2>");
    s.push_str(&table(&["Day", "Calls", "Failed", "Commands"], &feed));
    s.push_str(&details("How to read", "<p>Each cell is how the last attempt of a stage ended on that batch date, with the rows it wrote; <i>xN</i> means the stage logged N lines that day (a per-stock stage logs one per stock, a retried stage one per try). Only <b>error</b> and <b>blocked</b> are shown in red: <i>partial</i>, <i>deferred</i>, <i>skipped</i> and <i>no_data</i> are stated as they are, not judged. An empty cell means the stage did not run that day. Error messages are not read here. Feed calls are what the batch asked of the data feed that day; the plan limit is not stored in the database.</p>"));
    s
}

fn coverage_body(c: &Coverage) -> String {
    use crate::coverage::{Level, SOURCES, WINDOWS};
    let mut s = format!(
        "<p>Last {} trading days: {}</p>",
        c.days.len(),
        WINDOWS
            .iter()
            .map(|w| if *w == c.window {
                format!("<b>{w}</b>")
            } else {
                format!("<a href=\"/system?tab=coverage&amp;days={w}\">{w}</a>")
            })
            .collect::<Vec<_>>()
            .join(" | ")
    );
    if let Some((key, day, reference, names)) = &c.missing {
        let label = SOURCES.iter().find(|x| x.0 == *key).map_or(*key, |x| x.1);
        s.push_str(&format!("<h2>{} on {}</h2>", esc(label), esc(day)));
        match reference {
            None => s.push_str("<p class=\"mute\">No normal day nearby to compare with.</p>"),
            Some(r) => s.push_str(&format!(
                "<p>{} codes present on {} are absent{}</p>",
                names.len(),
                esc(r),
                if names.is_empty() {
                    ".".to_string()
                } else {
                    format!(": {}", esc(&names.join(", ")))
                }
            )),
        }
    }
    let summary: Vec<Vec<Cell>> = SOURCES
        .iter()
        .zip(&c.sources)
        .map(|((_, label), g)| {
            vec![
                Cell::text(label),
                Cell::text(&g.baseline.map_or("-".into(), |b| format!("{b:.0}"))),
                Cell::text(g.start.as_deref().unwrap_or("-")),
                Cell::text(&g.partial.to_string()),
                Cell::text(&g.gap.to_string()),
            ]
        })
        .collect();
    s.push_str(&table(
        &["Source", "Normal", "First day", "Partial days", "Gap days"],
        &summary,
    ));
    let rows: Vec<Vec<Cell>> = c
        .days
        .iter()
        .enumerate()
        .rev()
        .map(|(i, d)| {
            let mut row = vec![Cell::text(d)];
            for ((key, _), g) in SOURCES.iter().zip(&c.sources) {
                let (level, n) = g.cells[i];
                let href = format!("/system?tab=coverage&days={}&date={d}&source={key}", c.window);
                row.push(match level {
                    Level::Ok => Cell::text(&n.to_string()),
                    Level::None => Cell::text("-"),
                    Level::Partial => Cell::link(&href, &format!("partial {n}")),
                    Level::Gap => Cell::link(&href, &format!("GAP {n}")),
                });
            }
            row
        })
        .collect();
    let mut head = vec!["Day"];
    head.extend(SOURCES.iter().map(|x| x.1));
    s.push_str(&table(&head, &rows));
    s.push_str(&details("How to read", "<p>Normal is the median count from the first day with data. Below 90 percent of normal is partial, below half is a gap. The broker ladder is compared with the stocks that traded above Rp5 billion that day. Select a partial or gap cell to list what is absent compared with the nearest normal day. This is the data in this database only.</p>"));
    s
}

pub fn system(ctx: &Ctx, h: &System) -> String {
    let (mut s, shown) = tabs(
        "/system",
        "",
        &SYSTEM_TABS,
        Some(if h.coverage.is_some() {
            "coverage"
        } else if h.pipeline.is_some() {
            "pipeline"
        } else {
            "status"
        }),
    );
    if let Some(p) = &h.pipeline {
        s.push_str(&pipeline_body(p));
        return ui::page(
            ctx,
            "System",
            "Did the nightly batch finish, and what did it ask of the feed?",
            &s,
        );
    }
    if let Some(c) = &h.coverage {
        debug_assert_eq!(shown, "coverage");
        s.push_str(&coverage_body(c));
        return ui::page(
            ctx,
            "System",
            "Is the data here complete and is the recorder running?",
            &s,
        );
    }
    s.push_str(&tiles(&[tile("Latest session", &h.latest_session, "in this database")]));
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
    if let Some(sh) = &h.shadow {
        s.push_str("<h2>Shadow compute (stage 6)</h2>");
        s.push_str(&tiles(&[
            tile(
                "Days same",
                &format!("{} of 20", sh.same_days),
                "Rust equals Python, from 2026-12-11",
            ),
            tile("Days different", &sh.different_days, "latest row per session"),
        ]));
        let rows: Vec<Vec<Cell>> = sh
            .rows
            .iter()
            .map(|r| r.iter().map(|c| Cell::text(c)).collect())
            .collect();
        s.push_str(&table(
            &[
                "Session",
                "Status",
                "Rust tickers",
                "Python tickers",
                "Cells different",
                "Tags different",
                "At (WIB)",
            ],
            &rows,
        ));
        s.push_str("<p class=\"note\">Rust recomputes the session from stored data and compares it with what Python stored. It proves the computation, not the data collection. Details: <code>deploy/check_shadow.sql</code>.</p>");
    }
    ui::page(
        ctx,
        "System",
        "Is the data here complete and is the recorder running?",
        &s,
    )
}

/// Return figures are never computed here: forward evidence comes only from the VPS recorder rows, evaluated by `vg-record eval` on a VPS export.
pub fn eval(ctx: &Ctx, e: &EvalPage, tab: Option<&str>) -> String {
    let items = [
        ("forward", "Forward A/B/C"),
        ("sealed", "Sealed retrospective test"),
        ("patterns", "Production patterns"),
    ];
    let (t, shown) = tabs("/eval", "", &items, tab);
    let mut s = t;
    match shown {
        "sealed" => s.push_str(&sealed_body()),
        "patterns" => s.push_str(
            "<p>The track record, edge test and stop and target test of the production patterns stay in the production system (Python). \
They are not copied here: this version shows no return figure, and their data is not in the local sandbox.</p>\
<p>They measure other rules. They say nothing about arms A, B and C, which stay <b>Not tested</b> until their own forward record is large enough.</p>",
        ),
        _ => s.push_str(&forward_body(e)),
    }
    ui::page(ctx, "Evaluation", "Do the arms have evidence yet?", &s)
}

fn forward_body(e: &EvalPage) -> String {
    let p = crate::evidence::progress(&e.recorded);
    let (min_b, min_days) = (vg_record::eval::MIN_SIGNALS, vg_record::eval::MIN_DAYS);
    let mut s = format!("<p>{}</p>", badge("Not tested"));
    s.push_str(&tiles(&[
        tile("B signals", &p.b.to_string(), &format!("of {min_b} needed")),
        tile(
            "Days with a B signal",
            &p.b_days.to_string(),
            &format!("of {min_days} needed"),
        ),
        tile(
            "Forward sessions",
            &p.forward_sessions.to_string(),
            &format!("{} late, not counted", p.late_sessions),
        ),
        tile("A / C signals", &format!("{} / {}", p.a, p.c), "forward sessions"),
    ]));
    s.push_str(&format!(
        "<p><progress max=\"{min_b}\" value=\"{}\"></progress> {} of {min_b} B signals</p>",
        p.b.min(min_b),
        p.b
    ));
    s.push_str(&format!(
        "<p><b>Returns withheld.</b> No return figure is shown on this page; <code>vg-record eval</code> holds them until both minimums are met. \
Pre-registration (FORWARD-QUESTIONS-1): <b>{}</b>.</p><p>These counts come from this database. A local sandbox is <b>not</b> forward evidence.</p>",
        if e.registry_approved { "approved" } else { "not approved yet" }
    ));
    let rows: Vec<Vec<Cell>> = e
        .recorded
        .iter()
        .map(|r| {
            vec![
                Cell::link(&format!("/setups?date={}", r.session), &r.session),
                Cell::text(&if r.session.as_str() < vg_record::forward::FIRST_SESSION {
                    format!("{} (before the registered start, not counted)", r.evidence)
                } else {
                    r.evidence.clone()
                }),
                Cell::text(&r.tickers.to_string()),
                Cell::text(&r.a.to_string()),
                Cell::text(&r.b.to_string()),
                Cell::text(&r.c.to_string()),
            ]
        })
        .collect();
    s.push_str("<h2>Recorded sessions</h2>");
    s.push_str(&table(&["Session", "Label", "Stocks", "A", "B", "C"], &rows));
    s.push_str(&details(
        "How to read",
        "<p>A: flow ACCUMULATING and liquid. B: status PRIME. C: technical only. A row is forward only when it was written before 08:00 WIB the next day, and counting starts with the session of 2026-12-10. \
The minimum applies to signals that can be measured (a trade the next day and a close five sessions later), so the count used for the verdict can be lower than the count here.</p>\
<p>Registered questions: B better than C, B better than A (the two primary ones); A better than all liquid stocks (secondary); the life cycle of B setups (descriptive).</p>",
    ));
    s
}

fn sealed_body() -> String {
    let mut s = String::from(
        "<p>The sealed period 2025-01-01 to 2026-12-02 was opened once. Arm B had 153 signals on 109 days, fewer than the 300 signals needed, so the result was <b>Inconclusive</b>. \
It is not repeated and not used to tune anything (docs/registry/SEALED-TEST-1.md). It is retrospective, not forward evidence.</p>",
    );
    s.push_str(&badge("Inconclusive"));
    let rows: Vec<Vec<Cell>> = [
        ("Liquid universe", "85,563", "457"),
        ("A (flow only)", "8,651", "457"),
        ("B (PRIME)", "153", "109"),
        ("C (technical only)", "1,696", "349"),
    ]
    .iter()
    .map(|(g, n, d)| vec![Cell::text(g), Cell::text(n), Cell::text(d)])
    .collect();
    s.push_str(&table(&["Group", "Signals", "Days"], &rows));
    s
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

pub struct InsiderPage {
    pub params: crate::insider::Params,
    pub view: crate::insider::View,
}

fn select_options(items: &[(&str, &str)], current: &str, any: &str) -> String {
    let mut s = format!("<option value=\"\">{}</option>", esc(any));
    for (k, label) in items {
        s.push_str(&format!(
            "<option value=\"{}\"{}>{}</option>",
            esc(k),
            if *k == current { " selected" } else { "" },
            esc(label)
        ));
    }
    s
}

fn insider_form(p: &crate::insider::Params) -> String {
    use crate::insider::{ACTIONS, ROLES, SORTS};
    format!(
        "<form method=\"get\" action=\"/screener\"><input type=\"hidden\" name=\"tab\" value=\"insider\">\
<input type=\"date\" name=\"from\" value=\"{}\"> to <input type=\"date\" name=\"to\" value=\"{}\"> \
<input name=\"ticker\" value=\"{}\" placeholder=\"Stock\" size=\"6\"> \
<select name=\"action\">{}</select> <select name=\"role\">{}</select> <select name=\"sort\">{}</select> \
<select name=\"market\"><option value=\"1\"{}>Market buys and sells</option><option value=\"0\"{}>All rows</option></select> \
{}<button type=\"submit\">Show</button></form>",
        esc(&p.from),
        esc(&p.to),
        esc(&p.ticker),
        select_options(&ACTIONS, p.action, "Any action"),
        select_options(&ROLES, p.role, "Any reporter"),
        select_options(&SORTS, p.sort, "Newest first").replacen("<option value=\"\">Newest first</option>", "", 1),
        if p.market { " selected" } else { "" },
        if p.market { "" } else { " selected" },
        if p.name.is_empty() {
            String::new()
        } else {
            format!("<input type=\"hidden\" name=\"name\" value=\"{}\">", esc(&crate::insider::encode(&p.name)))
        },
    )
}

fn insider_body(i: &InsiderPage) -> String {
    use crate::insider::{FULL_SINCE, PER_PAGE};
    use crate::market::{rp, thousands};
    let (p, v) = (&i.params, &i.view);
    let mut s = insider_form(p);
    s.push_str(&format!(
        "<p>Filed {} to {}: {} rows for {} stocks; {} listed{}.</p>",
        esc(&p.from),
        esc(&p.to),
        v.total,
        v.n_stocks,
        v.n_shown,
        if v.n_hidden > 0 && p.market {
            format!(
                ", {} not market buys or sells hidden (<a href=\"{}\">show all</a>)",
                v.n_hidden,
                esc(&p.link(&[("market", "0".into())]))
            )
        } else {
            String::new()
        }
    ));
    if !v.reasons.is_empty() {
        let r: Vec<String> = v.reasons.iter().map(|(k, n)| format!("{} {}", esc(k), n)).collect();
        s.push_str(&format!(
            "<p class=\"mute\">Not market buys or sells: {}.</p>",
            r.join(", ")
        ));
    }
    if !p.name.is_empty() {
        s.push_str(&format!(
            "<p>Only reporter <b>{}</b> (<a href=\"{}\">clear</a>).</p>",
            esc(&p.name),
            esc(&p.link(&[("name", String::new())]))
        ));
    }
    if v.partial {
        s.push_str(&format!("<p class=\"mute\">Collection is complete from {FULL_SINCE}; earlier months hold far fewer filings, so a count before that day understates what was reported.</p>"));
    }
    if v.unparsed > 0 {
        s.push_str(&format!(
            "<p class=\"mute\">{} filings in the range have no parsed form row; they are not listed here.</p>",
            v.unparsed
        ));
    }
    if !v.stocks.is_empty() {
        let rows: Vec<Vec<Cell>> = v
            .stocks
            .iter()
            .map(|t| {
                vec![
                    Cell::link(&format!("/stock/{}", t.ticker), &t.ticker),
                    Cell::text(&format!("{}", t.buy_n)),
                    Cell::text(&if t.buy_v > 0.0 {
                        rp(Some(t.buy_v), false)
                    } else {
                        "-".into()
                    }),
                    Cell::text(&format!("{}", t.sell_n)),
                    Cell::text(&if t.sell_v > 0.0 {
                        rp(Some(t.sell_v), false)
                    } else {
                        "-".into()
                    }),
                    Cell::text(&format!("{}", t.no_value)),
                ]
            })
            .collect();
        s.push_str("<h2>Largest reported buys and sells by stock</h2>");
        s.push_str(&table(
            &["Stock", "Buys", "Buy value", "Sells", "Sell value", "No value"],
            &rows,
        ));
    }
    let rows: Vec<Vec<Cell>> = v
        .rows
        .iter()
        .map(|r| {
            let value = match r.value {
                None => "-".to_string(),
                Some(x) if r.estimated => format!("{} (est.)", rp(Some(x), false)),
                Some(x) => rp(Some(x), false),
            };
            let who = Cell::link(&p.link(&[("name", r.name.clone())]), &r.name);
            let act = match r.action {
                "buy" => format!("<span class=\"up\">{}</span>", esc(r.action_word)),
                "sell" => format!("<span class=\"dn\">{}</span>", esc(r.action_word)),
                _ => esc(r.action_word),
            };
            let note = match (r.not_market, r.purpose.is_empty()) {
                (Some(why), _) => format!("not market: {why}"),
                (None, false) => r.purpose.clone(),
                _ => "-".into(),
            };
            vec![
                Cell::text(&r.filed),
                Cell::link(&format!("/stock/{}", r.ticker), &r.ticker),
                who,
                Cell::text(&r.role),
                Cell::raw(act),
                Cell::text(&thousands(r.qty)),
                Cell::text(&r.price.map_or("-".into(), |x| thousands(Some(x)))),
                Cell::text(&value),
                Cell::text(&r.holding.map_or("-".into(), |(b, a)| format!("{b:.2}% to {a:.2}%"))),
                match r.change {
                    Some(c) => Cell::raw(format!(
                        "<span class=\"{}\">{c:+.2}</span>",
                        if c > 0.0 {
                            "up"
                        } else if c < 0.0 {
                            "dn"
                        } else {
                            "mute"
                        }
                    )),
                    None => Cell::text("-"),
                },
                Cell::text(&r.late.map_or("-".into(), |n| n.to_string())),
                Cell::text(&note),
                match &r.pdf {
                    Some(u) => Cell::raw(format!(
                        "<a href=\"{}\" rel=\"noopener noreferrer\" target=\"_blank\">PDF</a>",
                        esc(u)
                    )),
                    None => Cell::text("-"),
                },
            ]
        })
        .collect();
    s.push_str("<h2>Filings</h2>");
    if rows.is_empty() {
        s.push_str("<p class=\"mute\">No filing matches.</p>");
    } else {
        s.push_str(&table(
            &[
                "Filed",
                "Stock",
                "Reporter",
                "Role",
                "Action",
                "Shares",
                "Price",
                "Value",
                "Holding",
                "Change (pts)",
                "Days late",
                "Purpose",
                "Form",
            ],
            &rows,
        ));
        let mut nav = format!("<p>Page {} of {} ({} per page)", v.page, v.pages, PER_PAGE);
        if v.page > 1 {
            nav.push_str(&format!(
                " <a href=\"{}\">Previous</a>",
                esc(&p.link(&[("page", (v.page - 1).to_string())]))
            ));
        }
        if v.page < v.pages {
            nav.push_str(&format!(
                " <a href=\"{}\">Next</a>",
                esc(&p.link(&[("page", (v.page + 1).to_string())]))
            ));
        }
        nav.push_str("</p>");
        s.push_str(&nav);
    }
    if v.n_unread > 0 {
        s.push_str(&format!("<p class=\"mute\">{} listed rows have no transaction table read: they show the holding before and after only.</p>", v.n_unread));
    }
    s.push_str(&details("How to read", "<p>Each row is one line of an ownership report filed with the exchange by a director, commissioner or 5%+ holder. <b>Value</b> is shares times the price on the form; <i>(est.)</i> means the price was missing and that day's close was used; no value is shown when neither exists. Repos, pledges, gifts, transfers inside a group and option exercises are not market trades, so they are hidden by default and never ranked by value. <b>Days late</b> is the time from the trade to the filing. A filing describes what a holder did; it is not a signal and none of this is tested.</p>"));
    s
}

pub fn insider(ctx: &Ctx, i: &InsiderPage) -> String {
    let (mut s, _) = tabs("/screener", "", &SCREENER_TABS, Some("insider"));
    s.push_str(&insider_body(i));
    ui::page(
        ctx,
        "Screener",
        "What did insiders and large holders report buying or selling?",
        &s,
    )
}

fn tape_body(x: &Stock, t: &Option<TapeTab>) -> String {
    use crate::market::{rp, thousands};
    let Some(t) = t else {
        return "<p class=\"mute\">This database has no trade tape (<code>trade_flow_1m</code>, <code>trade_tape</code>) to read.</p>".into();
    };
    if t.days.is_empty() {
        return format!("<p class=\"mute\">No tape is stored for {}.</p>", esc(&x.ticker));
    }
    let base = format!("/stock/{}?date={}&tab=tape", x.ticker, x.session);
    let mut s = String::from("<p>Session: ");
    s.push_str(
        &t.days
            .iter()
            .take(10)
            .map(|d| {
                if *d == t.day {
                    format!("<b>{}</b>", esc(d))
                } else {
                    format!("<a href=\"{}\">{}</a>", esc(&format!("{base}&day={d}")), esc(d))
                }
            })
            .collect::<Vec<_>>()
            .join(" | "),
    );
    s.push_str("</p>");
    let d = &t.summary;
    let net = d.buy_val - d.sell_val;
    s.push_str(&tiles(&[
        tile(
            "Buy-labelled",
            &rp(Some(d.buy_val), false),
            &format!("{} trades", thousands(Some(d.n_buy))),
        ),
        tile(
            "Sell-labelled",
            &rp(Some(d.sell_val), false),
            &format!("{} trades", thousands(Some(d.n_sell))),
        ),
        tile("Net", &rp(Some(net), true), "buy minus sell"),
        tile("Largest trade", &rp(d.largest, false), "single match"),
    ]));
    let bars: Vec<(Option<f64>, &str)> = d
        .buckets
        .iter()
        .map(|(_, v)| (Some(*v), if *v >= 0.0 { "var(--good)" } else { "var(--bad)" }))
        .collect();
    if let (Some(f), Some(l)) = (d.buckets.first(), d.buckets.last()) {
        s.push_str(&format!(
            "<h2>Net flow by {} minutes, {}</h2>",
            crate::tape::BUCKET_MIN,
            esc(&t.day)
        ));
        let top = d.buckets.iter().fold(0.0f64, |m, (_, v)| m.max(v.abs()));
        s.push_str(&ui::bar_chart_scaled(&bars, &f.0, &l.0, |_| {
            format!("+/- {}", crate::market::rp(Some(top), false))
        }));
    }
    s.push_str(&format!(
        "<h2>Large trades (at least Rp500 million), {}</h2>",
        esc(&t.day)
    ));
    if t.big.is_empty() {
        s.push_str("<p class=\"mute\">No large trade is stored for this session. Large trades are kept only for the sessions the recorder ran.</p>");
    } else {
        s.push_str(&format!(
            "<p>{} stored; the newest {} are listed.</p>",
            t.big_n,
            t.big.len()
        ));
        let rows: Vec<Vec<Cell>> = t
            .big
            .iter()
            .map(|b| {
                vec![
                    Cell::text(&b.at),
                    Cell::raw(if b.buy {
                        "<span class=\"up\">Buy-labelled</span>".into()
                    } else {
                        "<span class=\"dn\">Sell-labelled</span>".into()
                    }),
                    Cell::text(&thousands(Some(b.price))),
                    Cell::text(&thousands(Some(b.lots))),
                    Cell::text(&rp(Some(b.value), false)),
                ]
            })
            .collect();
        s.push_str(&table(&["Time", "Side", "Price", "Lots", "Value"], &rows));
    }
    s.push_str(&details("How to read", "<p>Buy and sell are the side the data feed labels each match with; it is documented as the aggressive side but not verified here. Flow is the rupiah on each side, summed from the recorder's minute rows; a minute with no trade has no row and no bar. The tape\'s prices are not summarised here: it holds off-market (negotiated) prints, so its low and high are much wider than the day\'s real range; use the price chart. Large trades are kept for good; ordinary trades are not stored, so this tab shows flow and large trades, never the full list of trades. This is a record of what was labelled, not a signal, and none of it is tested.</p>"));
    s
}

fn financials_body(x: &Stock, f: &Option<crate::financials::Financials>) -> String {
    use crate::market::rp;
    let Some(f) = f else {
        return "<p class=\"mute\">This database has no financial statements (<code>financial_statements</code>) to read.</p>".into();
    };
    if f.quarters.is_empty() {
        return format!(
            "<p class=\"mute\">No quarterly statement is stored for {}.</p>",
            esc(&x.ticker)
        );
    }
    let mut s = String::from("<h2>Main accounts</h2>");
    let rows: Vec<Vec<Cell>> = f
        .headline
        .iter()
        .map(|(label, cells)| {
            let mut row = vec![Cell::text(label)];
            row.extend(
                cells
                    .iter()
                    .map(|v| Cell::text(&v.map_or("-".to_string(), |v| rp(Some(v), false)))),
            );
            row
        })
        .collect();
    let mut head = vec!["Account"];
    head.extend(f.quarters.iter().map(String::as_str));
    s.push_str(&table(&head, &rows));
    s.push_str("<p class=\"mute\">A dash means the account was not found under a name this page recognises (a bank has no single revenue line, for example); it does not mean zero.</p>");
    for (title, label, accounts) in &f.latest {
        let rows: Vec<Vec<Cell>> = accounts
            .iter()
            .map(|a| {
                vec![
                    Cell::text(&crate::financials::pretty(&a.path)),
                    Cell::text(&crate::market::thousands(Some(a.value))),
                ]
            })
            .collect();
        s.push_str(&details(
            &format!("{title}, {label}, as received ({} accounts)", accounts.len()),
            &table(&["Account", "Value (rupiah, per share for per-share lines)"], &rows),
        ));
    }
    s.push_str(&details("How to read", "<p>These are the statements the company filed, delivered by the data feed and shown without adjustment. Account names are the company's own and differ by sector; the short table picks only accounts whose name it recognises exactly. The source does not say whether a quarter's income or cash-flow figure is for that quarter or cumulative for the year, so no quarter-to-quarter change is computed or compared here. Amounts are in rupiah (Rp1.23T = 1.23 trillion). This describes what was reported; it is not a signal and none of it is tested.</p>"));
    s
}

pub struct SearchHit {
    pub ticker: String,
    pub name: String,
    pub close: Option<f64>,
    pub prev: Option<f64>,
}

pub fn search(ctx: &Ctx, q: &str, hits: &[SearchHit]) -> String {
    use crate::market::thousands;
    let mut s = String::new();
    if q.is_empty() {
        s.push_str("<p class=\"mute\">Type a stock code or part of a company name in the box above.</p>");
    } else if hits.is_empty() {
        s.push_str(&format!(
            "<p class=\"mute\">No stock matches <b>{}</b>. Only stocks seen in the last 60 days are searched.</p>",
            esc(q)
        ));
    } else {
        s.push_str(&format!("<p>{} stocks match <b>{}</b>.</p>", hits.len(), esc(q)));
        let rows: Vec<Vec<Cell>> = hits
            .iter()
            .map(|h| {
                let chg = h
                    .close
                    .zip(h.prev)
                    .filter(|(_, p)| *p > 0.0)
                    .map(|(c, p)| (c / p - 1.0) * 100.0);
                vec![
                    Cell::link(&format!("/stock/{}", h.ticker), &h.ticker),
                    Cell::raw(format!("<span class=\"txt\">{}</span>", esc(&h.name))),
                    Cell::text(&thousands(h.close)),
                    Cell::pct(chg),
                ]
            })
            .collect();
        s.push_str(&table(&["Stock", "Name", "Close", "Day"], &rows));
    }
    ui::page(ctx, "Search", "Which stock is it?", &s)
}

pub fn help(ctx: &Ctx) -> String {
    let mut s = String::new();
    s.push_str("<h2>What each page answers</h2><ul>\
<li><a href=\"/\">Today</a>: the recorded state of the latest session: market tiles and how many stocks are in each arm.</li>\
<li><a href=\"/setups\">Setups</a>: which stocks are in arm A, B or C on a session, with entry zone and levels for B.</li>\
<li><a href=\"/screener\">Screener</a>: stocks by setup state, foreign flow, broker flow, price moves, and insider filings.</li>\
<li><a href=\"/market\">Market</a>: index, sectors, indices, corporate calendar and groups.</li>\
<li><a href=\"/brokers\">Brokers</a>: one broker over half of a stock, one broker over time, one stock over time, retail flow.</li>\
<li><a href=\"/eval\">Evidence</a>: whether the arms have forward evidence yet. Returns stay withheld until the minimum is met.</li>\
<li><a href=\"/system\">System</a>: row counts, recorder runs, data coverage and the nightly stage log.</li>\
<li>Stock page (<code>/stock/CODE</code>): one stock: price, indicators, broker flow, setup, ownership, seasonality, tape, financials.</li></ul>");
    s.push_str(&details("The search box", "<p>A stock code opens that stock. Anything else lists the stocks whose code starts with it or whose name contains it, among stocks seen in the last 60 days.</p>"));
    let terms: [(&str, &[(&str, &str)]); 4] = [
        (
            "Broker flow",
            &[
                ("Broker ladder", "The 25 largest buying brokers and the 25 largest selling brokers of one stock on one session, with their gross value. It covers the median stock's traded value almost completely."),
                ("bpi3", "Bandar Power Index of the day: the share of traded value held by the three largest buyers minus the share held by the three largest sellers. One session, not a window; symmetric around zero."),
                ("overlap3", "How many brokers are in both the top three buyers and the top three sellers (0 to 3). The same house on both sides reads as crossing or market making, not as accumulation."),
                ("Flow state", "ACCUMULATING: bpi3 at or above 0.10 and overlap3 below 2. DISTRIBUTING: bpi3 at or below -0.10 and overlap3 below 2. WASH: bpi3 at or above 0.10 but overlap3 of 2 or more. NEUTRAL: neither. UNKNOWN: not enough data. The 0.10 line is a frozen constant."),
            ],
        ),
        (
            "Setups",
            &[
                ("Liquid", "Traded value of the day at least Rp5 billion."),
                ("Squeeze", "The 20-session Bollinger width is at or below the 10th percentile of the previous 60 widths. \"Squeeze recent\" means a squeeze on one of the 5 sessions before the day."),
                ("Breakout", "The close is above the highest high of the previous 20 sessions."),
                ("Status", "The first rule that matches, in this order: UNKNOWN, WASH, DISTRIBUTION, LATE_MARKUP, PRIME, WATCH, NONE. PRIME needs accumulating flow, a recent squeeze, a breakout, a trend that is not down, and a liquid stock."),
                ("Arms A, B, C", "A: accumulating flow and liquid (flow only). B: status PRIME (flow and technical together). C: recent squeeze, breakout, trend not down, liquid (technical only). Every B stock is also in A and C."),
                ("Zone, stop, 1R, 2R", "For B only. The entry zone comes from the average buy price of the top three buyers and the 20-day average. Stop is the lower edge of the zone minus one ATR(14). R is the zone middle minus the stop; 1R and 2R are the middle plus one and two R. A setup holds for 5 sessions."),
            ],
        ),
        (
            "Evidence",
            &[
                ("Not tested", "The label on every figure that has no forward result yet. It describes recorded state; it is not evidence of an edge."),
                ("Forward and retrospective", "Forward rows are recorded each session since the freeze date. Older data, including backfilled broker ladders, is retrospective and is never called forward evidence."),
                ("Minimum sample", "300 signals over 60 days. Below that a result is Inconclusive. Outcomes are Supported, Not supported or Inconclusive."),
                ("Sealed period", "2025 to December 2026 was not looked at until the parameters were frozen, then opened once. The result was inconclusive."),
            ],
        ),
        (
            "Data",
            &[
                ("Tier 0 and tier 3", "Tier 0 is official exchange and KSEI data. Tier 3 is the third-party feed used in production."),
                ("Backfill", "Old data fetched later. Broker ladders and bpi3 before 2 November 2026 are backfill: they are not point-in-time."),
                ("Point-in-time", "The data had the same content as when it was available at the time (before 08:00 WIB the next day)."),
                ("Tape", "Trades recorded during the session. Buy and sell are the side the feed labels each match with. Only large trades (Rp500 million and up) are kept individually."),
            ],
        ),
    ];
    for (group, items) in terms {
        s.push_str(&format!("<h2>{}</h2>", esc(group)));
        let rows: Vec<Vec<Cell>> = items
            .iter()
            .map(|(t, d)| {
                vec![
                    Cell::text(t),
                    Cell::raw(format!("<span class=\"txt\">{}</span>", esc(d))),
                ]
            })
            .collect();
        s.push_str(&table(&["Term", "Meaning"], &rows));
    }
    s.push_str(
        "<p class=\"mute\">Every figure is a description of recorded state. Nothing here is advice to buy or sell.</p>",
    );
    ui::page(ctx, "Help and glossary", "What do the words on these pages mean?", &s)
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
            with_flow: 1,
            market: String::new(),
            top_a: vec![row(EVIL)],
        };
        assert!(!home(&ctx(), &o).contains("<img"));
        assert!(!home(&ctx(), &o).contains("No broker flow is stored"));
        // without stored flow the zeros are explained, not left to read as "nothing qualified"
        assert!(home(&ctx(), &Overview { with_flow: 0, ..o }).contains("No broker flow is stored"));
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
            indicators: vec![IndRow {
                group: EVIL.into(),
                name: EVIL.into(),
                value: EVIL.into(),
                note: EVIL.into(),
            }],
            window: 60,
            chart: vec![
                ChartDay {
                    date: EVIL.into(),
                    close: 1.0,
                    ema20: None,
                    ema50: None,
                },
                ChartDay {
                    date: EVIL.into(),
                    close: 2.0,
                    ema20: Some(1.5),
                    ema50: None,
                },
            ],
            brokers: Some(StockBrokers {
                n_period: 2,
                stored: 2,
                days: 2,
                period: vec![EVIL.into(), EVIL.into()],
                closes: vec![Some(1.0), Some(2.0)],
                tx: Some(crate::txchart::Tx {
                    groups: [vec![1.0, 2.0], vec![0.0, 1.0], vec![0.0, -1.0]],
                    sultan: vec![1.0, 2.0],
                    sultan_codes: vec![(EVIL.into(), 1.0)],
                }),
                inventory: vec![],
            }),
            flow_history: vec![FlowDay {
                date: EVIL.into(),
                bpi3: Some(0.1),
                overlap3: None,
                state: EVIL.into(),
                close: None,
                value: None,
            }],
            streak: 0,
            ownership: None,
            season: None,
            tape: None,
            financials: None,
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
        assert!(!brokers(&ctx(), &br).contains("<img"));
        let h = System {
            pipeline: None,
            coverage: None,
            latest_session: EVIL.into(),
            counts: vec![(EVIL.into(), EVIL.into())],
            runs: vec![Run {
                session: EVIL.into(),
                status: EVIL.into(),
                rows: EVIL.into(),
                at: EVIL.into(),
            }],
            shadow: Some(Shadow {
                same_days: EVIL.into(),
                different_days: EVIL.into(),
                rows: vec![vec![EVIL.to_string(); 7]],
            }),
        };
        let html = system(&ctx(), &h);
        assert!(!html.contains("<img"));
        assert!(html.contains("Shadow compute (stage 6)"));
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
        let page = |tab| {
            eval(
                &ctx(),
                &EvalPage {
                    registry_approved: true,
                    recorded: vec![crate::evidence::Recorded {
                        session: "2026-12-09".into(),
                        evidence: EVIL.into(),
                        tickers: 834,
                        a: 23,
                        b: 0,
                        c: 0,
                    }],
                },
                tab,
            )
        };
        for tab in [None, Some("sealed"), Some("patterns")] {
            assert!(!ui::visible(&page(tab)).contains('%'), "{tab:?}");
        }
        assert!(page(None).contains("Returns withheld"));
        assert!(!page(None).contains(EVIL));
    }

    #[test]
    fn every_page_has_the_banner() {
        let b = "LOCAL SANDBOX";
        assert!(not_found(&ctx()).contains(b));
        assert!(error_page(&ctx()).contains(b));
    }
}
