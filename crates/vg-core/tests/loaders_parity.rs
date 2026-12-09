//! Differential test of the pure loader logic against production Python (fake cursor, no database).
//! Fixture: `parity/loaders_gen.py` writes `tests/fixtures/loaders_parity.json` (ignored by git).

use std::collections::BTreeMap;

use serde_json::Value;
use vg_core::*;

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}

fn trend(v: &Value) -> Trend {
    match v.as_str().unwrap() {
        "up" => Trend::Up,
        "down" => Trend::Down,
        "flat" => Trend::Flat,
        _ => Trend::NoData,
    }
}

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

fn load() -> Option<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/loaders_parity.json");
    match std::fs::read_to_string(path) {
        Ok(t) => Some(serde_json::from_str(&t).unwrap()),
        Err(_) => {
            eprintln!("SKIPPED: {path} missing; run parity/loaders_gen.py (see its docstring)");
            None
        }
    }
}

#[test]
fn ksei_matches_python() {
    let Some(fx) = load() else { return };
    for (i, case) in fx["ksei"].as_array().unwrap().iter().enumerate() {
        let rows: Vec<KseiRow> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| KseiRow {
                detail: r["detail"].as_object().map(|d| KseiDetail {
                    local_total: d["local_total"].as_f64().unwrap(),
                    foreign_total: d["foreign_total"].as_f64().unwrap(),
                    local_id: d["local_id"].as_f64().unwrap(),
                }),
                local_individual: r["local_individual"].as_f64(),
                local_institution: r["local_institution"].as_f64(),
                foreign_total: r["foreign_total"].as_f64(),
                scripless_pct: r["scripless_pct"].as_f64(),
            })
            .collect();
        let v1 = &case["v1"];
        let s = ksei_metrics(&rows);
        same("foreign_pct", i, s.foreign_pct, &v1["foreign_pct"]);
        same("inst_pct", i, s.inst_pct, &v1["inst_pct"]);
        same("indiv_pct", i, s.indiv_pct, &v1["indiv_pct"]);
        same("foreign_d3m", i, s.foreign_d3m, &v1["foreign_d3m"]);
        same("inst_d3m", i, s.inst_d3m, &v1["inst_d3m"]);
        same("indiv_d3m", i, s.indiv_d3m, &v1["indiv_d3m"]);
        assert_eq!(s.foreign_trend, trend(&v1["foreign_trend"]), "case {i} foreign_trend");
        assert_eq!(s.retail_trend, trend(&v1["retail_trend"]), "case {i} retail_trend");
        let v2 = &case["v2"];
        let (t, inst, indiv) = ksei2_from_rows(&rows);
        assert_eq!(t, trend(&v2["trend"]), "case {i} v2 trend");
        same("v2 inst", i, inst, &v2["inst"]);
        same("v2 indiv", i, indiv, &v2["indiv"]);
    }
}

#[test]
fn disclosure_direction_matches_python() {
    let Some(fx) = load() else { return };
    for (i, case) in fx["disclosure"].as_array().unwrap().iter().enumerate() {
        let s = |v: &Value| v.as_str().map(str::to_string);
        let rows: Vec<FilingRow> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| FilingRow {
                ticker: r["ticker"].as_str().unwrap().into(),
                is_insider: r["is_insider"].as_bool().unwrap(),
                direction: s(&r["direction"]),
                shares_before: r["shares_before"].as_f64(),
                shares_after: r["shares_after"].as_f64(),
                purpose: s(&r["purpose"]),
                transaction_type: s(&r["transaction_type"]),
            })
            .collect();
        let got = direction2_from_rows(&rows);
        let want: BTreeMap<String, DirectionFlags> = case["expect"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let b = |n: &str| v[n].as_bool().unwrap();
                (
                    k.clone(),
                    DirectionFlags {
                        insider_akum: b("insider_akum"),
                        insider_dist: b("insider_dist"),
                        substantial_akum: b("substantial_akum"),
                        substantial_dist: b("substantial_dist"),
                    },
                )
            })
            .collect();
        assert_eq!(got, want, "case {i}");
    }
}

#[test]
fn broker_metrics_match_python() {
    let Some(fx) = load() else { return };
    for (i, case) in fx["broker"].as_array().unwrap().iter().enumerate() {
        let cal: Vec<Date> = case["cal"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| date(d.as_str().unwrap()))
            .collect();
        let by_date: BTreeMap<Date, f64> = case["by_date"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(d, v)| (date(d), v.as_f64().unwrap()))
            .collect();
        let rows: Vec<BrokerDayRow> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| BrokerDayRow {
                broker_code: r["code"].as_str().unwrap().into(),
                side_flag: r["sf"].as_str().and_then(|s| s.chars().next()),
                net_val: r["net"].as_f64(),
                buy_val: r["buy"].as_f64(),
                buy_freq: r["freq"].as_f64(),
                sell_val: r["sell"].as_f64(),
            })
            .collect();
        let levels: Vec<BrokerLevelInput> = case["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| BrokerLevelInput {
                side: if l["side"] == "B" { Side::Buy } else { Side::Sell },
                broker_code: l["code"].as_str().unwrap().into(),
                val: l["val"].as_f64(),
            })
            .collect();
        let inv = case["inv"].as_object().unwrap();
        let got = broker_metrics(*cal.last().unwrap(), &cal, &by_date, &rows, &levels, |code| {
            inv.get(code)
                .map(|v| v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect())
                .unwrap_or_default()
        });
        let w = &case["expect"];
        same("foreign_net_d0", i, got.foreign_net_d0, &w["foreign_net_d0"]);
        same("foreign_net_5d", i, got.foreign_net_5d, &w["foreign_net_5d"]);
        same("cr3", i, got.cr3, &w["cr3"]);
        assert_eq!(got.has_d0, w["has_d0"].as_bool().unwrap(), "case {i} has_d0");
        same("foreign_inst_net", i, got.foreign_inst_net, &w["foreign_inst_net"]);
        same("dom_retail_net", i, got.dom_retail_net, &w["dom_retail_net"]);
        same("cr1", i, got.cr1, &w["cr1"]);
        assert_eq!(got.top_buyer.as_deref(), w["top_buyer"].as_str(), "case {i} top_buyer");
        same("top_buyer_ticket", i, got.top_buyer_ticket, &w["top_buyer_ticket"]);
        assert_eq!(
            got.top_buyer_inv_rising,
            w["top_buyer_inv_rising"].as_bool(),
            "case {i} inv_rising"
        );
        same("foreign_net_lo", i, got.foreign_net_lo, &w["foreign_net_lo"]);
        same("foreign_net_hi", i, got.foreign_net_hi, &w["foreign_net_hi"]);
    }
}
