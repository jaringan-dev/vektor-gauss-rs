//! Request handling: a URL in, (status, body) out, over any `vg_db::Source` (so it is testable without a database).

use crate::pages::{self, Ladder, Run, SetupRow};
use crate::ui::Ctx;
use crate::{
    brokers, cache, coverage, evidence, financials, insider, inventory, market, movers, ownership, pipeline, retail,
    screener, search, season, setupscreen, stalker, tape,
};
use crate::{txchart, valid_date, valid_ticker};
use vg_core::contracts::Date;
use vg_core::setup::{flow_state, FlowState};
use vg_core::technical::params::LIQUID_VALUE_IDR;
use vg_core::technical::{adjusted_series, compute_indicators, Indicators, PriceTrend, TechParams};
use vg_db::{queries, rows, Source};
use vg_record::compute::{arm_counts, Row, HISTORY_CAP};
use vg_record::export::{fmt, parse_date};
use vg_record::forward;
use vg_record::load::{err, one};

pub fn banner(src: &mut dyn Source) -> String {
    let db = one(src, "SELECT current_database()").unwrap_or_else(|_| "?".into());
    // anything but the production database is a sandbox: a wrong guess must never call local rows evidence
    if db == "vektorgauss" {
        format!(
            "SERVER ({db}): recorded data, read-only, reached through an ssh tunnel. Every figure stays Not tested."
        )
    } else {
        format!("LOCAL SANDBOX ({db}): not forward evidence. Read-only, no authentication, loopback only.")
    }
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
    let loaded = cache::loaded(src, session)?;
    let rows = &loaded.rows;
    let (a, b, c) = arm_counts(rows);
    let mut arm_a: Vec<&Row> = rows.iter().filter(|r| r.arm_a).collect();
    arm_a.sort_by(|x, y| {
        y.day_value
            .unwrap_or(0.0)
            .total_cmp(&x.day_value.unwrap_or(0.0))
            .then_with(|| x.ticker.cmp(&y.ticker))
    });
    let top_a = arm_a.into_iter().take(pages::TODAY_A_SHOWN).map(row_of).collect();
    let market = market::headline(src, &fmt(session))?;
    Ok(pages::home(
        ctx,
        &pages::Overview {
            session: fmt(session),
            latest_price_date: one(src, "SELECT max(session_date)::text FROM price_bars")?,
            tickers: rows.len(),
            with_flow: rows.iter().filter(|r| r.bpi3.is_some()).count(),
            market,
            top_a,
            a,
            b,
            c,
            setups: rows.iter().filter(|r| r.arm_b).map(row_of).collect(),
        },
    ))
}

fn setups(src: &mut dyn Source, ctx: &Ctx, date: Option<&str>, arm: Option<&str>) -> Result<String, String> {
    let session = session_of(src, date)?;
    let loaded = cache::loaded(src, session)?;
    let rows = &loaded.rows;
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
    Ok(pages::setups(ctx, &fmt(session), arm, arm_counts(rows), &list))
}

fn ladder(src: &mut dyn Source, ticker: &str, date: &str, side: char) -> Result<Vec<Ladder>, String> {
    let sql = format!(
        "SELECT l.broker_code, coalesce(l.broker_name, ''), l.val::float8, l.avg_price::float8 FROM broker_levels l WHERE l.session_date = DATE '{date}' AND l.ticker = '{ticker}' AND l.side = '{side}' AND l.rank <= 10 ORDER BY l.rank"
    );
    let names = names_map(src)?;
    let mut out = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        let code = rows::text(&r[0]).map_err(err)?;
        let name = names.get(&code).cloned().or_else(|| r[1].clone()).unwrap_or_default();
        out.push(Ladder {
            code,
            name,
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
/// The last `window` sessions of the calendar up to the session shown, newest first. A session without a stored row stays in the
/// list as UNKNOWN, so it ends the ACCUMULATING streak instead of being skipped.
fn flow_history(
    src: &mut dyn Source,
    ticker: &str,
    date: &str,
    days: &[(Date, Option<f64>, Option<f64>)],
) -> Result<(Vec<pages::FlowDay>, usize), String> {
    let window = days.len();
    let sql = format!(
        "SELECT s.session_date::text, s.bpi3::float8, s.bpi_overlap3::float8 FROM signal_components s WHERE s.ticker = '{ticker}' AND s.session_date <= DATE '{date}' \
AND s.session_date IN (SELECT session_date FROM trading_calendar WHERE session_date <= DATE '{date}' ORDER BY session_date DESC LIMIT {window})"
    );
    let mut stored = std::collections::BTreeMap::new();
    for r in src.query(&sql).map_err(err)? {
        let b = rows::f64_opt(&r[1]).map_err(err)?;
        let o = rows::f64_opt(&r[2]).map_err(err)?.map(|v| v as usize);
        stored.insert(rows::text(&r[0]).map_err(err)?, (b, o));
    }
    let out: Vec<pages::FlowDay> = days
        .iter()
        .map(|(d, close, value)| {
            let date = fmt(*d);
            let (bpi3, overlap3) = stored.get(&date).copied().unwrap_or((None, None));
            pages::FlowDay {
                state: state_label(flow_state(bpi3, overlap3)).to_string(),
                date,
                bpi3,
                overlap3,
                close: *close,
                value: *value,
            }
        })
        .collect();
    let streak = out.iter().take_while(|x| x.state == "ACCUMULATING").count();
    Ok((out, streak))
}

/// Close, EMA20 and EMA50 of the last `window` traded sessions. Each point runs the frozen indicator code on the history that ends
/// there, so no formula is repeated here. Extra history is loaded so the averages are warmed up at the left edge.
fn price_history(
    src: &mut dyn Source,
    ticker: &str,
    session: Date,
    window: usize,
) -> Result<Vec<pages::ChartDay>, String> {
    let mut cal: Vec<Date> = src
        .query(&queries::calendar(session, window + HISTORY_CAP))
        .map_err(err)?
        .iter()
        .map(|r| rows::date(&r[0]))
        .collect::<Result<_, _>>()
        .map_err(err)?;
    cal.reverse();
    let mut bars = std::collections::BTreeMap::new();
    for r in src
        .query(&format!("{} AND ticker = '{ticker}'", queries::bars(&cal)))
        .map_err(err)?
    {
        bars.insert(rows::date(&r[1]).map_err(err)?, rows::bar(&r[2..17]).map_err(err)?);
    }
    let series = adjusted_series(&cal, &bars);
    Ok((series.len().saturating_sub(window)..series.len())
        .map(|i| {
            let ind = compute_indicators(&series[..=i]);
            pages::ChartDay {
                date: fmt(series[i].date),
                close: series[i].close,
                ema20: ind.ema20,
                ema50: ind.ema50,
            }
        })
        .collect())
}

fn indicator_rows(i: &Indicators) -> Vec<pages::IndRow> {
    let p = TechParams::default();
    let price = |v: Option<f64>| v.map_or("-".into(), |x| format!("{x:.0}"));
    let share = |v: Option<f64>| v.map_or("-".into(), |x| format!("{:.1}%", x * 100.0));
    let row = |group: &str, name: &str, value: String, note: String| pages::IndRow {
        group: group.into(),
        name: name.into(),
        value,
        note,
    };
    let atr_share = match (i.atr14_ta, i.close) {
        (Some(a), Some(c)) if c > 0.0 => Some(a / c),
        _ => None,
    };
    let trend = match i.trend {
        Some(PriceTrend::Up) => "UP",
        Some(PriceTrend::Down) => "DOWN",
        Some(PriceTrend::Side) => "SIDE",
        None => "-",
    };
    vec![
        row("Trend", "Trend", trend.into(), "UP: close above EMA20 above EMA50; DOWN: the reverse; otherwise SIDE".into()),
        row("Trend", "Close (adjusted)", price(i.close), "Close of the session".into()),
        row("Trend", "EMA20", price(i.ema20), format!("Exponential average of {} closes", p.ema_fast)),
        row("Trend", "EMA50", price(i.ema50), format!("Exponential average of {} closes", p.ema_slow)),
        row("Volatility", "ATR14", price(i.atr14_ta), "Mean of the last 14 true ranges, in rupiah".into()),
        row("Volatility", "ATR14 / close", share(atr_share), "The same range as a share of the price".into()),
        row("Volatility", "Bollinger width 20", share(i.bbw20), "Four standard deviations of 20 closes over their mean".into()),
        row(
            "Volatility",
            "Squeeze (now / recent)",
            format!("{} / {}", flag(i.squeeze), flag(i.squeeze_recent)),
            format!(
                "Width at or below the {:.0}th percentile of the previous {} sessions; recent: in the {} sessions before this one",
                p.squeeze_percentile * 100.0,
                p.squeeze_lookback,
                p.squeeze_recent_days
            ),
        ),
        row("Levels", "Resistance 20", price(i.r20), format!("Highest high of the {} sessions before this one", p.breakout_lookback)),
        row("Levels", "Support 20", price(i.s20), format!("Lowest low of the {} sessions before this one", p.breakout_lookback)),
        row("Levels", "Breakout", flag(i.breakout), "Close above resistance 20".into()),
        row("Levels", "Extension (ATR)", pct(i.extension), "(close - EMA20) / ATR14".into()),
        row("Levels", "Overextended", flag(i.overextended), format!("Extension of {} or more", p.overextended_atr)),
        row(
            "Volume",
            "Up / down day volume",
            format!("{} / {}", pct(i.up_vol_ratio), pct(i.down_vol_ratio)),
            "Mean volume of up days and of down days over 20 sessions, each over the mean of all 20".into(),
        ),
    ]
}

/// None when the ticker has no row on that session.
fn stock(
    src: &mut dyn Source,
    ctx: &Ctx,
    ticker: &str,
    date: Option<&str>,
    tab: Option<&str>,
    query: &str,
) -> Result<Option<String>, String> {
    let session = session_of(src, date)?;
    let date = fmt(session);
    let loaded = cache::loaded(src, session)?;
    let (inp, all) = (&loaded.inp, &loaded.rows);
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
    let indicators = inp.bars.get(ticker).map_or_else(Vec::new, |tb| {
        indicator_rows(&compute_indicators(&adjusted_series(
            &inp.cal[inp.cal.len().saturating_sub(HISTORY_CAP)..],
            tb,
        )))
    });
    let window = pages::clean_window(query_param(query, "n").as_deref());
    let days: Vec<(Date, Option<f64>, Option<f64>)> = inp
        .cal
        .iter()
        .rev()
        .take(window)
        .map(|d| {
            let bar = inp.bars.get(ticker).and_then(|m| m.get(d));
            (*d, bar.and_then(|b| b.close), bar.and_then(|b| b.value))
        })
        .collect();
    let (flow_history, streak) = flow_history(src, ticker, &date, &days)?;
    let brokers = (tab == Some("flow"))
        .then(|| stock_brokers(src, ticker, &date, window))
        .transpose()?;
    // the chart is only drawn on the first tab, which is also what an unknown tab falls back to
    let chart = if matches!(
        tab,
        Some("flow" | "evidence" | "ownership" | "season" | "tape" | "financials")
    ) {
        Vec::new()
    } else {
        price_history(src, ticker, session, window)?
    };
    // `ticker` matched a computed row above, so it is a stored stock code
    let ownership = (tab == Some("ownership"))
        .then(|| ownership_tab(src, ticker, &date))
        .transpose()?;
    let tape = (tab == Some("tape"))
        .then(|| tape_tab(src, ticker, query))
        .transpose()?;
    let financials = (tab == Some("financials"))
        .then(|| financials_tab(src, ticker))
        .transpose()?;
    let season = (tab == Some("season"))
        .then(|| {
            let years = season::clean_years(query_param(query, "years").as_deref());
            let index = query_param(query, "of").as_deref() == Some("index");
            season_tab(src, ticker, &date, years, index)
        })
        .transpose()?;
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
            window,
            chart,
            flow_history,
            streak,
            brokers,
            ownership,
            season,
            tape,
            financials,
        },
        tab,
    )))
}

