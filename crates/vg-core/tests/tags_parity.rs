//! Differential test against the production Python `_components` + `_classify`.
//! Fixture: `parity/tags_gen.py` writes `tests/fixtures/tags_parity.json` (ignored by git, several MB).

use std::collections::BTreeMap;

use serde_json::Value;
use vg_core::{classify, compute_components, Bar, Components, Date, Trend};

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn trend(v: &Value) -> Trend {
    match v.as_str().unwrap() {
        "up" => Trend::Up,
        "down" => Trend::Down,
        "flat" => Trend::Flat,
        _ => Trend::NoData,
    }
}

fn bar(v: &Value) -> Bar {
    Bar {
        close: f(&v["close"]),
        prev: f(&v["prev"]),
        high: f(&v["high"]),
        low: f(&v["low"]),
        volume: f(&v["volume"]),
        value: f(&v["value"]),
        fbuy: f(&v["fbuy"]),
        fsell: f(&v["fsell"]),
        nonreg_value: f(&v["nonreg_value"]),
        frequency: f(&v["frequency"]),
        bid_volume: f(&v["bid_volume"]),
        offer_volume: f(&v["offer_volume"]),
        tradable_shares: f(&v["tradable_shares"]),
        listed_shares: f(&v["listed_shares"]),
        source_tier: v["source_tier"].as_i64().unwrap() as i32,
    }
}

fn apply_ext(c: &mut Components, e: &Value) {
    c.foreign_float2_5d = f(&e["foreign_float2_5d"]);
    c.bkr_foreign_net_d0 = f(&e["bkr_foreign_net_d0"]);
    c.bkr_foreign_net_lo = f(&e["bkr_foreign_net_lo"]);
    c.bkr_foreign_net_hi = f(&e["bkr_foreign_net_hi"]);
    c.bkr_foreign_inst_net = f(&e["bkr_foreign_inst_net"]);
    c.bkr_dom_retail_net = f(&e["bkr_dom_retail_net"]);
    c.bkr_cr1 = f(&e["bkr_cr1"]);
    c.bkr_top_buyer_ticket = f(&e["bkr_top_buyer_ticket"]);
    c.bkr_top_buyer_inv_rising = e["bkr_top_buyer_inv_rising"].as_bool();
    c.bpi3 = f(&e["bpi3"]);
    c.bpi_overlap3 = e["bpi_overlap3"].as_u64().map(|n| n as usize);
    c.retail_net_lo = f(&e["retail_net_lo"]);
    c.finst_net_lo = f(&e["finst_net_lo"]);
    c.ksei_inst_d3m = f(&e["ksei_inst_d3m"]);
    c.ksei_indiv_d3m = f(&e["ksei_indiv_d3m"]);
    c.ksei2_inst_d3m = f(&e["ksei2_inst_d3m"]);
    c.ksei2_indiv_d3m = f(&e["ksei2_indiv_d3m"]);
    c.disclosure_5d = e["disclosure_5d"].as_i64();
    c.disclosure_20d = e["disclosure_20d"].as_i64();
    c.insider_akum = e["insider_akum"].as_bool().unwrap();
    c.insider_dist = e["insider_dist"].as_bool().unwrap();
    c.substantial_akum = e["substantial_akum"].as_bool().unwrap();
    c.substantial_dist = e["substantial_dist"].as_bool().unwrap();
    c.insider2_akum = e["insider2_akum"].as_bool().unwrap();
    c.insider2_dist = e["insider2_dist"].as_bool().unwrap();
    c.substantial2_akum = e["substantial2_akum"].as_bool().unwrap();
    c.substantial2_dist = e["substantial2_dist"].as_bool().unwrap();
    c.ksei_foreign_trend_3m = trend(&e["ksei_foreign_trend_3m"]);
    c.ksei2_foreign_trend = trend(&e["ksei2_foreign_trend"]);
}

/// Equal within 1e-9 relative; `None` pairs only with `None`.
fn same(name: &str, case: usize, got: Option<f64>, want: &Value) {
    match (got, want.as_f64()) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            assert!(
                (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
                "case {case} {name}: {a} != {b}"
            )
        }
        (a, b) => panic!("case {case} {name}: rust {a:?} python {b:?}"),
    }
}

#[test]
fn components_and_tags_match_python() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tags_parity.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("SKIPPED: {path} missing; run parity/tags_gen.py (see its docstring)");
        return;
    };
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut traded, mut none_both) = (0, 0);
    for (i, case) in cases.iter().enumerate() {
        let cal: Vec<Date> = case["cal"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| date(d.as_str().unwrap()))
            .collect();
        let bars: BTreeMap<Date, Bar> = case["bars"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(d, b)| (date(d), bar(b)))
            .collect();
        let ihsg: BTreeMap<Date, f64> = case["ihsg"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(d, v)| (date(d), v.as_f64().unwrap()))
            .collect();
        let got = compute_components("X", &cal, &bars, &ihsg, case["share_change"].as_bool().unwrap());
        let want = &case["expect"];
        let Some(mut c) = got else {
            assert!(want.is_null(), "case {i}: rust skipped a ticker Python computed");
            none_both += 1;
            continue;
        };
        assert!(!want.is_null(), "case {i}: rust computed a ticker Python skipped");
        traded += 1;
        apply_ext(&mut c, &case["ext"]);
        let tags = classify(&mut c);

        let pairs: [(&str, Option<f64>); 20] = [
            ("close", c.close),
            ("atr14", c.atr14),
            ("price_chg_5d", c.price_chg_5d),
            ("nff_d0", c.nff_d0),
            ("nff_w1", c.nff_w1),
            ("nff_w2", c.nff_w2),
            ("nff_w3", c.nff_w3),
            ("nff_w4", c.nff_w4),
            ("vol_surge", c.vol_surge),
            ("rs_ihsg_5d", c.rs_ihsg_5d),
            ("rs_ihsg_10d", c.rs_ihsg_10d),
            ("rs_ihsg_20d", c.rs_ihsg_20d),
            ("nonreg_ratio", c.nonreg_ratio),
            ("avg_ticket", c.avg_ticket),
            ("avg_ticket_z", c.avg_ticket_z),
            ("bid_offer_imb", c.bid_offer_imb),
            ("float_ratio", c.float_ratio),
            ("foreign_float_5d", c.foreign_float_5d),
            ("foreign_net_shares_5d", c.foreign_net_shares_5d),
            ("day_value", c.day_value),
        ];
        for (name, v) in pairs {
            same(name, i, v, &want[name]);
        }
        assert_eq!(
            c.foreign_consistency_10d.map(i64::from),
            want["foreign_consistency_10d"].as_i64(),
            "case {i} consistency"
        );
        let want_tags: Vec<&str> = want["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect();
        assert_eq!(tags, want_tags, "case {i} tags");
        assert_eq!(c.quadrant, want["quadrant"].as_str(), "case {i} quadrant");
        let flags: Vec<&str> = want["data_flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect();
        assert_eq!(c.data_flags, flags, "case {i} data_flags");
    }
    eprintln!("{} cases: {traded} compared, {none_both} skipped by both", cases.len());
    assert!(traded > 0);
}
