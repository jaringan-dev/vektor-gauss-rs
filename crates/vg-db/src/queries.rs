//! The SQL, one function per query. Dates are typed (`Date`), never free text, so building literals is safe.
//! Each statement mirrors a query of Python's `vg/engine/__init__.py` or `scoring.py` (named in its doc line).
//! Columns come back as text; numbers are cast to `float8`, as Python's `float(...)` does.

use vg_core::Date;

/// `session_date IN (...)` over the window, as Python's `= ANY(cal)`.
fn in_cal(column: &str, cal: &[Date]) -> String {
    let list: Vec<String> = cal.iter().map(|d| lit(*d)).collect();
    format!("{column} IN ({})", list.join(", "))
}

fn lit(d: Date) -> String {
    format!("DATE '{:04}-{:02}-{:02}'", d.year, d.month, d.day)
}

/// `_calendar`: the newest `n` trading days up to the session, newest first.
pub fn calendar(session: Date, n: usize) -> String {
    format!(
        "SELECT session_date::text FROM trading_calendar WHERE session_date <= {} ORDER BY session_date DESC LIMIT {n}",
        lit(session)
    )
}

/// `_bars` for every ticker at once: ticker, date, then the 15 bar columns.
pub fn bars(cal: &[Date]) -> String {
    format!(
        "SELECT ticker, session_date::text, close::float8, prev::float8, high::float8, low::float8, volume::float8, value::float8, \
         foreign_buy_vol::float8, foreign_sell_vol::float8, nonreg_value::float8, frequency::float8, bid_volume::float8, \
         offer_volume::float8, tradable_shares::float8, listed_shares::float8, source_tier::int \
         FROM price_bars WHERE {}",
        in_cal("session_date", cal)
    )
}

/// `_ihsg_series`.
pub fn ihsg(cal: &[Date]) -> String {
    format!(
        "SELECT session_date::text, close::float8 FROM index_bars WHERE index_code = 'COMPOSITE' AND {} AND close IS NOT NULL",
        in_cal("session_date", cal)
    )
}

/// `_share_changes`: tickers with any `share_count_change` in (lo, hi].
pub fn share_changes(lo: Date, hi: Date) -> String {
    format!(
        "SELECT DISTINCT ticker FROM corp_actions WHERE type = 'share_count_change' AND ex_date > {} AND ex_date <= {}",
        lit(lo),
        lit(hi)
    )
}

const OWN_COLS: &str = "ticker, month_end::text, detail::text, local_individual::float8, local_institution::float8, foreign_total::float8, (detail->>'scripless_pct')::float8";

/// `_ksei_metrics` (v1): the four newest month-ends up to the session, per ticker.
pub fn ownership_v1(session: Date) -> String {
    format!(
        "SELECT {OWN_COLS} FROM (SELECT *, row_number() OVER (PARTITION BY ticker ORDER BY month_end DESC) AS rn \
         FROM ownership_monthly WHERE month_end <= {}) x WHERE rn <= 4 ORDER BY ticker, month_end DESC",
        lit(session)
    )
}

/// `_ksei_metrics2`: the same, but only month-ends that were available on the session (stored before 08:00 WIB of the
/// next day, or at least 7 days after the month end).
pub fn ownership_v2(session: Date) -> String {
    let s = lit(session);
    format!(
        "SELECT {OWN_COLS} FROM (SELECT *, row_number() OVER (PARTITION BY ticker ORDER BY month_end DESC) AS rn \
         FROM ownership_monthly WHERE month_end <= {s} AND (month_end + 7 <= {s} \
         OR fetched_at <= (({s} + 1)::timestamp + interval '8 hours') AT TIME ZONE 'Asia/Jakarta')) x \
         WHERE rn <= 4 ORDER BY ticker, month_end DESC"
    )
}