/// Stocks seen in the last 60 days whose code starts with `q` or whose name contains it; `q` is already cleaned (`search::clean`).
fn search_hits(src: &mut dyn Source, q: &str) -> Result<Vec<pages::SearchHit>, String> {
    let sql = format!(
        "SELECT t.ticker, coalesce(t.name, ''), p.close::float8, p.prev::float8 FROM tickers t \
LEFT JOIN price_bars p ON p.ticker = t.ticker AND p.session_date = (SELECT max(session_date) FROM price_bars) \
WHERE t.last_seen >= (SELECT max(session_date) FROM price_bars) - 60 AND (t.ticker LIKE '{q}%' OR upper(t.name) LIKE '%{q}%') \
ORDER BY (t.ticker = '{q}') DESC, (t.ticker LIKE '{q}%') DESC, t.ticker LIMIT {}",
        search::LIMIT
    );
    let mut out = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        out.push(pages::SearchHit {
            ticker: rows::text(&r[0]).map_err(err)?,
            name: r[1].clone().unwrap_or_default(),
            close: rows::f64_opt(&r[2]).map_err(err)?,
            prev: rows::f64_opt(&r[3]).map_err(err)?,
        });
    }
    Ok(out)
}

/// The newest quarterly statements of one stock; `None` where the database has no statements table.
fn financials_tab(src: &mut dyn Source, ticker: &str) -> Result<Option<financials::Financials>, String> {
    let have = src
        .query(
            "SELECT coalesce(has_table_privilege(to_regclass('public.financial_statements'), 'SELECT'), false)::text",
        )
        .map_err(err)?;
    if have.first().and_then(|r| r[0].as_deref()) != Some("true") {
        return Ok(None);
    }
    // `ticker` matched a computed row, so it is a stored stock code and safe to put in the statement
    let mut rows = Vec::new();
    for r in src
        .query(&format!(
            "SELECT report_type, year::int, quarter::int, label, data::text FROM financial_statements WHERE ticker = '{ticker}' AND period = 'quarterly' \
AND (year, quarter) IN (SELECT year, quarter FROM financial_statements WHERE ticker = '{ticker}' AND period = 'quarterly' \
GROUP BY year, quarter ORDER BY year DESC, quarter DESC LIMIT {})",
            financials::QUARTERS
        ))
        .map_err(err)?
    {
        // a row whose JSON cannot be read is left out, not guessed
        let Ok(data) = serde_json::from_str(r[4].as_deref().unwrap_or("")) else {
            continue;
        };
        rows.push(financials::StatementRow {
            report_type: rows::text(&r[0]).map_err(err)?,
            year: rows::text(&r[1]).map_err(err)?.parse().unwrap_or(0),
            quarter: rows::text(&r[2]).map_err(err)?.parse().unwrap_or(0),
            label: r[3].clone().unwrap_or_default(),
            data,
        });
    }
    Ok(Some(financials::build(&rows)))
}

/// Minute flow and large trades of one stock for one recorded session; `None` where the database has no tape tables.
fn tape_tab(src: &mut dyn Source, ticker: &str, query: &str) -> Result<Option<pages::TapeTab>, String> {
    let have = src
        .query(
            "SELECT (coalesce(has_table_privilege(to_regclass('public.trade_flow_1m'), 'SELECT'), false) \
AND coalesce(has_table_privilege(to_regclass('public.trade_tape'), 'SELECT'), false))::text",
        )
        .map_err(err)?;
    if have.first().and_then(|r| r[0].as_deref()) != Some("true") {
        return Ok(None);
    }
    // `ticker` matched a computed row, so it is a stored stock code and safe to put in the statement
    let days: Vec<String> = src
        .query(&format!(
            "SELECT DISTINCT session_date::text FROM trade_flow_1m WHERE ticker = '{ticker}' ORDER BY 1 DESC LIMIT {}",
            tape::DAYS
        ))
        .map_err(err)?
        .iter()
        .filter_map(|r| r[0].clone())
        .collect();
    let day = query_param(query, "day")
        .filter(|d| days.contains(d))
        .or_else(|| days.first().cloned());
    let Some(day) = day else {
        return Ok(Some(pages::TapeTab {
            days,
            day: String::new(),
            summary: Default::default(),
            big: Vec::new(),
            big_n: 0,
        }));
    };
    let f = |c: &Option<String>| rows::f64_opt(c).map_err(err);
    let mut minutes = Vec::new();
    for r in src
        .query(&format!(
            "SELECT minute::int, n_buy::float8, n_sell::float8, buy_val::float8, sell_val::float8, max_val::float8 FROM trade_flow_1m WHERE ticker = '{ticker}' AND session_date = DATE '{day}' ORDER BY minute"
        ))
        .map_err(err)?
    {
        minutes.push(tape::MinuteRow {
            minute: rows::text(&r[0]).map_err(err)?.parse().unwrap_or(0),
            n_buy: f(&r[1])?.unwrap_or(0.0),
            n_sell: f(&r[2])?.unwrap_or(0.0),
            buy_val: f(&r[3])?.unwrap_or(0.0),
            sell_val: f(&r[4])?.unwrap_or(0.0),
            max_val: f(&r[5])?,
        });
    }
    let big_n: usize = one(
        src,
        &format!("SELECT count(*) FROM trade_tape WHERE big AND ticker = '{ticker}' AND session_date = DATE '{day}'"),
    )?
    .parse()
    .unwrap_or(0);
    let mut big = Vec::new();
    for r in src
        .query(&format!(
            "SELECT to_char(at, 'HH24:MI:SS'), side, price::float8, lots::float8, value::float8 FROM trade_tape WHERE big AND ticker = '{ticker}' \
AND session_date = DATE '{day}' ORDER BY id DESC LIMIT {}",
            tape::BIG_ROWS
        ))
        .map_err(err)?
    {
        big.push(tape::Big {
            at: rows::text(&r[0]).map_err(err)?,
            buy: r[1].as_deref() == Some("B"),
            price: f(&r[2])?.unwrap_or(0.0),
            lots: f(&r[3])?.unwrap_or(0.0),
            value: f(&r[4])?.unwrap_or(0.0),
        });
    }
    Ok(Some(pages::TapeTab {
        days,
        day,
        summary: tape::summarise(&minutes),
        big,
        big_n,
    }))
}

/// KSEI, registry and above-1% rows of one stock up to `date`.
fn ownership_tab(src: &mut dyn Source, ticker: &str, date: &str) -> Result<pages::Ownership, String> {
    let codes = |side: &str| {
        ownership::CODES
            .iter()
            .map(|c| format!("coalesce((detail->'{side}'->>'{}')::float8, 0)", c.0))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sql = format!(
        "SELECT month_end::text, (detail->>'scripless_pct')::float8, {}, {} FROM ownership_monthly \
WHERE ticker = '{ticker}' AND month_end <= DATE '{date}' AND detail IS NOT NULL ORDER BY month_end DESC LIMIT 36",
        codes("local"),
        codes("foreign")
    );
    let mut months = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        let mut v = [0.0; 18];
        for (i, x) in v.iter_mut().enumerate() {
            *x = rows::f64_opt(&r[2 + i]).map_err(err)?.unwrap_or(0.0);
        }
        let (mut local, mut foreign) = ([0.0; 9], [0.0; 9]);
        local.copy_from_slice(&v[..9]);
        foreign.copy_from_slice(&v[9..]);
        months.push(ownership::Month {
            date: rows::text(&r[0]).map_err(err)?,
            local,
            foreign,
            scripless: rows::f64_opt(&r[1]).map_err(err)?,
        });
    }
    months.reverse();

    let sql = format!(
        "SELECT month_end::text, holders_sid::float8 FROM free_float_monthly WHERE ticker = '{ticker}' AND holders_sid IS NOT NULL \
AND month_end <= DATE '{date}' ORDER BY month_end DESC LIMIT 14"
    );
    let mut counts = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        let h = rows::f64_opt(&r[1]).map_err(err)?.unwrap_or(0.0);
        counts.push((rows::text(&r[0]).map_err(err)?, h as i64));
    }
    let (holders, holders_skipped) = ownership::holders(counts);

    let sql = format!(
        "SELECT month_end::text, row_seq::float8, coalesce(investor, ''), classification, controller, origin, scripless::float8, scrip::float8, \
pct::float8 FROM holders_1pct WHERE ticker = '{ticker}' AND month_end <= DATE '{date}' AND month_end >= (SELECT max(month_end) - INTERVAL '13 months' \
FROM holders_1pct WHERE ticker = '{ticker}' AND month_end <= DATE '{date}') ORDER BY month_end DESC, row_seq"
    );
    let mut list = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        list.push(ownership::Holder {
            month: rows::text(&r[0]).map_err(err)?,
            seq: rows::f64_opt(&r[1]).map_err(err)?.unwrap_or(0.0) as i64,
            investor: r[2].clone().unwrap_or_default(),
            classification: r[3].clone(),
            controller: r[4].clone(),
            origin: r[5].clone(),
            scripless: rows::f64_opt(&r[6]).map_err(err)?,
            scrip: rows::f64_opt(&r[7]).map_err(err)?,
            pct: rows::f64_opt(&r[8]).map_err(err)?,
        });
    }
    Ok(pages::Ownership {
        balance: ownership::balance(&months),
        holders,
        holders_skipped,
        one_pct: ownership::one_pct(&list),
    })
}

