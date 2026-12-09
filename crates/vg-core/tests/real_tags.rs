//! Rust against what production STORED, on an export of real sessions (`sql/parity_tags_20s.sql`, prepared by
//! `parity/tags_real.py`). Set `VG_REAL_TAGS` to the prepared JSON; without it the test is skipped.
//! Compares every stored component column and the tags of each ticker-session. The export holds feed data: keep it
//! out of the repository.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use vg_core::*;

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::String(s) => s.parse().ok(),
        other => other.as_f64(),
    }
}

fn arr(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

fn ksei_rows(v: &Value) -> Vec<KseiRow> {
    arr(v)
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
        .collect()
}

fn trend_text(t: Trend) -> &'static str {
    match t {
        Trend::NoData => "nodata",
        Trend::Up => "up",
        Trend::Down => "down",
        Trend::Flat => "flat",
    }
}

fn close_enough(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()) + 1e-12
}

#[derive(Default)]
struct Tally {
    checked: BTreeMap<String, usize>,
    bad: BTreeMap<String, Vec<String>>,
}

impl Tally {
    fn num(&mut self, name: &str, key: &str, got: Option<f64>, want: &Value) {
        *self.checked.entry(name.into()).or_default() += 1;
        let want = num(want);
        let ok = match (got, want) {
            (None, None) => true,
            (Some(a), Some(b)) => close_enough(a, b),
            _ => false,
        };
        if !ok {
            self.bad
                .entry(name.into())
                .or_default()
                .push(format!("{key}: rust {got:?} stored {want:?}"));
        }
    }
    fn text(&mut self, name: &str, key: &str, got: Option<String>, want: &Value) {
        *self.checked.entry(name.into()).or_default() += 1;
        let want = want.as_str().map(str::to_string);
        if got != want {
            self.bad
                .entry(name.into())
                .or_default()
                .push(format!("{key}: rust {got:?} stored {want:?}"));
        }
    }
}

