//! Request handling: a URL in, (status, HTML) out, over any `vg_db::Source` (so it is testable without a database).

use crate::pages::{self, Ladder, Run};
use crate::valid_ticker;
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

fn setup_of(r: &Row) -> pages::Setup {
    pages::Setup {
        ticker: r.ticker.clone(),
        close: r.close,
        zone: r.zone,
        bpi3: r.bpi3,
        overlap3: r.overlap3,
    }
}

fn home(src: &mut dyn Source, date: Option<&str>) -> Result<String, String> {
    let ses = match date {
        Some(d) => d.to_string(),
        None => latest_session(src)?,
    };
    let session = parse_date(&ses)?;
    let (inp, _) = load_inputs(src, session)?;
    let rows = compute_rows(&inp);
    let (a, b, c) = arm_counts(&rows);
    Ok(pages::home(&pages::Home {
        banner: banner(src),
        session: fmt(session),
        latest_price_date: one(src, "SELECT max(session_date)::text FROM price_bars")?,
        tickers: rows.len(),
        a,
        b,
        c,
        setups: rows.iter().filter(|r| r.arm_b).map(setup_of).collect(),
    }))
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
fn stock(src: &mut dyn Source, ticker: &str, date: Option<&str>) -> Result<Option<String>, String> {
    let ses = match date {
        Some(d) => d.to_string(),
        None => latest_session(src)?,
    };
    let session = parse_date(&ses)?;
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
    Ok(Some(pages::stock(&pages::Stock {
        banner: banner(src),
        ticker: ticker.into(),
        session: date.clone(),
        liquid: r.liquid,
        flow_state: r.flow_state.into(),
        bpi3: r.bpi3,
        overlap3: r.overlap3,
        trend: r.trend.unwrap_or("-").into(),
        squeeze_recent: r.squeeze_recent,
        breakout: r.breakout,
        status: r.status.into(),
        arms: (r.arm_a, r.arm_b, r.arm_c),
        close: r.close,
        day_value: r.day_value,
        zone: r.zone,
        buyers: ladder(src, ticker, &date, 'B')?,
        sellers: ladder(src, ticker, &date, 'S')?,
        history,
        indicators,
        flow_history,
        streak,
    })))
}

fn health(src: &mut dyn Source) -> Result<String, String> {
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
    Ok(pages::health(&pages::Health {
        banner: banner(src),
        latest_session: latest_session(src)?,
        runs,
    }))
}

fn eval(src: &mut dyn Source) -> Result<String, String> {
    let reg = std::fs::read_to_string(forward::REGISTRY).unwrap_or_default();
    Ok(pages::eval(&pages::EvalPage {
        banner: banner(src),
        registry_approved: forward::registry_approved(&reg),
        snapshots: one(src, "SELECT count(*) FROM v2.setup_snapshot")?.parse().unwrap_or(0),
        sessions: one(src, "SELECT count(DISTINCT session_date) FROM v2.setup_snapshot")?
            .parse()
            .unwrap_or(0),
    }))
}

fn query_param(q: &str, key: &str) -> Option<String> {
    q.split('&')
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=').map(str::to_string))
}

/// (status, body). For 301 and 302 the body is the `Location`, not HTML. Errors are logged, never shown: the page says only that it could not be built.
pub fn route(src: &mut dyn Source, url: &str) -> (u16, String) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let date = query_param(query, "date").filter(|d| crate::valid_date(d));
    if query_param(query, "date").is_some() && date.is_none() {
        return (400, pages::not_found(&banner(src)));
    }
    if path == "/go" {
        let q = query_param(query, "q").unwrap_or_default().trim().to_uppercase();
        return if valid_ticker(&q) {
            (302, format!("/stock/{q}"))
        } else {
            (302, "/".into())
        };
    }
    let res = match path {
        "/" => home(src, date.as_deref()).map(Some),
        "/health" => health(src).map(Some),
        "/eval" => eval(src).map(Some),
        p if p.starts_with("/stock/") => {
            let t = &p["/stock/".len()..];
            if valid_ticker(t) {
                stock(src, t, date.as_deref())
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    };
    match res {
        Ok(Some(html)) => (200, html),
        Ok(None) => (404, pages::not_found(&banner(src))),
        Err(e) => {
            eprintln!("vg-web: {url}: {e}");
            (
                500,
                pages::shell(
                    "Error",
                    &banner(src),
                    "<p>The page could not be built; see the server log.</p>",
                ),
            )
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
        for u in ["/", "/health", "/eval", "/?date=2026-12-09"] {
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
        for u in ["/", "/health", "/eval", "/stock/AVIA"] {
            let (c, h) = route(&mut Fake { fail: true }, u);
            assert_eq!(c, 500, "{u}");
            assert!(!h.contains("hunter2") && !h.contains("10.0.0.9"), "{u}");
        }
    }
}
