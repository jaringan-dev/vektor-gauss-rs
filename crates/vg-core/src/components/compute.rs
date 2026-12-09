use std::collections::BTreeMap;

use super::model::Components;
use crate::contracts::market::truthy;
use crate::contracts::{Bar, Date};
use crate::params::{MIN_FREQ_FOR_TICKET, NONREG_HIGH, REF_JUMP};

/// Price-derived components of the last session in `cal` (oldest first, at most 26 trading days).
///
/// `None` when the ticker did not trade on that day. `share_change_in_window` is the caller's finding that the share
/// count changed inside the window. Port of `_components`.
pub fn compute_components(
    ticker: &str,
    cal: &[Date],
    bars: &BTreeMap<Date, Bar>,
    ihsg: &BTreeMap<Date, f64>,
    share_change_in_window: bool,
) -> Option<Components> {
    let d0 = *cal.last()?;
    let b0 = bars.get(&d0)?;
    let vol0 = truthy(b0.volume)?;

    let mut c = Components {
        ticker: ticker.to_string(),
        close: b0.close,
        ..Components::default()
    };
    c.nff_d0 = Some(b0.nff_idr());
    c.day_value = truthy(b0.value);
    if share_change_in_window {
        c.data_flags.push("SHARE_COUNT_CHANGE");
    }

    let back = |k: usize| -> Option<&Bar> {
        if cal.len() > k {
            bars.get(&cal[cal.len() - 1 - k])
        } else {
            None
        }
    };
    let wsum = |a: usize, z: usize| -> Option<f64> {
        let mut total = 0.0;
        for k in a..=z {
            total += back(k)?.nff_idr();
        }
        Some(total)
    };
    c.nff_w1 = wsum(1, 5);
    c.nff_w2 = wsum(6, 10);
    c.nff_w3 = wsum(11, 15);
    c.nff_w4 = wsum(16, 20);

    let last10: Option<Vec<&Bar>> = (0..10).map(back).collect();
    if let Some(l) = last10 {
        c.foreign_consistency_10d = Some(l.iter().filter(|g| g.foreign_net_shares() > 0.0).count() as i32);
    }

    let vols: Vec<f64> = (1..=20)
        .filter_map(|k| back(k).and_then(|g| truthy(g.volume)))
        .collect();
    if vols.len() >= 10 {
        c.vol_surge = Some(vol0 / (vols.iter().sum::<f64>() / vols.len() as f64));
    }

    // ATR(14) over the last 14 traded days; no-trade sessions are skipped (window reaches back up to 28 sessions).
    let mut trs: Vec<f64> = Vec::new();
    for k in 0..28 {
        let Some(bk) = back(k) else { break };
        let (Some(high), Some(low)) = (bk.high, bk.low) else {
            break;
        };
        if truthy(bk.volume).is_none() {
            continue;
        }
        // Python: `next.close or bk.prev or bk.close` (0 counts as missing, the last operand is kept as is).
        let pc = truthy(back(k + 1).and_then(|n| n.close))
            .or(truthy(bk.prev))
            .or(bk.close);
        let Some(pc) = pc else { break };
        trs.push((high - low).max((high - pc).abs()).max((low - pc).abs()));
        if trs.len() == 14 {
            break;
        }
    }
    if trs.len() >= 10 && !c.data_flags.contains(&"SHARE_COUNT_CHANGE") {
        c.atr14 = Some(trs.iter().sum::<f64>() / trs.len() as f64);
    }

    if let (Some(value), Some(nonreg)) = (truthy(b0.value), b0.nonreg_value) {
        let ratio = nonreg / value;
        c.nonreg_ratio = Some(ratio);
        if ratio > NONREG_HIGH {
            c.data_flags.push("CROSSING-TINGGI");
        }
    }

    // Reference-price resets (tier 0 only) rescale the old close, the rule of `outcomes2.day_factor`.
    let ref_factor = |k: usize| -> f64 {
        let seq: Vec<&Bar> = cal[cal.len() - 1 - k..].iter().filter_map(|d| bars.get(d)).collect();
        let mut f = 1.0;
        for w in seq.windows(2) {
            let (pb, b) = (w[0], w[1]);
            if let (0, Some(prev), Some(pclose)) = (b.source_tier, truthy(b.prev), truthy(pb.close)) {
                if prev > 0.0 && pclose > 0.0 && (prev / pclose - 1.0).abs() > REF_JUMP {
                    f *= prev / pclose;
                }
            }
        }
        f
    };
    let adj_ret = |k: usize| -> Option<f64> {
        let bk = back(k)?;
        let (ck, c0) = (truthy(bk.close)?, truthy(b0.close)?);
        Some(c0 / (ck * ref_factor(k)) - 1.0)
    };
    let ihsg_ret = |k: usize| -> Option<f64> {
        if cal.len() <= k {
            return None;
        }
        let dk = cal[cal.len() - 1 - k];
        let (a, b) = (ihsg.get(&dk).copied()?, ihsg.get(&d0).copied()?);
        if a == 0.0 {
            return None;
        }
        Some(b / a - 1.0)
    };

    c.price_chg_5d = adj_ret(5);
    let rs = |k: usize| Some(adj_ret(k)? - ihsg_ret(k)?);
    c.rs_ihsg_5d = rs(5);
    c.rs_ihsg_10d = rs(10);
    c.rs_ihsg_20d = rs(20);

    c.avg_ticket = b0.avg_ticket();
    if b0.frequency.is_some_and(|f| f >= MIN_FREQ_FOR_TICKET) {
        let hist: Vec<f64> = (1..=20)
            .filter_map(&back)
            .filter(|bk| bk.frequency.is_some_and(|f| f >= MIN_FREQ_FOR_TICKET))
            .filter_map(|bk| bk.avg_ticket())
            .collect();
        if let (true, Some(today)) = (hist.len() >= 10, c.avg_ticket) {
            let n = hist.len() as f64;
            let mean = hist.iter().sum::<f64>() / n;
            let sd = (hist.iter().map(|t| (t - mean).powi(2)).sum::<f64>() / n).sqrt();
            if sd > 0.0 {
                c.avg_ticket_z = Some((today - mean) / sd);
            }
        }
    }

    if let (Some(bid), Some(offer)) = (b0.bid_volume, b0.offer_volume) {
        if bid + offer > 0.0 {
            c.bid_offer_imb = Some((bid - offer) / (bid + offer));
        }
    }

    if let (Some(t), Some(l)) = (truthy(b0.tradable_shares), truthy(b0.listed_shares)) {
        if l > 0.0 {
            c.float_ratio = Some(t / l);
        }
    }

    let five: Option<Vec<&Bar>> = (0..5).map(back).collect();
    if let Some(f) = five {
        let net: f64 = f.iter().map(|g| g.foreign_net_shares()).sum();
        c.foreign_net_shares_5d = Some(net);
        if let Some(t) = b0.tradable_shares.filter(|t| *t > 0.0) {
            c.foreign_float_5d = Some(net / t);
        }
    }
    Some(c)
}