/// Closes of the stock (or the index) for `years` years up to `date`.
fn season_tab(
    src: &mut dyn Source,
    ticker: &str,
    date: &str,
    years: u32,
    index: bool,
) -> Result<pages::SeasonTab, String> {
    let from = format!("DATE '{date}' - INTERVAL '{years} years'");
    let sql = if index {
        format!(
            "SELECT session_date::text, extract(isodow FROM session_date)::int, close::float8, 0 FROM index_bars WHERE index_code = 'COMPOSITE' \
AND close > 0 AND session_date <= DATE '{date}' AND session_date >= {from} ORDER BY session_date"
        )
    } else {
        format!(
            "SELECT p.session_date::text, extract(isodow FROM p.session_date)::int, p.close::float8, (EXISTS (SELECT 1 FROM corp_actions c \
WHERE c.ticker = p.ticker AND c.type = 'share_count_change' AND c.ex_date BETWEEN p.session_date - 3 AND p.session_date + 3))::int \
FROM price_bars p WHERE p.ticker = '{ticker}' AND p.close > 0 AND coalesce(p.volume, 0) > 0 AND p.session_date <= DATE '{date}' \
AND p.session_date >= {from} ORDER BY p.session_date"
        )
    };
    let mut closes = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        closes.push(season::Close {
            date: rows::text(&r[0]).map_err(err)?,
            weekday: rows::f64_opt(&r[1]).map_err(err)?.unwrap_or(0.0) as u32,
            close: rows::f64_opt(&r[2]).map_err(err)?.unwrap_or(0.0),
            excluded: r[3].as_deref() == Some("1"),
        });
    }
    Ok(pages::SeasonTab {
        years,
        index,
        season: season::season(&closes),
    })
}

fn dominant_page(src: &mut dyn Source, date: Option<&str>, min: Option<&str>) -> Result<pages::Brokers, String> {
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
    let names = names_map(src)?;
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
    Ok(pages::Brokers {
        session,
        days,
        min_value,
        n_stocks: stocks.len(),
        n_shown,
        n_below: stocks.len() - n_shown,
        incomplete,
        buys: buys.iter().map(|s| mk(s, true)).collect(),
        sells: sells.iter().map(|s| mk(s, false)).collect(),
    })
}

