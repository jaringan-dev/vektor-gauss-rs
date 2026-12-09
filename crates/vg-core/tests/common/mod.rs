#![allow(dead_code)] // each test file uses part of these helpers

use vg_core::{BrokerFlowInput, BrokerLevelInput, DoneLevelInput, Side};

pub fn flow(code: &str, buy: f64, sell: f64) -> BrokerFlowInput {
    BrokerFlowInput {
        broker_code: code.into(),
        buy_val: Some(buy),
        sell_val: Some(sell),
        net_val: Some(buy - sell),
    }
}

pub fn buy(code: &str, val: f64) -> BrokerLevelInput {
    BrokerLevelInput {
        side: Side::Buy,
        broker_code: code.into(),
        val: Some(val),
    }
}

pub fn sell(code: &str, val: f64) -> BrokerLevelInput {
    BrokerLevelInput {
        side: Side::Sell,
        broker_code: code.into(),
        val: Some(val),
    }
}

pub fn done(board: &str, qty: f64, haka: Option<f64>, haki: Option<f64>) -> DoneLevelInput {
    DoneLevelInput {
        board: board.into(),
        qty: Some(qty),
        buy_aggressor_qty: haka,
        sell_aggressor_qty: haki,
    }
}

/// `n` rungs of one side, values `top`, `top - 1`, ... under codes `prefix0`, `prefix1`, ...
pub fn ladder(make: fn(&str, f64) -> BrokerLevelInput, prefix: &str, top: f64, n: usize) -> Vec<BrokerLevelInput> {
    (0..n).map(|i| make(&format!("{prefix}{i}"), top - i as f64)).collect()
}

pub fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0), "{a} != {b}");
}
