//! Request handling: a URL in, (status, body) out, over any `vg_db::Source` (so it is testable without a database).

use crate::brokers;
use crate::pages::{self, Ladder, Run, SetupRow};
use crate::ui::Ctx;
use crate::{valid_date, valid_ticker};
use vg_core::setup::{flow_state, FlowState};
use vg_core::technical::{adjusted_series, compute_indicators};
use vg_db::{rows, Source};
use vg_record::compute::{arm_counts, compute_rows, Row, HISTORY_CAP};
use vg_record::export::{fmt, parse_date};
use vg_record::forward;
use vg_record::load::{err, load_inputs, one};

pub fn banner(src: &mut dyn Source) -> String {
    let db = one(src, "SELECT current_database()").unwrap_or_else(|_| "?".into());
    format!("LOCAL SANDBOX ({db}): not forward evidence. Read-only, no authentication, loopback only.")
}

fn latest_session(src: &mut dyn Source) -> Result<String, String> {
    one(src, "SELECT max(session_date)::text FROM trading_calendar")
}

fn row_of(r: &Row) -> SetupRow {
    SetupRow {
        ticker: r.ticker.clone(),
        arm_a: r.arm_a,
        arm_b: r.arm_b,
        arm_c: r.arm_c,
        status: r.status.into(),
        flow_state: r.flow_state.into(),
        trend: r.trend.unwrap_or("-").into(),
        close: r.close,
        day_value: r.day_value,
        bpi3: r.bpi3,
        overlap3: r.overlap3,
        zone: r.zone,
    }
}

fn session_of(src: &mut dyn Source, date: Option<&str>) -> Result<vg_core::Date, String> {
    let ses = match date {
        Some(d) => d.to_string(),
        None => latest_session(src)?,
    };
    parse_date(&ses)
}

fn home(src: &mut dyn Source, ctx: &Ctx, date: Option<&str>) -> Result<String, String> {
    let session = session_of(src, date)?;
    let (inp, _) = load_inputs(src, session)?;
    let rows = compute_rows(&inp);
    let (a, b, c) = arm_counts(&rows);
    Ok(pages::home(
        ctx,
        &pages::Overview {
            session: fmt(session),
            latest_price_date: one(src, "SELECT max(session_date)::text FROM price_bars")?,
            tickers: rows.len(),
            a,
            b,
            c,
            setups: rows.iter().filter(|r| r.arm_b).map(row_of).collect(),
        },
    ))
}

fn setups(src: &mut dyn Source, ctx: &Ctx, date: Option<&str>, arm: Option<&str>) -> Result<String, String> {
    let session = session_of(src, date)?;
    let (inp, _) = load_inputs(src, session)?;
    let rows = compute_rows(&inp);
    let arm = match arm {
        Some("a") => "a",
        Some("c") => "c",
        _ => "b",
    };
    let mut shown: Vec<&Row> = rows
        .iter()
        .filter(|r| (arm == "a" && r.arm_a) || (arm == "b" && r.arm_b) || (arm == "c" && r.arm_c))
        .collect();
    shown.sort_by(|x, y| y.day_value.unwrap_or(0.0).total_cmp(&x.day_value.unwrap_or(0.0)));
    let list: Vec<SetupRow> = shown.into_iter().map(row_of).collect();
    Ok(pages::setups(ctx, &fmt(session), arm, arm_counts(&rows), &list))
}

fn ladder(src: &mut dyn Source, ticker: &str, date: &str, side: char) -> Result<Vec<Ladder>, String> {
    let sql = format!(
        "SELECT l.broker_code, coalesce(n.broker_name, l.broker_name, ''), l.val::float8, l.avg_price::float8 FROM broker_levels l \
LEFT JOIN local_broker_names n USING (broker_code) WHERE l.session_date = DATE '{date}' AND l.ticker = '{ticker}' AND l.side = '{side}' AND l.rank <= 10 ORDER BY l.rank"
    );
    let mut out = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        out.push(Ladder {
            code: rows::text(&r[0]).map_err(err)?,
            name: r[1].clone().unwrap_or_default(),
            val: rows::f64_opt(&r[2]).map_err(err)?,
            avg_price: rows::f64_opt(&r[3]).map_err(err)?,
        });
    }
    Ok(out)
}

