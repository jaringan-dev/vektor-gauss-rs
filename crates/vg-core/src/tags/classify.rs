use crate::anomaly::is_wash;
use crate::components::{Components, Trend};
use crate::params::*;

#[derive(PartialEq, Clone, Copy)]
enum Dir {
    Up,
    Down,
    Flat,
}

/// Tags that fired. Also sets `c.quadrant` and may add to `c.data_flags`, in the order Python does.
pub fn classify(c: &mut Components) -> Vec<&'static str> {
    let mut tags: Vec<&'static str> = Vec::new();

    // Signals that need no price direction come first, so they fire even with fewer than 5 price bars.
    if c.ksei_inst_d3m.is_some_and(|v| v > KSEI_TREND_BAND) {
        tags.push("KSEI-INST-AKUM");
    }
    if c.ksei_indiv_d3m.is_some_and(|v| v < -KSEI_TREND_BAND) {
        tags.push("KSEI-RITEL-EXIT");
    }
    if c.ksei2_inst_d3m.is_some_and(|v| v > KSEI_TREND_BAND) {
        tags.push("KSEI2-INST-AKUM");
    }
    if c.ksei2_indiv_d3m.is_some_and(|v| v < -KSEI_TREND_BAND) {
        tags.push("KSEI2-RITEL-EXIT");
    }
    if c.foreign_float_5d.is_some_and(|v| v > FLOAT_ACCUM_BAND) {
        tags.push("FLOAT-ASING-PADAT");
    }
    if c.foreign_float2_5d.is_some_and(|v| v > FLOAT_ACCUM_BAND) {
        tags.push("FLOAT2-ASING-PADAT");
    }

    let d5 = c.disclosure_5d.unwrap_or(0);
    if d5 >= DISCLOSURE_MIN_5D {
        // Python: `(disclosure_20d or disclosure_5d) / 4.0`, so 0 or missing falls back to the 5d count.
        let base = c.disclosure_20d.filter(|v| *v != 0).unwrap_or(d5);
        if d5 as f64 >= DISCLOSURE_SURGE_MULT * (base as f64 / 4.0) {
            tags.push("LAPOR-KEPEMILIKAN-RAMAI");
        }
    }

    for (on, tag) in [
        (c.insider_akum, "INSIDER-AKUM"),
        (c.insider_dist, "INSIDER-DIST"),
        (c.substantial_akum, "SUBSTANTIAL-AKUM"),
        (c.substantial_dist, "SUBSTANTIAL-DIST"),
        (c.insider2_akum, "INSIDER2-AKUM"),
        (c.insider2_dist, "INSIDER2-DIST"),
        (c.substantial2_akum, "SUBSTANTIAL2-AKUM"),
        (c.substantial2_dist, "SUBSTANTIAL2-DIST"),
    ] {
        if on {
            tags.push(tag);
        }
    }

    if is_wash(c.bpi3, c.bpi_overlap3) {
        tags.push("AKUM-NETRAL-WASH");
    }

    let (Some(chg), Some(w1)) = (c.price_chg_5d, c.nff_w1) else {
        return tags;
    };

    let dir = if chg > PRICE_FLAT_BAND {
        Dir::Up
    } else if chg < -PRICE_FLAT_BAND {
        Dir::Down
    } else {
        Dir::Flat
    };
    c.quadrant = Some(match (dir, w1.partial_cmp(&0.0)) {
        (Dir::Up, Some(std::cmp::Ordering::Greater)) => "MARKUP",
        (Dir::Up, Some(std::cmp::Ordering::Less)) => "DISTRIBUSI",
        (Dir::Flat | Dir::Down, Some(std::cmp::Ordering::Greater)) => "AKUMULASI",
        (Dir::Flat | Dir::Down, Some(std::cmp::Ordering::Less)) => "MARKDOWN",
        _ => "NETRAL",
    });
    let weak = dir != Dir::Up;

    let cons = c.foreign_consistency_10d;
    if weak && w1 > 0.0 && c.nff_w2.unwrap_or(0.0) > 0.0 && cons.is_some_and(|n| n >= CONSISTENCY_ACC) {
        tags.push("AKUM-ASING");
    }
    if dir == Dir::Up && w1 < 0.0 && cons.is_some_and(|n| n <= CONSISTENCY_DIST) {
        tags.push("DISTRIBUSI-ASING");
    }
    if dir == Dir::Up && w1 > 0.0 {
        tags.push("MARKUP");
    }
    if dir == Dir::Down && w1 < 0.0 {
        tags.push("MARKDOWN");
    }

    let akum = tags.contains(&"AKUM-ASING");
    let dist = tags.contains(&"DISTRIBUSI-ASING");
    // KSEI monthly cross-validation (v1, then v2).
    if akum {
        match c.ksei_foreign_trend_3m {
            Trend::Down => {
                tags.push("KSEI-DIVERGEN");
                c.data_flags.push("KSEI-DIVERGEN");
            }
            Trend::Up => tags.push("KSEI-KONFIRM"),
            _ => {}
        }
    }
    if dist {
        match c.ksei_foreign_trend_3m {
            Trend::Up => {
                tags.push("KSEI-DIVERGEN");
                c.data_flags.push("KSEI-DIVERGEN");
            }
            Trend::Down => tags.push("KSEI-KONFIRM"),
            _ => {}
        }
    }
    if akum {
        match c.ksei2_foreign_trend {
            Trend::Down => tags.push("KSEI2-DIVERGEN"),
            Trend::Up => tags.push("KSEI2-KONFIRM"),
            _ => {}
        }
    }
    if dist {
        match c.ksei2_foreign_trend {
            Trend::Up => tags.push("KSEI2-DIVERGEN"),
            Trend::Down => tags.push("KSEI2-KONFIRM"),
            _ => {}
        }
    }

    if c.data_flags.contains(&"CROSSING-TINGGI") {
        tags.push("CROSSING-TINGGI");
    }

    if let Some(z) = c.avg_ticket_z {
        if z > TICKET_Z_HIGH && weak {
            tags.push("TIKET-BESAR-AKUM");
        }
        if z < TICKET_Z_LOW && dir == Dir::Up {
            tags.push("TIKET-KECIL-MARKUP");
        }
    }

    // Broker-house foreign flow, v1 (net buyers only).
    let day_value = c.day_value.filter(|v| *v != 0.0);
    if let (Some(net), Some(dv)) = (c.bkr_foreign_net_d0, day_value) {
        let rb = net / dv;
        if rb >= BROKER_FOREIGN_BAND && weak {
            tags.push("BROKER-ASING-AKUM");
        }
        if rb <= -BROKER_FOREIGN_BAND && dir == Dir::Up {
            tags.push("BROKER-ASING-DIST");
        }
        if let Some(nff) = c.nff_d0 {
            let rd = nff / dv;
            if rb.abs() >= BROKER_XCHECK_BAND && rd.abs() >= BROKER_XCHECK_BAND {
                if (rb > 0.0) == (rd > 0.0) {
                    tags.push("BROKER-DOMISILI-KONFIRM");
                } else {
                    tags.push("BROKER-DOMISILI-DIVERGEN");
                    c.data_flags.push("BROKER-DOMISILI-DIVERGEN");
                }
            }
        }
    }

    // v2: the same question answered with certain bounds.
    if let (Some(lo), Some(hi), Some(dv)) = (c.bkr_foreign_net_lo, c.bkr_foreign_net_hi, day_value) {
        if lo / dv >= BROKER_FOREIGN_BAND && weak {
            tags.push("BROKER2-ASING-AKUM");
        }
        if hi / dv <= -BROKER_FOREIGN_BAND && dir == Dir::Up {
            tags.push("BROKER2-ASING-DIST");
        }
        if let Some(nff) = c.nff_d0 {
            let rd = nff / dv;
            let (lo_r, hi_r) = (lo / dv, hi / dv);
            let bsign: i32 = if lo_r >= BROKER_XCHECK_BAND {
                1
            } else if hi_r <= -BROKER_XCHECK_BAND {
                -1
            } else {
                0
            };
            if bsign != 0 && rd.abs() >= BROKER_XCHECK_BAND {
                if (rd > 0.0) == (bsign > 0) {
                    tags.push("BROKER2-DOMISILI-KONFIRM");
                } else {
                    tags.push("BROKER2-DOMISILI-DIVERGEN");
                }
            }
        }
    }

    if let Some(dv) = day_value {
        if c.finst_net_lo.is_some_and(|v| v / dv >= PARTICIPANT_BAND) {
            tags.push("FOREIGN-INST2");
        }
        if c.retail_net_lo.is_some_and(|v| v / dv >= PARTICIPANT_BAND) {
            tags.push("DOM-RETAIL2");
        }
        if c.bkr_foreign_inst_net.is_some_and(|v| v / dv >= PARTICIPANT_BAND) {
            tags.push("FOREIGN-INST");
        }
        if c.bkr_dom_retail_net.is_some_and(|v| v / dv >= PARTICIPANT_BAND) {
            tags.push("DOM-RETAIL");
        }
        if c.bkr_cr1.is_some_and(|v| v >= BANDAR_CR1_HIGH)
            && c.bkr_top_buyer_ticket.unwrap_or(0.0) >= BANDAR_TICKET_MIN
            && c.bkr_top_buyer_inv_rising != Some(false)
        {
            tags.push("BANDAR-CANDIDATE");
        }
    }
    tags
}