fn date_list(days: &[String]) -> String {
    days.iter()
        .map(|d| format!("DATE '{d}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Broker names: the sandbox has its own table; production keeps the name on each ladder row (the newest of the last 5 sessions; a wider scan took 6 s on the server).
fn names_map(src: &mut dyn Source) -> Result<std::collections::BTreeMap<String, String>, String> {
    let local = src
        .query("SELECT coalesce(has_table_privilege(to_regclass('public.local_broker_names'), 'SELECT'), false)::text")
        .map_err(err)?;
    let sql = if local.first().and_then(|r| r[0].as_deref()) == Some("true") {
        "SELECT broker_code, coalesce(broker_name,'') FROM local_broker_names"
    } else {
        "SELECT DISTINCT ON (broker_code) broker_code, broker_name FROM broker_levels \
WHERE session_date IN (SELECT session_date FROM trading_calendar WHERE session_date <= (SELECT max(session_date) FROM broker_levels) ORDER BY session_date DESC LIMIT 5) \
AND coalesce(broker_name,'') <> '' ORDER BY broker_code, session_date DESC"
    };
    let mut names = std::collections::BTreeMap::new();
    for r in src.query(sql).map_err(err)? {
        names.insert(rows::text(&r[0]).map_err(err)?, r[1].clone().unwrap_or_default());
    }
    Ok(names)
}

fn stalker_page(
    src: &mut dyn Source,
    broker: Option<&str>,
    window: usize,
    foreign_only: bool,
) -> Result<pages::StalkerPage, String> {
    let names = names_map(src)?;
    // every broker code with a flag for "no trades for more than 30 days before the newest day" (loose index scan, as production)
    let mut options = Vec::new();
    let mut codes = Vec::new();
    for r in src
        .query(&format!(
            "WITH RECURSIVE c AS (SELECT min(broker_code) AS code FROM broker_flows_full UNION ALL \
SELECT (SELECT min(broker_code) FROM broker_flows_full WHERE broker_code > c.code) FROM c WHERE c.code IS NOT NULL) \
SELECT c.code, (SELECT max(session_date) FROM broker_flows_full) - (SELECT max(f.session_date) FROM broker_flows_full f WHERE f.broker_code = c.code) > {}, \
(SELECT max(f.session_date)::text FROM broker_flows_full f WHERE f.broker_code = c.code) FROM c WHERE c.code IS NOT NULL ORDER BY c.code",
            stalker::INACTIVE_DAYS
        ))
        .map_err(err)?
    {
        let code = rows::text(&r[0]).map_err(err)?;
        let inactive = r[1].as_deref() == Some("t");
        let foreign = inventory::is_foreign(&code);
        let name = names.get(&code).cloned().unwrap_or_default();
        let mut label = if name.is_empty() { code.clone() } else { format!("{code} · {name}") };
        if inactive {
            label.push_str(&format!(" (no trades since {})", r[2].clone().unwrap_or_default()));
        }
        codes.push(code.clone());
        if !foreign_only || foreign {
            options.push((code, label));
        }
    }
    let broker = broker
        .filter(|b| stalker::valid_broker(b) && codes.iter().any(|c| c == b))
        .map(str::to_string);
    let mut page = pages::StalkerPage {
        broker: broker.clone(),
        window,
        foreign_only,
        options,
        days: Vec::new(),
        missing: Vec::new(),
        n_pairs: 0,
        n_complete: 0,
        buys: Vec::new(),
        sells: Vec::new(),
        n_buys: 0,
        n_sells: 0,
        total_net: None,
    };
    let Some(broker) = broker else { return Ok(page) };
    let mut days = Vec::new();
    for r in src
        .query(&format!(
            "WITH RECURSIVE d AS (SELECT max(session_date) AS s FROM broker_flows_full UNION ALL \
SELECT (SELECT max(session_date) FROM broker_flows_full WHERE session_date < d.s) FROM d WHERE d.s IS NOT NULL) \
SELECT s::text FROM d WHERE s IS NOT NULL LIMIT {window}"
        ))
        .map_err(err)?
    {
        days.push(rows::text(&r[0]).map_err(err)?);
    }
    days.sort();
    if days.is_empty() {
        return Ok(page);
    }
    let list = date_list(&days);
    let in_span: std::collections::BTreeSet<String> = src
        .query(&format!(
            "SELECT session_date::text FROM trading_calendar WHERE session_date BETWEEN DATE '{}' AND DATE '{}'",
            days[0],
            days[days.len() - 1]
        ))
        .map_err(err)?
        .iter()
        .filter_map(|r| r[0].clone())
        .collect();
    page.missing = in_span.into_iter().filter(|d| !days.contains(d)).collect();
    let r = src
        .query(&format!(
            "SELECT count(*), count(*) FILTER (WHERE sb > 0 AND abs(sb - ss) <= 0.01 * sb) FROM \
(SELECT sum(buy_val) AS sb, sum(sell_val) AS ss FROM broker_flows_full WHERE session_date IN ({list}) GROUP BY session_date, ticker) t"
        ))
        .map_err(err)?;
    page.n_pairs = r[0][0].as_deref().unwrap_or("0").parse().unwrap_or(0);
    page.n_complete = r[0][1].as_deref().unwrap_or("0").parse().unwrap_or(0);
    page.days = days;
    if stalker::covered(page.n_pairs, page.n_complete) {
        let mut totals: Vec<stalker::Totals> = Vec::new();
        for r in src
            .query(&format!(
                "WITH ok AS (SELECT session_date, ticker FROM broker_flows_full WHERE session_date IN ({list}) GROUP BY session_date, ticker \
HAVING sum(buy_val) > 0 AND abs(sum(buy_val) - sum(sell_val)) <= 0.01 * sum(buy_val)) \
SELECT f.ticker, sum(f.buy_val)::float8, sum(f.sell_val)::float8, sum(f.buy_vol)::float8, sum(f.sell_vol)::float8, \
count(*) FILTER (WHERE f.buy_val > f.sell_val), count(*) FROM broker_flows_full f JOIN ok USING (session_date, ticker) \
WHERE f.broker_code = '{broker}' AND f.session_date IN ({list}) GROUP BY f.ticker"
            ))
            .map_err(err)?
        {
            let f = |i: usize| rows::f64_opt(&r[i]).map(|v| v.unwrap_or(0.0)).map_err(err);
            totals.push((rows::text(&r[0]).map_err(err)?, f(1)?, f(2)?, f(3)?, f(4)?, f(5)? as usize, f(6)? as usize));
        }
        let shaped = stalker::shape(&totals);
        page.total_net = (!shaped.is_empty()).then(|| shaped.iter().map(|r| r.net).sum());
        let (b, sl, nb, ns) = stalker::split(&shaped);
        page.buys = b.into_iter().cloned().collect();
        page.sells = sl.into_iter().cloned().collect();
        page.n_buys = nb;
        page.n_sells = ns;
    }
    Ok(page)
}

/// One stock's broker tables over a period. `period`: its traded sessions since its first broker row (newest `sessions` of them, up to
/// `upto`). `days`: those with a complete table (bought and sold within 1%), none when fewer than 80% of the stored days are complete.
/// `rows` are indexed on `days`.
struct BrokerPeriod {
    period: Vec<String>,
    stored: usize,
    days: Vec<String>,
    rows: Vec<inventory::DayRow>,
}

fn broker_period(
    src: &mut dyn Source,
    ticker: &str,
    sessions: Option<usize>,
    year_to_date: bool,
    upto: Option<&str>,
) -> Result<BrokerPeriod, String> {
    let to = |column: &str| upto.map_or(String::new(), |d| format!(" AND {column} <= DATE '{d}'"));
    let mut period: Vec<String> = src
        .query(&format!(
            "WITH first AS (SELECT min(session_date) AS f FROM broker_flows_full WHERE ticker = '{ticker}'), \
d AS (SELECT p.session_date FROM price_bars p, first WHERE p.ticker = '{ticker}' AND p.session_date >= first.f AND p.volume > 0{} \
UNION SELECT DISTINCT session_date FROM broker_flows_full WHERE ticker = '{ticker}'{}) \
SELECT session_date::text FROM d ORDER BY session_date DESC LIMIT {}",
            to("p.session_date"),
            to("session_date"),
            sessions.map_or("ALL".to_string(), |n| n.to_string())
        ))
        .map_err(err)?
        .iter()
        .filter_map(|r| r[0].clone())
        .collect();
    period.sort();
    if year_to_date {
        if let Some(last) = period.last().cloned() {
            let from = format!("{}-01-01", &last[..4]);
            period.retain(|d| *d >= from);
        }
    }
    let mut out = BrokerPeriod {
        period,
        stored: 0,
        days: Vec::new(),
        rows: Vec::new(),
    };
    if out.period.is_empty() {
        return Ok(out);
    }
    let got = src
        .query(&format!(
            "SELECT session_date::text, (sum(buy_val) > 0 AND abs(sum(buy_val) - sum(sell_val)) <= 0.01 * sum(buy_val))::text FROM broker_flows_full \
WHERE ticker = '{ticker}' AND session_date IN ({}) GROUP BY session_date ORDER BY session_date",
            date_list(&out.period)
        ))
        .map_err(err)?;
    out.stored = got.len();
    let days: Vec<String> = got
        .iter()
        .filter(|r| r[1].as_deref() == Some("true"))
        .filter_map(|r| r[0].clone())
        .collect();
    if !inventory::keep_days(days.len(), got.len()) {
        return Ok(out);
    }
    for r in src
        .query(&format!(
            "SELECT session_date::text, broker_code, buy_val::float8, sell_val::float8, buy_vol::float8, sell_vol::float8 FROM broker_flows_full WHERE ticker = '{ticker}' AND session_date IN ({})",
            date_list(&days)
        ))
        .map_err(err)?
    {
        let d = rows::text(&r[0]).map_err(err)?;
        if let Some(i) = days.iter().position(|x| *x == d) {
            let f = |k: usize| rows::f64_opt(&r[k]).map(|v| v.unwrap_or(0.0)).map_err(err);
            out.rows.push((i, rows::text(&r[1]).map_err(err)?, f(2)?, f(3)?, f(4)?, f(5)?));
        }
    }
    out.days = days;
    Ok(out)
}

/// The inventory lines of the five biggest net buyers and sellers over `days`.
fn inventory_lines(
    src: &mut dyn Source,
    days: usize,
    day_rows: &[inventory::DayRow],
    lots: bool,
    investor: &str,
) -> Result<Vec<pages::InvLine>, String> {
    let names = names_map(src)?;
    let series = inventory::running(days, day_rows, lots, investor);
    let (buyers, sellers) = inventory::pick(&series);
    Ok(buyers
        .iter()
        .map(|c| (c, true))
        .chain(sellers.iter().map(|c| (c, false)))
        .map(|(code, buyer)| {
            let sr = &series[code];
            let on_side = if buyer { sr.days_up } else { sr.days_down };
            pages::InvLine {
                code: code.clone(),
                name: names.get(code).cloned().unwrap_or_default(),
                buyer,
                foreign: sr.foreign,
                steady: inventory::steady(on_side, sr.days, days),
                last: *sr.vals.last().unwrap_or(&0.0),
                on_side,
                days: sr.days,
                extreme: if buyer { sr.peak } else { sr.trough },
                vals: sr.vals.clone(),
            }
        })
        .collect())
}

/// Transaction chart and inventory of the Broker flow tab, over the same number of sessions, ending at the session shown.
fn stock_brokers(src: &mut dyn Source, ticker: &str, date: &str, window: usize) -> Result<pages::StockBrokers, String> {
    let got = broker_period(src, ticker, Some(window), false, Some(date))?;
    let mut out = pages::StockBrokers {
        n_period: got.period.len(),
        stored: got.stored,
        days: got.days.len(),
        period: got.period,
        closes: Vec::new(),
        tx: None,
        inventory: Vec::new(),
    };
    if got.days.is_empty() {
        return Ok(out);
    }
    let at: std::collections::BTreeMap<&str, usize> =
        out.period.iter().enumerate().map(|(i, d)| (d.as_str(), i)).collect();
    let mut present = vec![false; out.period.len()];
    for d in &got.days {
        if let Some(i) = at.get(d.as_str()) {
            present[*i] = true;
        }
    }
    let mut closes = vec![None; out.period.len()];
    for r in src
        .query(&format!(
            "SELECT session_date::text, close::float8 FROM price_bars WHERE ticker = '{ticker}' AND session_date IN ({})",
            date_list(&out.period)
        ))
        .map_err(err)?
    {
        if let Some(i) = at.get(rows::text(&r[0]).map_err(err)?.as_str()) {
            closes[*i] = rows::f64_opt(&r[1]).map_err(err)?;
        }
    }
    let on_period: Vec<inventory::DayRow> = got
        .rows
        .iter()
        .filter_map(|r| {
            let i = *at.get(got.days[r.0].as_str())?;
            Some((i, r.1.clone(), r.2, r.3, r.4, r.5))
        })
        .collect();
    out.tx = Some(txchart::build(&present, &on_period));
    out.closes = closes;
    out.inventory = inventory_lines(src, got.days.len(), &got.rows, false, "all")?;
    Ok(out)
}

fn inventory_page(
    src: &mut dyn Source,
    ticker: Option<&str>,
    range: Option<&str>,
    unit: Option<&str>,
    investor: Option<&str>,
) -> Result<pages::InventoryPage, String> {
    let ticker = ticker
        .filter(|t| inventory::valid_stock(t))
        .unwrap_or(inventory::DEFAULT_TICKER)
        .to_string();
    let range = inventory::valid_range(range);
    let n = inventory::RANGES.iter().find(|r| r.0 == range).and_then(|r| r.1);
    let lots = unit == Some("lot");
    let investor = match investor {
        Some("domestic") => "domestic",
        Some("foreign") => "foreign",
        _ => "all",
    };
    let mut page = pages::InventoryPage {
        ticker: ticker.clone(),
        range: range.into(),
        lots,
        investor: investor.into(),
        n_all: 0,
        n_period: 0,
        days: Vec::new(),
        lines: Vec::new(),
    };
    let got = broker_period(src, &ticker, n, range == "YTD", None)?;
    page.n_period = got.period.len();
    page.n_all = got.stored;
    if got.days.is_empty() {
        return Ok(page);
    }
    let (days, day_rows) = (got.days, got.rows);
    page.lines = inventory_lines(src, days.len(), &day_rows, lots, investor)?;
    page.days = days;
    Ok(page)
}

fn brokers_view(src: &mut dyn Source, ctx: &Ctx, date: Option<&str>, query: &str) -> Result<String, String> {
    let q = |k: &str| query_param(query, k);
    let tab = pages::broker_tab(q("tab").as_deref());
    let body = match tab {
        "stalker" => {
            let broker = q("broker").unwrap_or_default();
            let window = stalker::valid_window(q("window").as_deref());
            pages::stalker_body(&stalker_page(
                src,
                Some(broker.as_str()).filter(|b| !b.is_empty()),
                window,
                q("foreign").as_deref() == Some("1"),
            )?)
        }
        "inventory" => pages::inventory_body(&inventory_page(
            src,
            q("ticker").as_deref(),
            q("range").as_deref(),
            q("unit").as_deref(),
            q("investor").as_deref(),
        )?),
        "retail" => pages::retail_body(&retail_page(src, retail::valid_sort(q("sort").as_deref()))?),
        _ => pages::dominant_body(&dominant_page(src, date, q("min").as_deref())?),
    };
    Ok(pages::brokers_shell(ctx, tab, &body))
}

/// The last `retail::WINDOW` sessions of the complete broker table. Dates come from the database, codes from the shared list.
fn retail_page(src: &mut dyn Source, sort: &'static str) -> Result<pages::RetailPage, String> {
    let mut days: Vec<String> = Vec::new();
    for r in src
        .query(&format!(
            "WITH RECURSIVE d AS (SELECT max(session_date) AS s FROM broker_flows_full UNION ALL \
SELECT (SELECT max(session_date) FROM broker_flows_full WHERE session_date < d.s) FROM d WHERE d.s IS NOT NULL) \
SELECT s::text FROM d WHERE s IS NOT NULL LIMIT {}",
            retail::WINDOW
        ))
        .map_err(err)?
    {
        days.push(rows::text(&r[0]).map_err(err)?);
    }
    days.sort();
    let mut page = pages::RetailPage {
        sort,
        start: days.first().cloned().unwrap_or_default(),
        end: days.last().cloned().unwrap_or_default(),
        n_days: days.len(),
        built: Default::default(),
    };
    if days.is_empty() {
        return Ok(page);
    }
    let list = date_list(&days);
    let codes: Vec<String> = vg_core::cohort::brokers::RETAIL_BROKERS
        .iter()
        .map(|c| format!("'{c}'"))
        .collect();
    let codes = codes.join(",");
    let sum = |col: &str| format!("coalesce(sum({col}) FILTER (WHERE broker_code IN ({codes})), 0)::float8");
    let mut stock_days = Vec::new();
    for r in src
        .query(&format!(
            "SELECT ticker, session_date::text, {}, {}, {}, {}, coalesce(sum(buy_val), 0)::float8 FROM broker_flows_full \
WHERE session_date IN ({list}) GROUP BY ticker, session_date",
            sum("buy_val"),
            sum("sell_val"),
            sum("buy_vol"),
            sum("sell_vol")
        ))
        .map_err(err)?
    {
        let f = |i: usize| {
            rows::f64_opt(&r[i])
                .map(|v| v.unwrap_or(0.0))
                .map_err(err)
        };
        stock_days.push(retail::Day {
            ticker: rows::text(&r[0]).map_err(err)?,
            session: rows::text(&r[1]).map_err(err)?,
            buy: f(2)?,
            sell: f(3)?,
            buy_vol: f(4)?,
            sell_vol: f(5)?,
            value: f(6)?,
        });
    }
    let mut prices: std::collections::BTreeMap<String, retail::Price> = Default::default();
    for r in src
        .query(&format!(
            "SELECT ticker, session_date::text, close::float8, prev::float8 FROM price_bars WHERE session_date IN ({list}) ORDER BY ticker, session_date"
        ))
        .map_err(err)?
    {
        let d = rows::text(&r[1]).map_err(err)?;
        let close = rows::f64_opt(&r[2]).map_err(err)?;
        let prev = rows::f64_opt(&r[3]).map_err(err)?;
        let p = prices.entry(rows::text(&r[0]).map_err(err)?).or_default();
        if d == page.start {
            p.before = prev;
        }
        if d == page.end {
            p.now = close;
        }
        if let (Some(c), Some(pv)) = (close, prev) {
            if c > 0.0 && pv > 0.0 {
                p.change = Some((1.0 + p.change.unwrap_or(0.0)) * (c / pv) - 1.0);
            }
        }
    }
    page.built = retail::build(&stock_days, days.len(), &prices, sort);
    Ok(page)
}

/// Form rows of the range from `disclosure_holdings`, the closes for rows without a form price, and filings with no parsed row.
fn insider_tab(src: &mut dyn Source, query: &str) -> Result<pages::InsiderPage, String> {
    let today = one(src, "SELECT current_date::text")?;
    let params = insider::Params::clean(|k| query_param(query, k), &today);
    let mut filter = format!("h.filed_date BETWEEN DATE '{}' AND DATE '{}'", params.from, params.to);
    let mut ffilter = format!("f.filed_date BETWEEN DATE '{}' AND DATE '{}'", params.from, params.to);
    if !params.ticker.is_empty() {
        filter.push_str(&format!(" AND h.ticker = '{}'", params.ticker));
        ffilter.push_str(&format!(" AND f.ticker = '{}'", params.ticker));
    }
    if !params.name.is_empty() {
        filter.push_str(&format!(
            " AND upper(regexp_replace(btrim(h.reporter_name), '\\s+', ' ', 'g')) = '{}'",
            params.name.replace('\'', "''")
        ));
    }
    let b = |c: &Option<String>| c.as_deref() == Some("true");
    let mut raw = Vec::new();
    for r in src
        .query(&format!(
            "SELECT h.no_pengumuman, h.ticker, h.filed_date::text, h.reporter_name, h.is_insider::text, h.position, \
coalesce(h.is_controller, false)::text, h.voting_rights_before::float8, h.voting_rights_after::float8, h.transaction_type, h.direction, \
h.shares_qty::float8, h.price::float8, h.transaction_date::text, h.purpose, f.pdf_url \
FROM disclosure_holdings h LEFT JOIN disclosure_filings f USING (no_pengumuman) WHERE {filter} \
ORDER BY h.filed_date DESC, h.no_pengumuman DESC, h.row_seq"
        ))
        .map_err(err)?
    {
        raw.push(insider::RawRow {
            no: rows::text(&r[0]).map_err(err)?,
            ticker: rows::text(&r[1]).map_err(err)?,
            filed: rows::text(&r[2]).map_err(err)?,
            name: r[3].clone(),
            insider: r[4].as_deref().map(|v| v == "true"),
            position: r[5].clone(),
            controller: b(&r[6]),
            vr_before: rows::f64_opt(&r[7]).map_err(err)?,
            vr_after: rows::f64_opt(&r[8]).map_err(err)?,
            ttype: r[9].clone(),
            direction: r[10].clone(),
            qty: rows::f64_opt(&r[11]).map_err(err)?,
            price: rows::f64_opt(&r[12]).map_err(err)?,
            tdate: r[13].clone(),
            purpose: r[14].clone(),
            pdf: r[15].clone(),
        });
    }
    let mut need: Vec<String> = raw
        .iter()
        .filter(|r| r.price.is_none() && r.qty.is_some())
        .filter_map(|r| {
            let d = r.tdate.as_deref().filter(|d| valid_date(d))?;
            valid_ticker(&r.ticker).then(|| format!("('{}', DATE '{d}')", r.ticker))
        })
        .collect();
    need.sort();
    need.dedup();
    let mut closes = std::collections::BTreeMap::new();
    for chunk in need.chunks(500) {
        for r in src
            .query(&format!(
                "SELECT ticker, session_date::text, close::float8 FROM price_bars WHERE close > 0 AND (ticker, session_date) IN (VALUES {})",
                chunk.join(", ")
            ))
            .map_err(err)?
        {
            if let Some(c) = rows::f64_opt(&r[2]).map_err(err)? {
                closes.insert((rows::text(&r[0]).map_err(err)?, rows::text(&r[1]).map_err(err)?), c);
            }
        }
    }
    let unparsed: usize = one(
        src,
        &format!(
            "SELECT count(*) FROM disclosure_filings f WHERE {ffilter} AND NOT EXISTS (SELECT 1 FROM disclosure_holdings h WHERE h.no_pengumuman = f.no_pengumuman)"
        ),
    )?
    .parse()
    .unwrap_or(0);
    let view = insider::build(&raw, &closes, unparsed, &params);
    Ok(pages::InsiderPage { params, view })
}

fn screener_view(src: &mut dyn Source, ctx: &Ctx, date: Option<&str>, query: &str) -> Result<String, String> {
    let q = |k: &str| query_param(query, k);
    let tab = pages::screener_tab(q("tab").as_deref());
    if tab == "insider" {
        return Ok(pages::insider(ctx, &insider_tab(src, query)?));
    }
    let horizon = screener::valid_horizon(q("h").as_deref());
    let sessions: Vec<String> = src
        .query("SELECT session_date::text FROM trading_calendar c WHERE EXISTS (SELECT 1 FROM price_bars p WHERE p.session_date = c.session_date) ORDER BY 1 DESC LIMIT 30")
        .map_err(err)?
        .iter()
        .filter_map(|r| r[0].clone())
        .collect();
    let session = date
        .filter(|d| sessions.iter().any(|s| s == d))
        .map(str::to_string)
        .or_else(|| sessions.first().cloned());
    let mut page = pages::ScreenerPage {
        tab,
        horizon,
        session: session.clone().unwrap_or_default(),
        sessions,
        days: Vec::new(),
        foreign_buy: Vec::new(),
        foreign_sell: Vec::new(),
        n_buy: 0,
        n_sell: 0,
        brokers: Default::default(),
        movers: Default::default(),
        setup: None,
    };
    if tab == "movers" {
        page.movers = pages::Movers {
            board: movers::valid_board(q("board").as_deref()),
            liquid: q("liquid").as_deref() == Some("1"),
            regular: q("reg").as_deref() == Some("1"),
            ..Default::default()
        };
    }
    let Some(session) = session else {
        return Ok(pages::screener(ctx, &page));
    };
    if tab == "setup" {
        page.days = vec![session.clone()];
        let filter = setupscreen::Filter::parse(
            q("status").as_deref(),
            q("state").as_deref(),
            q("trend").as_deref(),
            q("liquid").as_deref(),
            q("sort").as_deref(),
        );
        let loaded = cache::loaded(src, parse_date(&session)?)?;
        let rows = &loaded.rows;
        let changes: std::collections::BTreeMap<String, f64> = session_stocks(src, &session)?
            .into_iter()
            .filter_map(|s| s.change().map(|c| (s.ticker, c)))
            .collect();
        page.setup = Some(pages::SetupScreen {
            filter,
            n_all: rows.len(),
            counts: arm_counts(rows),
            rows: setupscreen::apply(rows, &filter, &changes)
                .into_iter()
                .map(|r| (r.clone(), changes.get(&r.ticker).copied()))
                .collect(),
        });
        return Ok(pages::screener(ctx, &page));
    }
    if tab == "movers" {
        page.days = vec![session.clone()];
        let stocks = session_stocks(src, &session)?;
        let m = &mut page.movers;
        m.n_stocks = stocks.len();
        m.rows = movers::rank(&stocks, m.board, m.liquid, m.regular, movers::LIMIT);
        m.leaders = movers::BOARDS
            .iter()
            .map(|b| movers::rank(&stocks, b.0, m.liquid, m.regular, movers::PREVIEW))
            .collect();
        return Ok(pages::screener(ctx, &page));
    }
    // the sessions the horizon covers: the session itself, or the WINDOW exchange sessions before it
    let mut days: Vec<String> = if horizon == "1d" {
        vec![session.clone()]
    } else {
        src.query(&format!("SELECT session_date::text FROM trading_calendar WHERE session_date < DATE '{session}' ORDER BY session_date DESC LIMIT {}", screener::WINDOW))
            .map_err(err)?
            .iter()
            .filter_map(|r| r[0].clone())
            .collect()
    };
    days.sort();
    page.days = days.clone();
    if days.is_empty() {
        return Ok(pages::screener(ctx, &page));
    }
    let list = date_list(&days);
    if tab == "brokers" {
        let foreign: Vec<String> = vg_core::cohort::brokers::FOREIGN_BROKERS
            .iter()
            .map(|c| format!("'{c}'"))
            .collect();
        let retail: Vec<String> = vg_core::cohort::brokers::RETAIL_BROKERS
            .iter()
            .map(|c| format!("'{c}'"))
            .collect();
        let mut nets: Vec<screener::BrokerNet> = Vec::new();
        for r in src
            .query(&format!(
                "SELECT ticker, count(DISTINCT session_date), coalesce(sum(buy_val - sell_val) FILTER (WHERE broker_code IN ({})), 0)::float8, \
coalesce(sum(buy_val - sell_val) FILTER (WHERE broker_code IN ({})), 0)::float8 FROM broker_flows_full WHERE session_date IN ({list}) GROUP BY ticker",
                foreign.join(","),
                retail.join(",")
            ))
            .map_err(err)?
        {
            let f = |i: usize| rows::f64_opt(&r[i]).map(|v| v.unwrap_or(0.0)).map_err(err);
            nets.push((rows::text(&r[0]).map_err(err)?, f(1)? as usize, f(2)?, f(3)?));
        }
        let n = days.len();
        page.brokers = [
            screener::rank(&nets, false, true, n, screener::LIMIT),
            screener::rank(&nets, false, false, n, screener::LIMIT),
            screener::rank(&nets, true, true, n, screener::LIMIT),
            screener::rank(&nets, true, false, n, screener::LIMIT),
        ];
        return Ok(pages::screener(ctx, &page));
    }
    // foreign flow: bars of the window days; the stock must have traded on the session itself (volume > 0) and have a bar on every window day
    let mut per: std::collections::BTreeMap<String, Vec<Option<screener::Bar>>> = std::collections::BTreeMap::new();
    let mut sess: std::collections::BTreeMap<String, (Option<f64>, Option<f64>, f64)> =
        std::collections::BTreeMap::new();
    for r in src
        .query(&format!(
            "SELECT ticker, session_date::text, volume::float8, value::float8, foreign_buy_vol::float8, foreign_sell_vol::float8, close::float8, prev::float8 FROM price_bars \
WHERE session_date IN ({list}, DATE '{session}')"
        ))
        .map_err(err)?
    {
        let t = rows::text(&r[0]).map_err(err)?;
        let d = rows::text(&r[1]).map_err(err)?;
        let o = |i: usize| rows::f64_opt(&r[i]).map_err(err);
        let bar = screener::Bar { volume: o(2)?, value: o(3)?, fbuy: o(4)?, fsell: o(5)? };
        if d == session {
            sess.insert(t.clone(), (o(6)?, o(7)?, bar.volume.unwrap_or(0.0)));
        }
        if let Some(i) = days.iter().position(|x| *x == d) {
            per.entry(t).or_insert_with(|| vec![None; days.len()])[i] = Some(bar);
        }
    }
    let mut wins = Vec::new();
    for (t, bars) in &per {
        let Some((close, prev, vol)) = sess.get(t) else {
            continue;
        };
        if *vol <= 0.0 {
            continue;
        }
        let Some(net) = screener::window_net(bars) else {
            continue;
        };
        let vals: Vec<f64> = bars
            .iter()
            .flatten()
            .filter_map(|b| b.value)
            .filter(|v| *v > 0.0)
            .collect();
        wins.push(screener::Win {
            ticker: t.clone(),
            net,
            val: vals.iter().sum(),
            n: vals.len(),
            close: *close,
            prev: *prev,
        });
    }
    let (b, sl, nb, ns) = screener::build(&wins, screener::LIMIT);
    page.foreign_buy = b;
    page.foreign_sell = sl;
    page.n_buy = nb;
    page.n_sell = ns;
    Ok(pages::screener(ctx, &page))
}

/// Every stock with a close on the session. `session` comes from the database's own session list.
fn session_stocks(src: &mut dyn Source, session: &str) -> Result<Vec<movers::Stock>, String> {
    let mut out = Vec::new();
    for r in src
        .query(&format!(
            "SELECT ticker, close::float8, prev::float8, volume::float8, value::float8, frequency::float8, nonreg_volume::float8, \
nonreg_value::float8, nonreg_frequency::float8, listed_shares::float8 FROM price_bars WHERE session_date = DATE '{session}' AND close IS NOT NULL"
        ))
        .map_err(err)?
    {
        let o = |i: usize| rows::f64_opt(&r[i]).map_err(err);
        out.push(movers::Stock {
            ticker: rows::text(&r[0]).map_err(err)?,
            close: o(1)?,
            prev: o(2)?,
            volume: o(3)?,
            value: o(4)?,
            freq: o(5)?,
            nonreg_volume: o(6)?,
            nonreg_value: o(7)?,
            nonreg_freq: o(8)?,
            listed_shares: o(9)?,
        });
    }
    Ok(out)
}

/// Rows per day of one source since `from`. Table and column come from this list only, never from the request.
fn source_table(key: &str) -> (&'static str, &'static str, &'static str) {
    match key {
        "price" => ("price_bars", "ticker", "count(*)"),
        "index" => ("index_bars", "index_code", "count(DISTINCT index_code)"),
        "broker" => ("broker_levels", "ticker", "count(DISTINCT ticker)"),
        _ => ("signal_components", "ticker", "count(*)"),
    }
}

fn day_counts(src: &mut dyn Source, sql: &str) -> Result<coverage::Counts, String> {
    let mut out = coverage::Counts::new();
    for r in src.query(sql).map_err(err)? {
        out.insert(
            rows::text(&r[0]).map_err(err)?,
            rows::f64_opt(&r[1]).map_err(err)?.unwrap_or(0.0) as usize,
        );
    }
    Ok(out)
}

fn codes_on(src: &mut dyn Source, key: &str, day: &str) -> Result<std::collections::BTreeSet<String>, String> {
    let (table, column, _) = source_table(key);
    let sql = format!("SELECT DISTINCT {column} FROM {table} WHERE session_date = DATE '{day}'");
    src.query(&sql)
        .map_err(err)?
        .iter()
        .map(|r| rows::text(&r[0]).map_err(err))
        .collect()
}

fn coverage_tab(src: &mut dyn Source, query: &str) -> Result<pages::Coverage, String> {
    let window = coverage::window(query_param(query, "days").as_deref());
    let sql = format!("SELECT session_date::text FROM trading_calendar ORDER BY session_date DESC LIMIT {window}");
    let mut days = Vec::new();
    for r in src.query(&sql).map_err(err)? {
        days.push(rows::text(&r[0]).map_err(err)?);
    }
    days.reverse();
    let from = days.first().cloned().unwrap_or_else(|| "2000-01-01".into());
    let liquid = day_counts(
        src,
        &format!(
            "SELECT session_date::text, count(*) FROM price_bars WHERE session_date >= DATE '{from}' AND value > {LIQUID_VALUE_IDR} \
GROUP BY session_date ORDER BY 1"
        ),
    )?;
    let mut sources = Vec::new();
    let mut all = Vec::new();
    for (key, _) in coverage::SOURCES {
        let (table, _, count) = source_table(key);
        let counts = day_counts(
            src,
            &format!("SELECT session_date::text, {count} FROM {table} WHERE session_date >= DATE '{from}' GROUP BY session_date ORDER BY 1"),
        )?;
        let expected = if key == "broker" {
            liquid.clone()
        } else {
            coverage::Counts::new()
        };
        sources.push(coverage::grid(&days, &counts, &expected));
        all.push(counts);
    }
    // only a known source and a day that is in the grid reach the query
    let asked = query_param(query, "source").and_then(|s| coverage::SOURCES.iter().position(|x| x.0 == s));
    let day = query_param(query, "date").and_then(|d| days.iter().position(|x| *x == d));
    let missing = match asked.zip(day) {
        None => None,
        Some((k, i)) => {
            let key = coverage::SOURCES[k].0;
            let reference = coverage::nearest_healthy(i, &days, &all[k], sources[k].baseline).cloned();
            let names = match &reference {
                Some(r) => coverage::missing(&codes_on(src, key, r)?, &codes_on(src, key, &days[i])?),
                None => Vec::new(),
            };
            Some((key, days[i].clone(), reference, names))
        }
    };
    Ok(pages::Coverage {
        window,
        days,
        sources,
        missing,
    })
}

/// The stage log and feed log, or `None` where this database does not have them (the local sandbox until `load-pipeline`).
fn pipeline_tab(src: &mut dyn Source) -> Result<Option<pipeline::Pipeline>, String> {
    let have = src
        .query(
            "SELECT (coalesce(has_table_privilege(to_regclass('public.run_log'), 'SELECT'), false) \
AND coalesce(has_table_privilege(to_regclass('public.feed_call_log'), 'SELECT'), false))::text",
        )
        .map_err(err)?;
    if have.first().and_then(|r| r[0].as_deref()) != Some("true") {
        return Ok(None);
    }
    let cell = |r: &Vec<Option<String>>, i: usize| r[i].clone().unwrap_or_default();
    let runs: Vec<pipeline::RunRow> = src
        .query(&format!(
            "SELECT batch_date::text, phase, status, coalesce(rows_affected, 0)::text FROM run_log WHERE batch_date IN \
(SELECT DISTINCT batch_date FROM run_log WHERE batch_date BETWEEN current_date - 14 AND current_date ORDER BY batch_date DESC LIMIT {}) \
ORDER BY run_id",
            pipeline::DATES
        ))
        .map_err(err)?
        .iter()
        .map(|r| pipeline::RunRow {
            date: cell(r, 0),
            phase: cell(r, 1),
            status: cell(r, 2),
            rows: cell(r, 3),
        })
        .collect();
    let feed = src
        .query(&format!(
            "SELECT day::text, sum(calls)::text, sum(failed)::text, count(DISTINCT command)::text FROM feed_call_log \
GROUP BY day ORDER BY day DESC LIMIT {}",
            pipeline::FEED_DAYS
        ))
        .map_err(err)?
        .iter()
        .map(|r| pipeline::FeedDay {
            day: cell(r, 0),
            calls: cell(r, 1),
            failed: cell(r, 2),
            commands: cell(r, 3),
        })
        .collect();
    Ok(Some(pipeline::build(&runs, feed)))
}

/// The stage 6 shadow compute (Rust against Python, one row per night), or `None` where this database has no readable `v2.shadow_runs`.
fn shadow_panel(src: &mut dyn Source) -> Result<Option<pages::Shadow>, String> {
    let have = src
        .query("SELECT coalesce(has_table_privilege(to_regclass('v2.shadow_runs'), 'SELECT'), false)::text")
        .map_err(err)?;
    if have.first().and_then(|r| r[0].as_deref()) != Some("true") {
        return Ok(None);
    }
    let cell = |r: &Vec<Option<String>>, i: usize| r[i].clone().unwrap_or_default();
    let days = src
        .query(
            "WITH l AS (SELECT DISTINCT ON (session_date) status FROM v2.shadow_runs WHERE status IN ('same','different') \
AND session_date >= DATE '2026-12-11' ORDER BY session_date, run_id DESC) \
SELECT count(*) FILTER (WHERE status = 'same')::text, count(*) FILTER (WHERE status = 'different')::text FROM l",
        )
        .map_err(err)?;
    let (same_days, different_days) = days
        .first()
        .map_or(("0".into(), "0".into()), |r| (cell(r, 0), cell(r, 1)));
    let rows = src
        .query(
            "SELECT session_date::text, status, tickers_rust::text, tickers_python::text, cells_different::text, tag_diffs::text, \
coalesce(to_char(finished_at AT TIME ZONE 'Asia/Jakarta', 'MM-DD HH24:MI'), '-') FROM v2.shadow_runs ORDER BY run_id DESC LIMIT 12",
        )
        .map_err(err)?
        .iter()
        .map(|r| (0..7).map(|i| cell(r, i)).collect())
        .collect();
    Ok(Some(pages::Shadow {
        same_days,
        different_days,
        rows,
    }))
}

fn system(src: &mut dyn Source, ctx: &Ctx, query: &str) -> Result<String, String> {
    if query_param(query, "tab").as_deref() == Some("pipeline") {
        return Ok(pages::system(
            ctx,
            &pages::System {
                coverage: None,
                pipeline: Some(pipeline_tab(src)?),
                latest_session: String::new(),
                counts: Vec::new(),
                runs: Vec::new(),
                shadow: None,
            },
        ));
    }
    if query_param(query, "tab").as_deref() == Some("coverage") {
        return Ok(pages::system(
            ctx,
            &pages::System {
                coverage: Some(coverage_tab(src, query)?),
                pipeline: None,
                latest_session: String::new(),
                counts: Vec::new(),
                runs: Vec::new(),
                shadow: None,
            },
        ));
    }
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
            coverage: None,
            pipeline: None,
            latest_session: latest,
            counts,
            runs,
            shadow: shadow_panel(src)?,
        },
    ))
}

