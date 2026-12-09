//! KSEI month-end ownership: the shares of foreign, local institutions and local individuals, and their 3-month change
//! (`_ksei_shares`, `_ksei_metrics`, `ksei2_from_rows` in Python). Which month-end rows are usable on a session
//! (availability, 4 newest) is chosen by the query in `vg-db`; these functions take the rows as given, newest first.

use crate::components::Trend;
use crate::params::{KSEI_TREND_BAND, SCRIPLESS_JUMP};

/// The 18-way `detail` jsonb reduced to what is used. The database layer builds it only when `local.TOTAL`,
/// `foreign.TOTAL` are present and numeric; `local_id` is 0 when `local.ID` is absent. Anything else is `None`
/// (Python falls back to the three aggregate columns on any KeyError, TypeError or ValueError).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KseiDetail {
    pub local_total: f64,
    pub foreign_total: f64,
    pub local_id: f64,
}

/// One `ownership_monthly` row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KseiRow {
    pub detail: Option<KseiDetail>,
    pub local_individual: Option<f64>,
    pub local_institution: Option<f64>,
    pub foreign_total: Option<f64>,
    /// `detail->>'scripless_pct'`.
    pub scripless_pct: Option<f64>,
}

/// Shares of the scripless base: foreign, local institution, local individual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KseiShares {
    pub foreign: f64,
    pub inst: f64,
    pub indiv: f64,
}

/// `None` when the base is not positive.
pub fn ksei_shares(row: &KseiRow) -> Option<KseiShares> {
    let (loc_tot, fgn_tot, indiv) = match row.detail {
        Some(d) => (d.local_total, d.foreign_total, d.local_id),
        None => {
            let li = row.local_individual.unwrap_or(0.0);
            let lin = row.local_institution.unwrap_or(0.0);
            (lin + li, row.foreign_total.unwrap_or(0.0), li)
        }
    };
    let base = loc_tot + fgn_tot;
    if base <= 0.0 {
        return None;
    }
    Some(KseiShares {
        foreign: fgn_tot / base,
        inst: (loc_tot - indiv) / base,
        indiv: indiv / base,
    })
}

fn band(d: f64) -> Trend {
    if d > KSEI_TREND_BAND {
        Trend::Up
    } else if d < -KSEI_TREND_BAND {
        Trend::Down
    } else {
        Trend::Flat
    }
}

/// v1 result. Everything is `None` / `NoData` when it cannot be measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KseiSnap {
    pub foreign_pct: Option<f64>,
    pub inst_pct: Option<f64>,
    pub indiv_pct: Option<f64>,
    pub foreign_d3m: Option<f64>,
    pub inst_d3m: Option<f64>,
    pub indiv_d3m: Option<f64>,
    pub foreign_trend: Trend,
    pub retail_trend: Trend,
}

/// `_ksei_metrics`: `rows` are the newest month-ends first (at most 4).
pub fn ksei_metrics(rows: &[KseiRow]) -> KseiSnap {
    if rows.len() < 3 {
        return KseiSnap::default();
    }
    let (Some(now), Some(then)) = (ksei_shares(&rows[0]), ksei_shares(&rows[3.min(rows.len() - 1)])) else {
        return KseiSnap::default();
    };
    let (fd, id, dd) = (now.foreign - then.foreign, now.inst - then.inst, now.indiv - then.indiv);
    KseiSnap {
        foreign_pct: Some(now.foreign),
        inst_pct: Some(now.inst),
        indiv_pct: Some(now.indiv),
        foreign_d3m: Some(fd),
        inst_d3m: Some(id),
        indiv_d3m: Some(dd),
        foreign_trend: band(fd),
        retail_trend: band(dd),
    }
}

/// KSEI2: the foreign trend and the local institution and individual 3-month deltas, from rows that were available
/// at the time, never across a month pair where the scripless share moved by `SCRIPLESS_JUMP` or more.
pub fn ksei2_from_rows(rows: &[KseiRow]) -> (Trend, Option<f64>, Option<f64>) {
    const NONE: (Trend, Option<f64>, Option<f64>) = (Trend::NoData, None, None);
    if rows.len() < 3 {
        return NONE;
    }
    let used = &rows[..4.min(rows.len())];
    let sps: Vec<f64> = used.iter().filter_map(|r| r.scripless_pct).collect();
    if !sps.is_empty() {
        let max = sps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let min = sps.iter().copied().fold(f64::INFINITY, f64::min);
        if max - min >= SCRIPLESS_JUMP {
            return NONE;
        }
    }
    let (Some(now), Some(then)) = (ksei_shares(&used[0]), ksei_shares(&used[used.len() - 1])) else {
        return NONE;
    };
    (
        band(now.foreign - then.foreign),
        Some(now.inst - then.inst),
        Some(now.indiv - then.indiv),
    )
}