#[test]
fn rust_matches_stored_production_values() {
    let Ok(path) = std::env::var("VG_REAL_TAGS") else {
        eprintln!("SKIPPED: set VG_REAL_TAGS to the JSON from parity/tags_real.py");
        return;
    };
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let ihsg: BTreeMap<Date, f64> = fx["ihsg"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(d, v)| (date(d), v.as_f64().unwrap()))
        .collect();
    let bars_of = |t: &str| -> BTreeMap<Date, Bar> {
        fx["bars"][t]
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(d, b)| {
                        let f = |i: usize| b[i].as_f64();
                        let bar = Bar {
                            close: f(0),
                            prev: f(1),
                            high: f(2),
                            low: f(3),
                            volume: f(4),
                            value: f(5),
                            fbuy: f(6),
                            fsell: f(7),
                            nonreg_value: f(8),
                            frequency: f(9),
                            bid_volume: f(10),
                            offer_volume: f(11),
                            tradable_shares: f(12),
                            listed_shares: f(13),
                            source_tier: b[14].as_i64().unwrap() as i32,
                        };
                        (date(d), bar)
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    let mut dump: Vec<String> = Vec::new();
    let mut tally = Tally::default();
    let (mut compared, mut presence_bad) = (0usize, Vec::new());
    let mut tag_fp: BTreeMap<String, Vec<String>> = BTreeMap::new(); // rust fired, production did not
    let mut tag_fn: BTreeMap<String, Vec<String>> = BTreeMap::new(); // production fired, rust did not
    let mut tag_total = 0usize;

    for case in arr(&fx["cases"]) {
        let (s, t) = (case["s"].as_str().unwrap(), case["t"].as_str().unwrap());
        let key = format!("{s} {t}");
        let cal: Vec<Date> = arr(&case["cal"]).iter().map(|d| date(d.as_str().unwrap())).collect();
        let bars = bars_of(t);
        let d0 = *cal.last().unwrap();
        let comp = compute_components(t, &cal, &bars, &ihsg, case["share_change"].as_bool().unwrap());
        let stored = &case["stored"];
        let Some(mut c) = comp else {
            if !stored.is_null() {
                presence_bad.push(format!("{key}: rust skipped, production stored a row"));
            }
            continue;
        };
        if stored.is_null() {
            presence_bad.push(format!("{key}: rust computed, production stored nothing"));
            continue;
        }
        compared += 1;

        c.apply_ksei(
            &ksei_metrics(&ksei_rows(&case["ksei1"])),
            ksei2_from_rows(&ksei_rows(&case["ksei2"])),
        );
        if let (Some(ff), Some(net)) = (num(&case["ff"]), c.foreign_net_shares_5d) {
            c.foreign_float2_5d = Some(net / ff);
        }
        c.disclosure_5d = case["d5"].as_i64();
        c.disclosure_20d = case["d20"].as_i64();

        let fsum: BTreeMap<Date, f64> = case["fsum"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(d, v)| (date(d), v.as_f64().unwrap()))
            .collect();
        let rows: Vec<BrokerDayRow> = arr(&case["rows"])
            .iter()
            .map(|r| BrokerDayRow {
                broker_code: r["code"].as_str().unwrap().into(),
                side_flag: r["sf"].as_str().and_then(|x| x.chars().next()),
                net_val: r["net"].as_f64(),
                buy_val: r["buy"].as_f64(),
                buy_freq: r["freq"].as_f64(),
                sell_val: r["sell"].as_f64(),
            })
            .collect();
        let levels: Vec<BrokerLevelInput> = arr(&case["levels"])
            .iter()
            .map(|l| BrokerLevelInput {
                side: if l["side"] == "B" { Side::Buy } else { Side::Sell },
                broker_code: l["code"].as_str().unwrap().into(),
                val: l["val"].as_f64(),
            })
            .collect();
        let inv = case["inv"].as_object().unwrap();
        let snap = broker_metrics(d0, &cal, &fsum, &rows, &levels, |code| {
            inv.get(code)
                .map(|v| arr(v).iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default()
        });
        c.apply_broker(&snap);
        if snap.has_d0 {
            let flows: Vec<BrokerFlowInput> = rows
                .iter()
                .map(|r| BrokerFlowInput {
                    broker_code: r.broker_code.clone(),
                    buy_val: r.buy_val,
                    sell_val: r.sell_val,
                    net_val: r.net_val,
                })
                .collect();
            let market = SessionMarketContext {
                session_date: d0,
                day_value: bars.get(&d0).and_then(|b| b.value),
            };
            c.apply_scoring(&evaluate_session(market, &flows, &levels, &[]));
        }
        let filings: Vec<FilingRow> = arr(&case["hold"])
            .iter()
            .map(|h| {
                let s = |k: &str| h[k].as_str().map(str::to_string);
                FilingRow {
                    ticker: t.into(),
                    is_insider: h["is_insider"].as_bool().unwrap(),
                    direction: s("direction"),
                    shares_before: h["shares_before"].as_f64(),
                    shares_after: h["shares_after"].as_f64(),
                    purpose: s("purpose"),
                    transaction_type: s("transaction_type"),
                }
            })
            .collect();
        c.apply_direction_v1(direction_v1(&filings).remove(t).unwrap_or_default());
        c.apply_direction2(direction2_from_rows(&filings).remove(t).unwrap_or_default());

        if std::env::var("VG_REAL_DUMP").is_ok() {
            dump.push(format!(
                "{}\t{:?}\t{:?}\t{:?}\t{:?}",
                key, c.bkr_foreign_net_lo, c.bkr_foreign_net_hi, c.rs_ihsg_20d, c.retail_div_state
            ));
        }
        let tags = classify(&mut c);

        let n = |name: &str, got: Option<f64>, tally: &mut Tally| tally.num(name, &key, got, &stored[name]);
        n("close", c.close, &mut tally);
        n("atr14", c.atr14, &mut tally);
        n("price_chg_5d", c.price_chg_5d, &mut tally);
        n("nff_d0", c.nff_d0, &mut tally);
        n("nff_w1", c.nff_w1, &mut tally);
        n("nff_w2", c.nff_w2, &mut tally);
        n("nff_w3", c.nff_w3, &mut tally);
        n("nff_w4", c.nff_w4, &mut tally);
        n(
            "foreign_consistency_10d",
            c.foreign_consistency_10d.map(f64::from),
            &mut tally,
        );
        n("vol_surge", c.vol_surge, &mut tally);
        n("rs_ihsg_5d", c.rs_ihsg_5d, &mut tally);
        n("rs_ihsg_10d", c.rs_ihsg_10d, &mut tally);
        n("rs_ihsg_20d", c.rs_ihsg_20d, &mut tally);
        n("nonreg_ratio", c.nonreg_ratio, &mut tally);
        n("ksei_foreign_d3m", c.ksei_foreign_d3m, &mut tally);
        n("ksei_inst_d3m", c.ksei_inst_d3m, &mut tally);
        n("ksei_indiv_d3m", c.ksei_indiv_d3m, &mut tally);
        n("avg_ticket", c.avg_ticket, &mut tally);
        n("avg_ticket_z", c.avg_ticket_z, &mut tally);
        n("bid_offer_imb", c.bid_offer_imb, &mut tally);
        n("float_ratio", c.float_ratio, &mut tally);
        n("foreign_float_5d", c.foreign_float_5d, &mut tally);
        n("disclosure_5d", c.disclosure_5d.map(|v| v as f64), &mut tally);
        n("disclosure_20d", c.disclosure_20d.map(|v| v as f64), &mut tally);
        n("bkr_foreign_net_d0", c.bkr_foreign_net_d0, &mut tally);
        n("bkr_foreign_net_5d", c.bkr_foreign_net_5d, &mut tally);
        n("bkr_cr3", c.bkr_cr3, &mut tally);
        n("bkr_foreign_inst_net", c.bkr_foreign_inst_net, &mut tally);
        n("bkr_dom_retail_net", c.bkr_dom_retail_net, &mut tally);
        n("bkr_cr1", c.bkr_cr1, &mut tally);
        n("bkr_foreign_net_lo", c.bkr_foreign_net_lo, &mut tally);
        n("bkr_foreign_net_hi", c.bkr_foreign_net_hi, &mut tally);
        n("bpi3", c.bpi3, &mut tally);
        n("bpi5", c.bpi5, &mut tally);
        n("bpi_overlap3", c.bpi_overlap3.map(|v| v as f64), &mut tally);
        n("retail_net_lo", c.retail_net_lo, &mut tally);
        n("retail_net_hi", c.retail_net_hi, &mut tally);
        n("finst_net_lo", c.finst_net_lo, &mut tally);
        n("finst_net_hi", c.finst_net_hi, &mut tally);
        let tx = |name: &str, got: Option<String>, tally: &mut Tally| tally.text(name, &key, got, &stored[name]);
        tx(
            "ksei_foreign_trend_3m",
            Some(trend_text(c.ksei_foreign_trend_3m).into()),
            &mut tally,
        );
        tx(
            "ksei_retail_trend_3m",
            Some(trend_text(c.ksei_retail_trend_3m).into()),
            &mut tally,
        );
        tx("quadrant", c.quadrant.map(str::to_string), &mut tally);
        tx("bkr_top_buyer", c.bkr_top_buyer.clone(), &mut tally);
        tx("retail_div_state", c.retail_div_state.clone(), &mut tally);
        // `_comp_row` stores `sorted(set(data_flags))`.
        let stored_flags: BTreeSet<&str> = c.data_flags.iter().copied().collect();
        let flags = format!("{{{}}}", stored_flags.into_iter().collect::<Vec<_>>().join(","));
        tx("data_flags", Some(flags), &mut tally);

        let got: BTreeSet<&str> = tags.iter().copied().collect();
        let want: BTreeSet<String> = arr(&case["tags"])
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        tag_total += want.len();
        for g in &got {
            if !want.contains(*g) {
                tag_fp.entry((*g).into()).or_default().push(key.clone());
            }
        }
        for w in &want {
            if !got.contains(w.as_str()) {
                tag_fn.entry(w.clone()).or_default().push(key.clone());
            }
        }
    }

    if let Ok(p) = std::env::var("VG_REAL_DUMP") {
        std::fs::write(p, dump.join("\n")).unwrap();
    }
    eprintln!("compared {compared} ticker-sessions; {tag_total} stored tags");
    eprintln!("presence differences: {}", presence_bad.len());
    for p in presence_bad.iter().take(5) {
        eprintln!("  {p}");
    }
    for (name, n) in &tally.checked {
        let bad = tally.bad.get(name).map_or(0, Vec::len);
        if bad > 0 {
            eprintln!("column {name}: {bad} of {n} differ, e.g. {}", tally.bad[name][0]);
        }
    }
    for name in ["bkr_foreign_net_lo", "retail_div_state", "data_flags", "rs_ihsg_20d"] {
        let mut by_session: BTreeMap<&str, usize> = BTreeMap::new();
        for line in tally.bad.get(name).into_iter().flatten() {
            *by_session.entry(&line[..10]).or_default() += 1;
        }
        eprintln!("{name} by session: {by_session:?}");
    }
    for (tag, v) in &tag_fp {
        eprintln!("tag {tag}: rust only {} e.g. {}", v.len(), v[0]);
    }
    for (tag, v) in &tag_fn {
        eprintln!("tag {tag}: production only {} e.g. {}", v.len(), v[0]);
    }
    // Sessions before this date were stored before ruleset 2026-11-21.1 (dormant foreign houses out of the bounds,
    // IDX reference-reset returns, production commit d5f0bcd) and not recomputed; Python on the same inputs agrees
    // with Rust there, so only later sessions must match the stored values exactly.
    const EXACT_FROM: &str = "2026-11-18";
    let late = |line: &String| line.as_str() >= EXACT_FROM;
    let col_late: usize = tally.bad.values().flatten().filter(|l| late(l)).count();
    let fp_late: usize = tag_fp.values().flatten().filter(|l| late(l)).count();
    let fn_late: usize = tag_fn.values().flatten().filter(|l| late(l)).count();
    let col_early: usize = tally.bad.values().map(Vec::len).sum::<usize>() - col_late;
    eprintln!(
        "SUMMARY presence={} early(before {EXACT_FROM}): column_diffs={col_early}; from {EXACT_FROM}: column_diffs={col_late} tag_rust_only={fp_late} tag_production_only={fn_late}",
        presence_bad.len()
    );
    assert!(presence_bad.is_empty());
    assert_eq!((col_late, fp_late, fn_late), (0, 0, 0));
}