fn pct(v: Option<f64>) -> String {
    v.map_or("-".into(), |x| format!("{x:.3}"))
}

fn flag(v: Option<bool>) -> String {
    v.map_or("-".into(), |x| if x { "yes" } else { "no" }.into())
}

fn state_label(f: FlowState) -> &'static str {
    match f {
        FlowState::Accumulating => "ACCUMULATING",
        FlowState::Distributing => "DISTRIBUTING",
        FlowState::Wash => "WASH",
        FlowState::Neutral => "NEUTRAL",
        FlowState::Unknown => "UNKNOWN",
    }
}

/// Stored flow of one ticker for its last 20 sessions up to `date` (newest first) and the run of ACCUMULATING sessions ending at `date`.
fn flow_history(src: &mut dyn Source, ticker: &str, date: &str) -> Result<(Vec<pages::FlowDay>, usize), String> {
    let sql = format!(
        "SELECT s.session_date::text, s.bpi3::float8, s.bpi_overlap3::float8 FROM signal_components s WHERE s.ticker = '{ticker}' AND s.session_date <= DATE '{date}' \
AND s.session_date IN (SELECT session_date FROM trading_calendar WHERE session_date <= DATE '{date}' ORDER BY session_date DESC LIMIT 20) ORDER BY s.session_date DESC"
    );
    let mut out = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        let b = rows::f64_opt(&r[1]).map_err(err)?;
        let o = rows::f64_opt(&r[2]).map_err(err)?.map(|v| v as usize);
        let st = state_label(flow_state(b, o)).to_string();
        out.push((rows::text(&r[0]).map_err(err)?, b, o, st));
    }
    let streak = out.iter().take_while(|x| x.3 == "ACCUMULATING").count();
    Ok((out, streak))
}

/// None when the ticker has no row on that session.
fn stock(
    src: &mut dyn Source,
    ctx: &Ctx,
    ticker: &str,
    date: Option<&str>,
    tab: Option<&str>,
) -> Result<Option<String>, String> {
    let session = session_of(src, date)?;
    let date = fmt(session);
    let (inp, _) = load_inputs(src, session)?;
    let all = compute_rows(&inp);
    let Some(r) = all.iter().find(|r| r.ticker == ticker) else {
        return Ok(None);
    };
    let history = inp
        .bars
        .get(ticker)
        .map(|m| {
            m.iter()
                .rev()
                .take(20)
                .map(|(d, b)| (fmt(*d), b.close, b.value))
                .collect()
        })
        .unwrap_or_default();
    let ind = inp.bars.get(ticker).map(|tb| {
        compute_indicators(&adjusted_series(
            &inp.cal[inp.cal.len().saturating_sub(HISTORY_CAP)..],
            tb,
        ))
    });
    let indicators = ind.map_or_else(Vec::new, |i| {
        vec![
            ("EMA20".into(), pct(i.ema20)),
            ("EMA50".into(), pct(i.ema50)),
            ("ATR14".into(), pct(i.atr14_ta)),
            ("Bollinger width 20".into(), pct(i.bbw20)),
            (
                "Squeeze (now / recent)".into(),
                format!("{} / {}", flag(i.squeeze), flag(i.squeeze_recent)),
            ),
            ("Resistance 20".into(), pct(i.r20)),
            ("Support 20".into(), pct(i.s20)),
            ("Breakout".into(), flag(i.breakout)),
            ("Extension (ATR)".into(), pct(i.extension)),
            ("Overextended".into(), flag(i.overextended)),
            (
                "Up / down volume ratio".into(),
                format!("{} / {}", pct(i.up_vol_ratio), pct(i.down_vol_ratio)),
            ),
        ]
    });
    let (flow_history, streak) = flow_history(src, ticker, &date)?;
    Ok(Some(pages::stock(
        ctx,
        &pages::Stock {
            ticker: ticker.into(),
            session: date.clone(),
            row: row_of(r),
            liquid: r.liquid,
            squeeze_recent: r.squeeze_recent,
            breakout: r.breakout,
            buyers: ladder(src, ticker, &date, 'B')?,
            sellers: ladder(src, ticker, &date, 'S')?,
            history,
            indicators,
            flow_history,
            streak,
        },
        tab,
    )))
}

