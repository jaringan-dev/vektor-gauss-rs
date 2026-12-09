//! Indicators against an independent plain-Python reference (`parity/ta_gen.py`) on random series.
//! Fixture: `tests/fixtures/ta_parity.json` (ignored by git; regenerate with the script).

use serde_json::Value;
use vg_core::technical::{compute_indicators, AdjBar, PriceTrend};
use vg_core::Date;

fn same(name: &str, i: usize, got: Option<f64>, want: &Value) {
    match (got, want.as_f64()) {
        (None, None) => {}
        (Some(a), Some(b)) => assert!(
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
            "case {i} {name}: {a} != {b}"
        ),
        (a, b) => panic!("case {i} {name}: rust {a:?} python {b:?}"),
    }
}

#[test]
fn indicators_match_the_python_reference() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ta_parity.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("SKIPPED: {path} missing; run parity/ta_gen.py");
        return;
    };
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    for (i, case) in cases.iter().enumerate() {
        let series: Vec<AdjBar> = case["bars"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(k, b)| AdjBar {
                date: Date::new(2020, 1, 1 + (k % 28) as u8),
                close: b["close"].as_f64().unwrap(),
                high: b["high"].as_f64().unwrap(),
                low: b["low"].as_f64().unwrap(),
                volume: b["volume"].as_f64().unwrap(),
                value: None,
            })
            .collect();
        let got = compute_indicators(&series);
        let w = &case["expect"];
        same("ema20", i, got.ema20, &w["ema20"]);
        same("ema50", i, got.ema50, &w["ema50"]);
        same("atr14_ta", i, got.atr14_ta, &w["atr14_ta"]);
        same("bbw20", i, got.bbw20, &w["bbw20"]);
        same("r20", i, got.r20, &w["r20"]);
        same("s20", i, got.s20, &w["s20"]);
        same("extension", i, got.extension, &w["extension"]);
        same("up_vol_ratio", i, got.up_vol_ratio, &w["up_vol_ratio"]);
        same("down_vol_ratio", i, got.down_vol_ratio, &w["down_vol_ratio"]);
        let trend = got.trend.map(|t| match t {
            PriceTrend::Up => "UP",
            PriceTrend::Down => "DOWN",
            PriceTrend::Side => "SIDE",
        });
        assert_eq!(trend, w["trend"].as_str(), "case {i} trend");
        for (name, v) in [
            ("squeeze", got.squeeze),
            ("squeeze_recent", got.squeeze_recent),
            ("breakout", got.breakout),
            ("overextended", got.overextended),
        ] {
            assert_eq!(v, w[name].as_bool(), "case {i} {name}");
        }
    }
    eprintln!("{} series compared", cases.len());
}