/// `_free_float` for every ticker at once: the real free float usable on the session, or no row. The newest report
/// that was public by 08:00 WIB of the next day, consistent and at most 75 days old; unusable (no row) if it is not
/// positive or an IDX reference-price reset on a tier-0 bar came after its month end.
pub fn free_float(session: Date) -> String {
    let s = lit(session);
    format!(
        "WITH c AS (SELECT DISTINCT ON (ticker) ticker, month_end, free_float_shares FROM free_float_monthly \
           WHERE consistent AND month_end < {s} AND month_end >= {s} - 75 \
             AND first_announced_at <= ({s} + 1)::timestamp + interval '8 hours' \
           ORDER BY ticker, month_end DESC) \
         SELECT c.ticker, c.free_float_shares::float8 FROM c WHERE c.free_float_shares > 0 AND NOT EXISTS ( \
           SELECT 1 FROM (SELECT session_date, prev, source_tier, lag(close) OVER (ORDER BY session_date) AS pc \
                          FROM price_bars p WHERE p.ticker = c.ticker AND p.session_date > c.month_end - 10 AND p.session_date <= {s}) x \
           WHERE x.session_date > c.month_end AND x.source_tier = 0 AND x.pc > 0 AND x.prev > 0 \
             AND abs(x.prev / x.pc - 1) > {})",
        vg_core::params::REF_JUMP
    )
}

/// `_disclosure_counts`: filings from `lo5` and from `lo20` up to the session, per ticker (5-day count, 20-day count).
pub fn disclosure_counts(lo5: Date, lo20: Date, session: Date) -> String {
    format!(
        "SELECT ticker, count(*) FILTER (WHERE filed_date >= {})::int, count(*)::int FROM disclosure_filings \
         WHERE filed_date >= {} AND filed_date <= {} GROUP BY ticker",
        lit(lo5),
        lit(lo20),
        lit(session)
    )
}

/// `_disclosure_direction` and `_disclosure_direction2`: the filing rows of the session.
pub fn filings(session: Date) -> String {
    format!(
        "SELECT ticker, is_insider::text, direction, shares_before::float8, shares_after::float8, purpose, transaction_type \
         FROM disclosure_holdings WHERE filed_date = {}",
        lit(session)
    )
}

/// `_broker_metrics`: per ticker and session, the sum of `net_val` of side-flag `F` houses (0 when none).
pub fn foreign_by_date(cal: &[Date]) -> String {
    format!(
        "SELECT ticker, session_date::text, COALESCE(SUM(net_val) FILTER (WHERE side_flag = 'F'), 0)::float8 \
         FROM broker_flows WHERE {} GROUP BY ticker, session_date",
        in_cal("session_date", cal)
    )
}

/// `_broker_metrics` and scoring: the broker rows of the session, every board (`_broker_metrics` takes them all,
/// scoring only `board = 'ALL'`, so the board is returned).
pub fn broker_flows(session: Date) -> String {
    format!(
        "SELECT ticker, broker_code, side_flag, net_val::float8, buy_val::float8, buy_freq::float8, sell_val::float8, board \
         FROM broker_flows WHERE session_date = {}",
        lit(session)
    )
}

pub fn broker_levels(session: Date) -> String {
    format!(
        "SELECT ticker, side, broker_code, val::float8 FROM broker_levels WHERE session_date = {}",
        lit(session)
    )
}

/// Inventory of every house over the window; `_broker_metrics` reads it for the dominant buyer only.
pub fn broker_inventory(cal: &[Date]) -> String {
    format!(
        "SELECT ticker, broker_code, session_date::text, cum_net_val::float8 FROM broker_inventory \
         WHERE {} AND cum_net_val IS NOT NULL ORDER BY ticker, broker_code, session_date",
        in_cal("session_date", cal)
    )
}

/// `score_ticker`: running-trade price levels of the session (harvested on demand, often empty).
pub fn done_by_price(session: Date) -> String {
    format!(
        "SELECT ticker, board, qty::float8, buy_aggressor_qty::float8, sell_aggressor_qty::float8 \
         FROM done_by_price WHERE session_date = {}",
        lit(session)
    )
}
