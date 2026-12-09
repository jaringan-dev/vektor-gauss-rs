//! vg-web: local read-only server. `VG_RO_URL` (role vg_rec_ro) is required; `VG_WEB_ADDR` defaults to 127.0.0.1:8088 and only loopback is accepted.
//!   GET /  /stock/TICKER?date=YYYY-MM-DD  /eval  /health

use vg_db::{rows, PgSource, Source};
use vg_record::compute::{arm_counts, compute_rows, Row};
use vg_record::export::{fmt, parse_date};
use vg_record::forward;
use vg_record::load::{err, load_inputs, one};
use vg_web::pages::{self, Ladder, Run};
use vg_web::{is_loopback_bind, valid_ticker};

fn banner(src: &mut dyn Source) -> String {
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

/// (status, html)
fn route(src: &mut dyn Source, url: &str) -> (u16, String) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let date = query_param(query, "date").filter(|d| parse_date(d).is_ok());
    if query_param(query, "date").is_some() && date.is_none() {
        return (400, pages::not_found(&banner(src)));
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

fn main() {
    let addr = std::env::var("VG_WEB_ADDR").unwrap_or_else(|_| "127.0.0.1:8088".into());
    if !is_loopback_bind(&addr) {
        eprintln!("vg-web: refusing to bind {addr}: only 127.0.0.1 or [::1] (no authentication exists yet)");
        std::process::exit(2);
    }
    let url = std::env::var("VG_RO_URL").unwrap_or_else(|_| {
        eprintln!("vg-web: VG_RO_URL is required (role vg_rec_ro)");
        std::process::exit(2);
    });
    let server = tiny_http::Server::http(&addr).unwrap_or_else(|e| {
        eprintln!("vg-web: cannot listen on {addr}: {e}");
        std::process::exit(1);
    });
    eprintln!("vg-web: http://{addr}/ (read-only, local sandbox)");
    for req in server.incoming_requests() {
        if *req.method() != tiny_http::Method::Get {
            let _ = req.respond(tiny_http::Response::from_string("GET only").with_status_code(405));
            continue;
        }
        let (code, html) = match PgSource::connect(&url) {
            Ok(mut src) => route(&mut src, req.url()),
            Err(e) => (503, format!("database unavailable: {}", vg_web::esc(&e.to_string()))),
        };
        let ct = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            .expect("static header");
        let _ = req.respond(
            tiny_http::Response::from_string(html)
                .with_status_code(code)
                .with_header(ct),
        );
    }
}