fn eval(src: &mut dyn Source, ctx: &Ctx, tab: Option<&str>) -> Result<String, String> {
    let reg = std::fs::read_to_string(forward::REGISTRY).unwrap_or_default();
    let sql = "SELECT session_date::text, evidence, count(*), count(*) FILTER (WHERE arm_a), count(*) FILTER (WHERE arm_b), \
count(*) FILTER (WHERE arm_c) FROM v2.setup_snapshot GROUP BY session_date, evidence ORDER BY session_date DESC, evidence";
    let mut recorded = Vec::new();
    for r in src.query(sql).map_err(err)? {
        let n = |i: usize| -> Result<usize, String> { Ok(rows::f64_opt(&r[i]).map_err(err)?.unwrap_or(0.0) as usize) };
        recorded.push(evidence::Recorded {
            session: rows::text(&r[0]).map_err(err)?,
            evidence: rows::text(&r[1]).map_err(err)?,
            tickers: n(2)?,
            a: n(3)?,
            b: n(4)?,
            c: n(5)?,
        });
    }
    Ok(pages::eval(
        ctx,
        &pages::EvalPage {
            registry_approved: forward::registry_approved(&reg),
            recorded,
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
        let text = search::clean(&insider::decode(&query_param(query, "q").unwrap_or_default()));
        if valid_ticker(&text)
            && one(src, &format!("SELECT count(*) FROM tickers WHERE ticker = '{text}'")).is_ok_and(|n| n != "0")
        {
            return (302, format!("/stock/{text}"));
        }
        return if text.is_empty() {
            (302, "/".into())
        } else {
            (302, format!("/search?q={}", insider::encode(&text)))
        };
    }
    if path == "/help" {
        return (
            200,
            pages::help(&Ctx {
                banner: &banner(src),
                active: "",
            }),
        );
    }
    if path == "/search" {
        let q = search::clean(&insider::decode(&query_param(query, "q").unwrap_or_default()));
        let hits = if q.is_empty() {
            Ok(Vec::new())
        } else {
            search_hits(src, &q)
        };
        return match hits {
            Ok(h) => (
                200,
                pages::search(
                    &Ctx {
                        banner: &banner(src),
                        active: "",
                    },
                    &q,
                    &h,
                ),
            ),
            Err(e) => {
                eprintln!("vg-web: {path}: {e}");
                (
                    500,
                    pages::error_page(&Ctx {
                        banner: &banner(src),
                        active: "",
                    }),
                )
            }
        };
    }
    if path == "/health" {
        return (301, "/system".into());
    }
    if path == "/retail-flow" {
        return (301, "/brokers?tab=retail".into());
    }
    if path == "/today" {
        return (301, "/market".into());
    }
    for old in ["rotation", "indices", "calendar", "groups"] {
        if path.strip_prefix('/') == Some(old) {
            let tab = if old == "rotation" { "sectors" } else { old };
            return (301, format!("/market?tab={tab}"));
        }
    }
    if path == "/movers" {
        return (301, "/screener?tab=movers".into());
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
        "/screener" => screener_view(src, &ctx_for("screener"), date, query).map(Some),
        "/brokers" => brokers_view(src, &ctx_for("brokers"), date, query).map(Some),
        "/system" => system(src, &ctx_for("system"), query).map(Some),
        "/market" => market::view(src, &ctx_for("market"), query).map(Some),
        "/eval" => eval(src, &ctx_for("eval"), tab.as_deref()).map(Some),
        p if p.starts_with("/stock/") => {
            let t = &p["/stock/".len()..];
            if valid_ticker(t) {
                stock(src, &ctx_for(""), t, date, tab.as_deref(), query)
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
            } else if sql.contains("current_date") {
                one("2026-12-10")
            } else if sql.contains("GROUP BY session_date, evidence") {
                Ok(vec![["2026-12-09", "forward", "834", "23", "0", "0"]
                    .iter()
                    .map(|v| Some(v.to_string()))
                    .collect()])
            } else if sql.contains("GROUP BY session_date ORDER BY 1")
                || sql.contains("count(*) FILTER (WHERE close > prev)")
            {
                Ok(vec![])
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

    /// A database with `v2.shadow_runs`: the panel shows the count and rows; without the table (the local sandbox) it is absent.
    struct Shadow {
        present: bool,
    }

    impl Source for Shadow {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |v: &[&str]| vec![v.iter().map(|x| Some((*x).to_string())).collect::<Vec<_>>()];
            if sql.contains("to_regclass('v2.shadow_runs')") {
                Ok(row(&[if self.present { "true" } else { "false" }]))
            } else if sql.contains("FROM v2.shadow_runs ORDER BY run_id DESC") {
                Ok(row(&["2026-12-11", "same", "834", "834", "0", "0", "12-12 22:37"]))
            } else if sql.contains("FROM l") {
                Ok(row(&["1", "0"]))
            } else if sql.contains("current_date") {
                Ok(row(&["2026-12-12"]))
            } else if sql.contains("max(session_date)") {
                Ok(row(&["2026-12-11"]))
            } else if sql.contains("count(") {
                Ok(row(&["834"]))
            } else {
                Ok(vec![])
            }
        }
    }

    #[test]
    fn system_shows_the_shadow_compute_only_where_the_table_exists() {
        let (code, html) = route(&mut Shadow { present: true }, "/system");
        assert_eq!(code, 200, "{html}");
        assert!(html.contains("Shadow compute (stage 6)"), "{html}");
        assert!(html.contains("1 of 20"), "{html}");
        assert!(html.contains("12-12 22:37"));
        let (code, html) = route(&mut Shadow { present: false }, "/system");
        assert_eq!(code, 200);
        assert!(!html.contains("Shadow compute"));
        let (_, html) = get("/system");
        assert!(!html.contains("Shadow compute"), "the default fake has no such table");
    }

    /// A database with the two logs; the stage name carries markup to prove it is escaped.
    struct Logs {
        present: bool,
    }

    impl Source for Logs {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |c: &[&str]| c.iter().map(|v| Some(v.to_string())).collect::<Vec<_>>();
            if sql.contains("has_table_privilege") {
                Ok(vec![row(&[if self.present { "true" } else { "false" }])])
            } else if sql.contains("FROM run_log") {
                Ok(vec![
                    row(&["2026-12-10", "collect_<b>x</b>", "ok", "10"]),
                    row(&["2026-12-11", "collect_<b>x</b>", "error", "0"]),
                    row(&["2026-12-11", "flag_signals", "ok", "144398"]),
                    row(&["2026-12-11", "flag_signals", "ok", "144398"]),
                ])
            } else if sql.contains("FROM feed_call_log") {
                Ok(vec![row(&["2026-12-11", "1614", "0", "8"])])
            } else if sql.contains("current_database") {
                Ok(vec![row(&["vg_test"])])
            } else {
                Ok(vec![])
            }
        }
    }

    /// Form rows whose text is hostile: it must come out escaped, and a non-web PDF address must not become a link.
    struct Filings;

    impl Source for Filings {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |c: &[Option<&str>]| c.iter().map(|v| v.map(str::to_string)).collect::<Vec<_>>();
            if sql.contains("count(*) FROM disclosure_filings") {
                Ok(vec![row(&[Some("3")])])
            } else if sql.contains("current_date") {
                Ok(vec![row(&[Some("2026-12-10")])])
            } else if sql.contains("FROM disclosure_holdings h") {
                Ok(vec![
                    row(&[
                        Some("n1"),
                        Some("AAAA"),
                        Some("2026-12-09"),
                        Some("<script>x</script> Budi"),
                        Some("true"),
                        Some("Direksi"),
                        Some("false"),
                        Some("0.10"),
                        Some("0.11"),
                        Some("Pembelian"),
                        Some("buy"),
                        Some("1000"),
                        Some("50"),
                        Some("2026-12-08"),
                        Some("investasi"),
                        Some("javascript:alert(1)"),
                    ]),
                    row(&[
                        Some("n2"),
                        Some("BBBB"),
                        Some("2026-12-09"),
                        Some("Sari"),
                        Some("false"),
                        None,
                        Some("true"),
                        None,
                        None,
                        Some("Repo"),
                        Some("sell"),
                        Some("5"),
                        Some("9"),
                        Some("2026-12-08"),
                        Some("Repo transaction"),
                        Some("https://www.idx.co.id/a.pdf"),
                    ]),
                ])
            } else if sql.contains("current_database") {
                Ok(vec![row(&[Some("vg_test")])])
            } else {
                Ok(vec![])
            }
        }
    }

    #[test]
    fn insider_tab_escapes_and_links_only_web_addresses() {
        let (c, h) = route(&mut Filings, "/screener?tab=insider");
        assert_eq!(c, 200);
        assert!(h.contains("&lt;script&gt;x&lt;/script&gt; Budi") && !h.contains("<script>x"));
        assert!(!h.contains("javascript:alert"), "a non-web address is never linked");
        assert!(
            !h.contains("href=\"https://www.idx.co.id/a.pdf\""),
            "the repo row is hidden by default"
        );
        assert!(
            h.contains("1 not market buys or sells hidden")
                && h.contains("3 filings in the range have no parsed form row")
        );
        let (_, all) = route(&mut Filings, "/screener?tab=insider&market=0&name=SARI");
        assert!(all.contains("href=\"https://www.idx.co.id/a.pdf\"") && all.contains("not market:"));
        let (c, _) = route(
            &mut Filings,
            "/screener?tab=insider&from=bad&to=%ZZ&ticker=%27&action=x&page=-1",
        );
        assert_eq!(c, 200, "hostile parameters still give a page");
    }

    /// Prices with a tape: two minutes of flow and one large trade; `present` false = a database without the tape tables.
    struct Tape {
        inner: Prices,
        present: bool,
    }

    impl Source for Tape {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |c: &[&str]| c.iter().map(|v| Some(v.to_string())).collect::<Vec<_>>();
            if sql.contains("has_table_privilege") && sql.contains("trade_flow_1m") {
                Ok(vec![row(&[if self.present { "true" } else { "false" }])])
            } else if sql.contains("DISTINCT session_date::text FROM trade_flow_1m") {
                Ok(vec![row(&["2026-12-11"]), row(&["2026-12-10"])])
            } else if sql.contains("FROM trade_flow_1m") {
                Ok(vec![
                    row(&[
                        "540",
                        "3",
                        "5",
                        "300000000",
                        "700000000",
                        "400000000",
                        "100",
                        "101",
                        "99",
                        "100",
                    ]),
                    row(&[
                        "560",
                        "1",
                        "1",
                        "900000000",
                        "100000000",
                        "900000000",
                        "100",
                        "103",
                        "98",
                        "102",
                    ]),
                ])
            } else if sql.contains("count(*) FROM trade_tape") {
                Ok(vec![row(&["1"])])
            } else if sql.contains("FROM trade_tape") {
                Ok(vec![row(&["16:00:00", "S", "5900", "3617", "2134030000"])])
            } else {
                self.inner.query(sql)
            }
        }
    }

    #[test]
    fn stock_tape_tab_shows_flow_and_large_trades() {
        let mut s = Tape {
            inner: Prices,
            present: true,
        };
        let (c, h) = route(&mut s, "/stock/AVIA?tab=tape");
        assert_eq!(c, 200);
        assert!(h.contains("Large trades (at least Rp500 million), 2026-12-11"));
        assert!(h.contains("Sell-labelled") && h.contains("16:00:00") && h.contains("Rp2.1B"));
        assert!(h.contains("Rp1.2B"), "buy total 300M + 900M");
        assert!(h.contains("day=2026-12-10"), "other sessions are offered");
        let (c, h) = route(&mut s, "/stock/AVIA?tab=tape&day=1999-01-01");
        assert_eq!(c, 200, "an unknown session falls back to the newest");
        assert!(h.contains("<b>2026-12-11</b>"));
        let (c, h) = route(
            &mut Tape {
                inner: Prices,
                present: false,
            },
            "/stock/AVIA?tab=tape",
        );
        assert_eq!(c, 200);
        assert!(h.contains("has no trade tape"));
    }

    /// Prices with statements: one income statement whose account path carries markup; `present` false = no statements table.
    struct Fin {
        inner: Prices,
        present: bool,
    }

    impl Source for Fin {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |c: &[&str]| c.iter().map(|v| Some(v.to_string())).collect::<Vec<_>>();
            if sql.contains("has_table_privilege") && sql.contains("financial_statements") {
                Ok(vec![row(&[if self.present { "true" } else { "false" }])])
            } else if sql.contains("FROM financial_statements") {
                Ok(vec![
                    row(&[
                        "INCOME_STATEMENT",
                        "2026",
                        "3",
                        "Q3 2026",
                        r#"{"laba_rugi": 30.5e12, "pendapatan_usaha": 100e12, "<b>x</b>": {"y": 1}}"#,
                    ]),
                    row(&["INCOME_STATEMENT", "2026", "2", "Q2 2026", r#"{"laba_rugi": 10e9}"#]),
                    row(&["BALANCE_SHEET", "2026", "3", "Q3 2026", "not json"]),
                ])
            } else {
                self.inner.query(sql)
            }
        }
    }

    #[test]
    fn stock_financials_tab_shows_accounts_and_escapes() {
        let (c, h) = route(
            &mut Fin {
                inner: Prices,
                present: true,
            },
            "/stock/AVIA?tab=financials",
        );
        assert_eq!(c, 200);
        assert!(
            h.contains("Rp30.50T") && h.contains("Rp100.00T") && h.contains("Rp10.0B"),
            "values in rupiah words"
        );
        assert!(h.contains("Q3 2026") && h.contains("Q2 2026"));
        assert!(
            h.contains("&lt;b&gt;x&lt;/b&gt;") && !h.contains("<b>x</b>"),
            "account names are escaped"
        );
        assert!(
            !h.contains("Balance sheet, Q3"),
            "a statement that is not valid JSON is left out, not guessed"
        );
        let (c, h) = route(
            &mut Fin {
                inner: Prices,
                present: false,
            },
            "/stock/AVIA?tab=financials",
        );
        assert_eq!(c, 200);
        assert!(h.contains("has no financial statements"));
    }

    #[test]
    fn pipeline_tab_shows_stages_feed_and_escapes() {
        let (c, h) = route(&mut Logs { present: true }, "/system?tab=pipeline");
        assert_eq!(c, 200);
        assert!(h.contains("collect_&lt;b&gt;x&lt;/b&gt;") && !h.contains("collect_<b>"));
        assert!(h.contains("<span class=\"dn\">ERROR</span>"), "a failed stage is red");
        assert!(h.contains("ok 144398 x2"), "log lines are counted");
        assert!(h.contains("1614") && h.contains("Feed calls per day"));
    }

    #[test]
    fn pipeline_tab_without_the_logs_says_so() {
        let (c, h) = route(&mut Logs { present: false }, "/system?tab=pipeline");
        assert_eq!(c, 200);
        assert!(h.contains("no stage log"));
        let (c, _) = get("/system?tab=pipeline");
        assert_eq!(c, 200, "a database that answers nothing still gives a page");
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
            "/eval?tab=patterns",
            "/system?tab=coverage",
            "/system?tab=pipeline",
            "/screener?tab=insider",
            "/system?tab=coverage&days=30&date=2026-12-09&source=price",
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
        assert_eq!(get("/movers"), (301, "/screener?tab=movers".into()));
        assert_eq!(get("/today"), (301, "/market".into()));
        assert_eq!(get("/rotation"), (301, "/market?tab=sectors".into()));
        assert_eq!(get("/groups"), (301, "/market?tab=groups".into()));
        assert_eq!(get("/retail-flow"), (301, "/brokers?tab=retail".into()));
    }

    #[test]
    fn search_box_goes_to_a_stock_or_to_the_search_page() {
        assert_eq!(get("/go?q=avia"), (302, "/stock/AVIA".into()));
        assert_eq!(get("/go?q=%20bbca"), (302, "/stock/BBCA".into()));
        let go = |u: &str| route(&mut Names, u);
        assert_eq!(
            go("/go?q=%3Cscript%3E"),
            (302, "/search?q=SCRIPT".into()),
            "hostile text is reduced, never echoed raw"
        );
        assert_eq!(go("/go?q=A;DROP"), (302, "/search?q=ADROP".into()));
        assert_eq!(go("/go?q=bank+central"), (302, "/search?q=BANK%20CENTRAL".into()));
        assert_eq!(go("/go?q=%27%22%25"), (302, "/".into()), "nothing usable left is home");
        assert_eq!(get("/go"), (302, "/".into()));
    }

    /// Answers every count with 0 (no such ticker) and the search statement with two stocks, one name carrying markup.
    struct Names;

    impl Source for Names {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let row = |c: &[Option<&str>]| c.iter().map(|v| v.map(str::to_string)).collect::<Vec<_>>();
            if sql.contains("FROM tickers WHERE ticker") {
                Ok(vec![row(&[Some("0")])])
            } else if sql.contains("FROM tickers t") {
                assert!(!sql.contains(['\\', ';', '"']), "{sql}");
                Ok(vec![
                    row(&[
                        Some("BBCA"),
                        Some("Bank Central <b>Asia</b>"),
                        Some("5900"),
                        Some("6025"),
                    ]),
                    row(&[Some("BBRI"), None, None, None]),
                ])
            } else if sql.contains("current_database") {
                Ok(vec![row(&[Some("vg_test")])])
            } else {
                Ok(vec![])
            }
        }
    }

    #[test]
    fn unknown_code_goes_to_search_and_search_escapes() {
        assert_eq!(route(&mut Names, "/go?q=BANK"), (302, "/search?q=BANK".into()));
        let (c, h) = route(&mut Names, "/search?q=bank");
        assert_eq!(c, 200);
        assert!(h.contains("2 stocks match") && h.contains("href=\"/stock/BBCA\""));
        assert!(h.contains("Bank Central &lt;b&gt;Asia&lt;/b&gt;") && !h.contains("<b>Asia"));
        let (c, _) = route(&mut Names, "/search?q=%27%3B--%25");
        assert_eq!(c, 200, "an injection attempt is reduced to harmless text");
        let (c, h) = route(&mut Names, "/search");
        assert_eq!(c, 200);
        assert!(h.contains("Type a stock code"));
    }

    #[test]
    fn help_page_defines_the_terms_the_pages_use() {
        let (c, h) = get("/help");
        assert_eq!(c, 200);
        for t in [
            "bpi3",
            "overlap3",
            "ACCUMULATING",
            "PRIME",
            "Not tested",
            "1R",
            "Sealed period",
            "Tape",
        ] {
            assert!(h.contains(t), "{t}");
        }
        assert!(h.contains("Help and glossary"));
    }

    #[test]
    fn eval_page_has_no_returns() {
        let (_, h) = get("/eval");
        assert!(h.contains("Returns withheld"));
        for u in ["/eval", "/eval?tab=sealed", "/eval?tab=patterns"] {
            assert!(!crate::ui::visible(&get(u).1).contains('%'), "{u}");
        }
    }

    /// One ticker with 300 traded sessions of rising prices and no stored flow.
    struct Prices;

    impl Source for Prices {
        fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
            let day = |i: usize| format!("{}-{:02}-{:02}", 2025 + i / 336, 1 + i / 28 % 12, 1 + i % 28);
            let limit = sql.rsplit("LIMIT ").next().and_then(|v| v.trim().parse::<usize>().ok());
            if sql.contains("has_table_privilege") {
                Ok(vec![vec![Some("false".into())]])
            } else if sql.contains("DISTINCT ON (broker_code)") {
                Ok(vec![vec![Some("BK".into()), Some("MORGAN".into())]])
            } else if sql.contains("FROM trading_calendar") && !sql.contains("signal_components") {
                Ok((0..300)
                    .rev()
                    .take(limit.unwrap_or(300))
                    .map(|i| vec![Some(day(i))])
                    .collect())
            } else if sql.contains("FROM price_bars") && sql.contains("tradable_shares") {
                Ok((0..300)
                    .map(|i| {
                        let c = 100 + i;
                        let cells = [
                            c,
                            c - 1,
                            c + 2,
                            c - 2,
                            1_000,
                            1_000_000,
                            0,
                            0,
                            0,
                            10,
                            0,
                            0,
                            1_000,
                            1_000,
                            0,
                        ];
                        [Some("AVIA".to_string()), Some(day(i))]
                            .into_iter()
                            .chain(cells.iter().map(|v| Some(v.to_string())))
                            .collect()
                    })
                    .collect())
            } else if sql.contains("count(") {
                Ok(vec![vec![Some("1".into())]])
            } else if sql.contains("current_database") {
                Ok(vec![vec![Some("vg_test".into())]])
            } else {
                Ok(vec![])
            }
        }
    }

    #[test]
    fn stock_chart_and_flow_history_follow_the_window() {
        let get = |u: &str| route(&mut Prices, u);
        let last = "2025-11-20";
        let (c, h) = get(&format!("/stock/AVIA?date={last}"));
        assert_eq!(c, 200, "{h}");
        assert!(h.contains("120 traded sessions"), "{h}");
        assert_eq!(h.matches("<polyline").count(), 3, "close, EMA20 and EMA50 all drawn");
        assert!(get(&format!("/stock/AVIA?date={last}&n=60"))
            .1
            .contains("60 traded sessions"));
        assert!(get(&format!("/stock/AVIA?date={last}&n=7"))
            .1
            .contains("120 traded sessions"));
        let (_, flow) = get(&format!("/stock/AVIA?date={last}&tab=flow&n=60"));
        assert!(flow.contains("Of the last 60 sessions"), "{flow}");
        assert!(flow.contains("UNKNOWN 60"), "{flow}");
        assert!(!flow.contains("<polyline"), "no price chart on the flow tab");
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