fn brokers(
    src: &mut dyn Source,
    ctx: &Ctx,
    date: Option<&str>,
    min: Option<&str>,
    tab: Option<&str>,
) -> Result<String, String> {
    let mut days = Vec::new();
    for r in src
        .query(
            "WITH RECURSIVE d AS (SELECT max(session_date) AS s FROM broker_flows_full UNION ALL \
SELECT (SELECT max(session_date) FROM broker_flows_full WHERE session_date < d.s) FROM d WHERE d.s IS NOT NULL) \
SELECT s::text FROM d WHERE s IS NOT NULL LIMIT 20",
        )
        .map_err(err)?
    {
        days.push(rows::text(&r[0]).map_err(err)?);
    }
    let session = match date {
        Some(d) if days.iter().any(|x| x == d) => d.to_string(),
        _ => days.first().cloned().ok_or("no broker flows in this database")?,
    };
    let mut flow_rows: Vec<brokers::FlowRow> = Vec::new();
    for r in src
        .query(&format!("SELECT ticker, broker_code, buy_val::float8, sell_val::float8 FROM broker_flows_full WHERE session_date = DATE '{session}'"))
        .map_err(err)?
    {
        flow_rows.push((rows::text(&r[0]).map_err(err)?, rows::text(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?.unwrap_or(0.0), rows::f64_opt(&r[3]).map_err(err)?.unwrap_or(0.0)));
    }
    let mut change = std::collections::BTreeMap::new();
    for r in src
        .query(&format!(
            "SELECT ticker, close::float8, prev::float8 FROM price_bars WHERE session_date = DATE '{session}'"
        ))
        .map_err(err)?
    {
        if let (Some(c), Some(p)) = (rows::f64_opt(&r[1]).map_err(err)?, rows::f64_opt(&r[2]).map_err(err)?) {
            if p > 0.0 {
                change.insert(rows::text(&r[0]).map_err(err)?, (c / p - 1.0) * 100.0);
            }
        }
    }
    let mut names = std::collections::BTreeMap::new();
    for r in src
        .query("SELECT broker_code, coalesce(broker_name,'') FROM local_broker_names")
        .map_err(err)?
    {
        names.insert(rows::text(&r[0]).map_err(err)?, r[1].clone().unwrap_or_default());
    }
    let min_value = brokers::valid_min_value(min);
    let (stocks, incomplete) = brokers::shape(&flow_rows);
    let (buys, sells) = brokers::dominant(&stocks, min_value as f64);
    let n_shown = stocks.iter().filter(|s| s.value >= min_value as f64).count();
    let mk = |s: &brokers::Stock, buy: bool| {
        let (code, share, val, other) = if buy {
            (&s.buyer, s.buy_share, s.buy_val, s.buyer_sell_share)
        } else {
            (&s.seller, s.sell_share, s.sell_val, s.seller_buy_share)
        };
        pages::DomRow {
            ticker: s.ticker.clone(),
            code: code.clone(),
            name: names.get(code).cloned().unwrap_or_default(),
            share,
            val,
            other,
            value: s.value,
            change_pct: change.get(&s.ticker).copied(),
        }
    };
    Ok(pages::brokers(
        ctx,
        &pages::Brokers {
            session,
            days,
            min_value,
            n_stocks: stocks.len(),
            n_shown,
            n_below: stocks.len() - n_shown,
            incomplete,
            buys: buys.iter().map(|s| mk(s, true)).collect(),
            sells: sells.iter().map(|s| mk(s, false)).collect(),
        },
        tab,
    ))
}

fn system(src: &mut dyn Source, ctx: &Ctx) -> Result<String, String> {
    let latest = latest_session(src)?;
    let mut counts = Vec::new();
    for (label, table, extra) in [
        ("price_bars", "price_bars", ""),
        ("signal_components (bpi3)", "signal_components", " AND bpi3 IS NOT NULL"),
        ("broker_levels", "broker_levels", ""),
    ] {
        let n = one(
            src,
            &format!("SELECT count(*) FROM {table} WHERE session_date = DATE '{latest}'{extra}"),
        )?;
        counts.push((format!("{label} on {latest}"), n));
    }
    counts.push((
        "v2.setup_snapshot (all sessions)".into(),
        one(src, "SELECT count(*) FROM v2.setup_snapshot")?,
    ));
    let mut runs = Vec::new();
    for r in src
        .query("SELECT session_date::text, status, coalesce(rows_written::text,'-'), coalesce(finished_at::text, started_at::text, '-') FROM v2.recorder_runs ORDER BY run_id DESC LIMIT 12")
        .map_err(err)?
    {
        runs.push(Run {
            session: r[0].clone().unwrap_or_default(),
            status: r[1].clone().unwrap_or_default(),
            rows: r[2].clone().unwrap_or_default(),
            at: r[3].clone().unwrap_or_default(),
        });
    }
    Ok(pages::system(
        ctx,
        &pages::System {
            latest_session: latest,
            counts,
            runs,
        },
    ))
}

fn eval(src: &mut dyn Source, ctx: &Ctx, tab: Option<&str>) -> Result<String, String> {
    let reg = std::fs::read_to_string(forward::REGISTRY).unwrap_or_default();
    Ok(pages::eval(
        ctx,
        &pages::EvalPage {
            registry_approved: forward::registry_approved(&reg),
            snapshots: one(src, "SELECT count(*) FROM v2.setup_snapshot")?.parse().unwrap_or(0),
            sessions: one(src, "SELECT count(DISTINCT session_date) FROM v2.setup_snapshot")?
                .parse()
                .unwrap_or(0),
        },
        tab,
    ))
}

fn query_param(q: &str, key: &str) -> Option<String> {
    q.split('&')
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=').map(str::to_string))
}

/// (status, body). For 301 and 302 the body is the `Location`, not HTML. Errors are logged, never shown: the page says only that it could not be built.
pub fn route(src: &mut dyn Source, url: &str) -> (u16, String) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    if path == "/go" {
        let q = query_param(query, "q").unwrap_or_default().trim().to_uppercase();
        return if valid_ticker(&q) {
            (302, format!("/stock/{q}"))
        } else {
            (302, "/".into())
        };
    }
    if path == "/health" {
        return (301, "/system".into());
    }
    let b = banner(src);
    let ctx_for = |active: &'static str| Ctx { banner: &b, active };
    let raw_date = query_param(query, "date");
    if raw_date.as_deref().is_some_and(|d| !valid_date(d)) {
        return (400, pages::not_found(&ctx_for("")));
    }
    let date = raw_date.as_deref();
    let tab = query_param(query, "tab");
    let res = match path {
        "/" => home(src, &ctx_for("today"), date).map(Some),
        "/setups" => setups(src, &ctx_for("setups"), date, query_param(query, "arm").as_deref()).map(Some),
        "/brokers" => brokers(
            src,
            &ctx_for("brokers"),
            date,
            query_param(query, "min").as_deref(),
            tab.as_deref(),
        )
        .map(Some),
        "/system" => system(src, &ctx_for("system")).map(Some),
        "/eval" => eval(src, &ctx_for("eval"), tab.as_deref()).map(Some),
        p if p.starts_with("/stock/") => {
            let t = &p["/stock/".len()..];
            if valid_ticker(t) {
                stock(src, &ctx_for(""), t, date, tab.as_deref())
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    };
    match res {
        Ok(Some(html)) => (200, html),
        Ok(None) => (404, pages::not_found(&ctx_for(""))),
        Err(e) => {
            eprintln!("vg-web: {url}: {e}");
            (500, pages::error_page(&ctx_for("")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vg_db::{DbError, Rows};

    /// Answers by statement shape; `fail` makes every statement fail with a message that must never reach a page.
    struct Fake {
        fail: bool,
    }

    impl Source for Fake {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            if self.fail {
                return Err(DbError::Source("password=hunter2 host=10.0.0.9".into()));
            }
            let one = |v: &str| Ok(vec![vec![Some(v.to_string())]]);
            if sql.contains("current_database") {
                one("vg_test")
            } else if sql.contains("count(") {
                one("834")
            } else if sql.contains("max(session_date)") {
                one("2026-12-09")
            } else if sql.contains("FROM trading_calendar") {
                Ok(vec![vec![Some("2026-12-09".into())], vec![Some("2026-12-08".into())]])
            } else {
                Ok(vec![])
            }
        }
    }

    fn get(url: &str) -> (u16, String) {
        route(&mut Fake { fail: false }, url)
    }

    #[test]
    fn pages_answer_200_with_the_banner() {
        for u in [
            "/",
            "/system",
            "/setups",
            "/setups?arm=a&date=2026-12-09",
            "/eval",
            "/eval?tab=sealed",
            "/?date=2026-12-09",
        ] {
            let (c, h) = get(u);
            assert_eq!(c, 200, "{u}");
            assert!(h.contains("LOCAL SANDBOX (vg_test)"), "{u}");
        }
    }

    #[test]
    fn unknown_paths_tickers_and_dates() {
        assert_eq!(get("/nope").0, 404);
        assert_eq!(get("/stock/avia").0, 404);
        assert_eq!(get("/stock/%3Cb%3E").0, 404);
        assert_eq!(get("/stock/AVIA;DROP").0, 404);
        assert_eq!(get("/stock/ZZZZ?date=2026-12-09").0, 404); // valid ticker, no row
        assert_eq!(get("/?date=bad").0, 400);
        assert_eq!(get("/stock/AVIA?date=2026-13-45").0, 400);
    }

    #[test]
    fn old_health_address_redirects_to_system() {
        assert_eq!(get("/health"), (301, "/system".into()));
    }

    #[test]
    fn search_box_redirects_only_to_valid_tickers() {
        assert_eq!(get("/go?q=avia"), (302, "/stock/AVIA".into()));
        assert_eq!(get("/go?q=%20bbca"), (302, "/".into())); // encoded text is not decoded: safest answer is home
        assert_eq!(get("/go?q=%3Cscript%3E"), (302, "/".into()));
        assert_eq!(get("/go?q=A;DROP"), (302, "/".into()));
        assert_eq!(get("/go"), (302, "/".into()));
    }

    #[test]
    fn eval_page_has_no_returns() {
        let (_, h) = get("/eval");
        assert!(h.contains("Returns withheld"));
        assert!(!crate::ui::visible(&h).contains('%'));
    }

    #[test]
    fn database_errors_are_not_shown() {
        for u in ["/", "/setups", "/system", "/eval", "/stock/AVIA"] {
            let (c, h) = route(&mut Fake { fail: true }, u);
            assert_eq!(c, 500, "{u}");
            assert!(!h.contains("hunter2") && !h.contains("10.0.0.9"), "{u}");
        }
    }
}
