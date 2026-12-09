//! Section C of `V2-ALGORITHMS.md`: each rule against numbers worked out by hand.

use std::collections::BTreeMap;

use vg_core::technical::{adjusted_series, compute_indicators, is_liquid, regime, AdjBar, PriceTrend, Regime};
use vg_core::{Bar, Date};

fn day(i: usize) -> Date {
    // consecutive "trading days": the calendar is only an index here
    Date::new(2025 + (i / 360) as i32, 1 + ((i % 360) / 30) as u8, 1 + (i % 30) as u8)
}

fn bar(i: usize, close: f64, high: f64, low: f64, volume: f64) -> AdjBar {
    AdjBar {
        date: day(i),
        close,
        high,
        low,
        volume,
        value: None,
    }
}

/// Closes with a fixed +-1 range around the close and constant volume.
fn from_closes(closes: &[f64]) -> Vec<AdjBar> {
    closes
        .iter()
        .enumerate()
        .map(|(i, c)| bar(i, *c, c + 1.0, c - 1.0, 1000.0))
        .collect()
}

#[test]
fn ema_of_a_linear_series_lags_by_half_the_period() {
    // The mean of the first N of a line is the line's value 9.5 sessions back, and the EMA of a line lags (N-1)/2
    // as well, so the seed is already the steady state: EMA20 of 1..=60 is 60 - 9.5.
    let closes: Vec<f64> = (1..=60).map(f64::from).collect();
    let ind = compute_indicators(&from_closes(&closes));
    assert!((ind.ema20.unwrap() - 50.5).abs() < 1e-9);
    assert_eq!(ind.ema50, None, "EMA50 needs 150 sessions");
}

#[test]
fn history_too_short_gives_none_never_zero() {
    let ind = compute_indicators(&from_closes(&vec![100.0; 59]));
    assert_eq!(ind.ema20, None);
    assert_eq!(ind.trend, None);
    assert_eq!(ind.squeeze, None);
    assert_eq!(ind.squeeze_recent, None);
    assert_eq!(compute_indicators(&[]), Default::default());
}

#[test]
fn trend_up_down_side() {
    let up: Vec<f64> = (1..=200).map(f64::from).collect();
    let down: Vec<f64> = (1..=200).rev().map(f64::from).collect();
    assert_eq!(compute_indicators(&from_closes(&up)).trend, Some(PriceTrend::Up));
    assert_eq!(compute_indicators(&from_closes(&down)).trend, Some(PriceTrend::Down));
    assert_eq!(
        compute_indicators(&from_closes(&vec![100.0; 200])).trend,
        Some(PriceTrend::Side),
        "equal is not up"
    );
}

#[test]
fn bollinger_width_of_two_alternating_values() {
    // 99 and 101 alternate: mean 100, population standard deviation 1, width 4 * 1 / 100.
    let closes: Vec<f64> = (0..30).map(|i| if i % 2 == 0 { 99.0 } else { 101.0 }).collect();
    assert!((compute_indicators(&from_closes(&closes)).bbw20.unwrap() - 0.04).abs() < 1e-12);
}

#[test]
fn atr_of_constant_ranges() {
    // high = close + 1, low = close - 1, close constant: every true range is 2.
    let ind = compute_indicators(&from_closes(&vec![100.0; 30]));
    assert!((ind.atr14_ta.unwrap() - 2.0).abs() < 1e-12);
    // 10 true ranges need 11 sessions; 10 sessions are not enough.
    assert_eq!(compute_indicators(&from_closes(&[100.0; 10])).atr14_ta, None);
    assert!(compute_indicators(&from_closes(&[100.0; 11])).atr14_ta.is_some());
}

#[test]
fn breakout_is_strictly_above_the_prior_20_session_high() {
    let mut s = from_closes(&vec![100.0; 30]); // highs 101, lows 99
    let last = s.len() - 1;
    s[last].close = 101.0;
    s[last].high = 101.0;
    let ind = compute_indicators(&s);
    assert_eq!((ind.r20, ind.s20, ind.breakout), (Some(101.0), Some(99.0), Some(false)));
    s[last].close = 105.0;
    s[last].high = 105.0;
    let ind = compute_indicators(&s);
    assert_eq!(ind.breakout, Some(true));
    assert_eq!(ind.r20, Some(101.0), "today's high is not in its own resistance");
    assert_eq!(
        compute_indicators(&from_closes(&[100.0; 20])).breakout,
        None,
        "needs 20 sessions before today"
    );
}

#[test]
fn extension_in_atr_units() {
    // Flat at 100 for 70 sessions (ATR 2, EMA20 100), then the last close is 108: (108 - ema20') / 2.
    let mut s = from_closes(&vec![100.0; 70]);
    let last = s.len() - 1;
    s[last].close = 108.0;
    s[last].high = 109.0;
    s[last].low = 107.0;
    let ind = compute_indicators(&s);
    let (ema, atr) = (ind.ema20.unwrap(), ind.atr14_ta.unwrap());
    assert!((ind.extension.unwrap() - (108.0 - ema) / atr).abs() < 1e-12);
    assert!(ind.extension.unwrap() > 1.0);
    assert_eq!(ind.overextended, Some(ind.extension.unwrap() >= 3.0));
}

#[test]
fn squeeze_needs_80_sessions_and_compares_with_the_prior_60() {
    let volatile = |i: usize| if i.is_multiple_of(2) { 90.0 } else { 110.0 }; // width 0.4
    let calm_after: Vec<f64> = (0..150).map(|i| if i < 100 { volatile(i) } else { 100.0 }).collect();
    assert_eq!(
        compute_indicators(&from_closes(&calm_after)).squeeze,
        Some(true),
        "width 0 <= p10 of mostly wider"
    );
    let wide_after: Vec<f64> = (0..120).map(|i| if i < 100 { 100.0 } else { volatile(i) }).collect();
    assert_eq!(
        compute_indicators(&from_closes(&wide_after)).squeeze,
        Some(false),
        "width 0.4 > p10 of mostly 0"
    );
    assert_eq!(compute_indicators(&from_closes(&calm_after[..79])).squeeze, None);
    assert!(compute_indicators(&from_closes(&calm_after[..80])).squeeze.is_some());
}

#[test]
fn squeeze_recent_looks_at_the_five_sessions_before_today() {
    // Flat 149 sessions, then a jump: today the width is no longer minimal, yesterday it was.
    let mut closes = vec![100.0; 149];
    closes.push(110.0);
    let ind = compute_indicators(&from_closes(&closes));
    assert_eq!(ind.squeeze, Some(false));
    assert_eq!(ind.squeeze_recent, Some(true));
    // 85 sessions are enough, 84 are not.
    assert_eq!(
        compute_indicators(&from_closes(&closes[65..])).squeeze_recent,
        Some(true)
    );
    assert_eq!(compute_indicators(&from_closes(&closes[66..])).squeeze_recent, None);
}

#[test]
fn volume_ratio_of_up_and_down_days() {
    // 21 closes alternating 100, 101, 100, ...; up days (101) trade 200, down days (100) trade 100.
    let s: Vec<AdjBar> = (0..21)
        .map(|i| {
            let up = i % 2 == 1;
            bar(
                i,
                if up { 101.0 } else { 100.0 },
                102.0,
                99.0,
                if up { 200.0 } else { 100.0 },
            )
        })
        .collect();
    let ind = compute_indicators(&s);
    assert!((ind.up_vol_ratio.unwrap() - 200.0 / 150.0).abs() < 1e-12);
    assert!((ind.down_vol_ratio.unwrap() - 100.0 / 150.0).abs() < 1e-12);
    assert_eq!(compute_indicators(&s[..20]).up_vol_ratio, None);
}

#[test]
fn adjusted_series_rescales_the_older_prices_after_a_reference_reset() {
    // A 2-for-1 split on the third session: IDX's reference price is half the previous close.
    let cal: Vec<Date> = (0..4).map(day).collect();
    let mk = |close: f64, prev: f64| Bar {
        close: Some(close),
        prev: Some(prev),
        high: Some(close + 1.0),
        low: Some(close - 1.0),
        volume: Some(1000.0),
        value: Some(1.0e9),
        source_tier: 0,
        ..Bar::default()
    };
    let bars: BTreeMap<Date, Bar> = [
        (0, mk(100.0, 100.0)),
        (1, mk(102.0, 100.0)),
        (2, mk(52.0, 51.0)),
        (3, mk(53.0, 52.0)),
    ]
    .into_iter()
    .map(|(i, b)| (day(i), b))
    .collect();
    let s = adjusted_series(&cal, &bars);
    let closes: Vec<f64> = s.iter().map(|b| b.close).collect();
    assert_eq!(
        closes,
        vec![50.0, 51.0, 52.0, 53.0],
        "100 and 102 become 50 and 51 (x 0.5), later ones untouched"
    );
    assert!((s[0].high - 50.5).abs() < 1e-12);
    // a non-tier-0 bar is not a reset
    let mut tier3 = bars.clone();
    tier3.get_mut(&day(2)).unwrap().source_tier = 3;
    assert_eq!(adjusted_series(&cal, &tier3)[0].close, 100.0);
}

#[test]
fn a_session_without_trading_is_left_out() {
    let cal: Vec<Date> = (0..3).map(day).collect();
    let traded = |c: f64| Bar {
        close: Some(c),
        high: Some(c + 1.0),
        low: Some(c - 1.0),
        volume: Some(10.0),
        prev: Some(c),
        ..Bar::default()
    };
    let idle = Bar {
        close: Some(100.0),
        high: Some(0.0),
        low: Some(0.0),
        volume: Some(0.0),
        prev: Some(100.0),
        ..Bar::default()
    };
    let bars: BTreeMap<Date, Bar> = [(day(0), traded(100.0)), (day(1), idle), (day(2), traded(101.0))]
        .into_iter()
        .collect();
    assert_eq!(adjusted_series(&cal, &bars).len(), 2);
}

#[test]
fn regime_needs_both_the_index_and_the_breadth() {
    let up: Vec<f64> = (1..=200).map(|v| 5000.0 + f64::from(v)).collect();
    let down: Vec<f64> = up.iter().rev().copied().collect();
    assert_eq!(regime(&up, Some(0.6)), Some(Regime::Bull));
    assert_eq!(
        regime(&up, Some(0.4)),
        Some(Regime::Neutral),
        "index up but narrow breadth"
    );
    assert_eq!(
        regime(&up, Some(0.5)),
        Some(Regime::Neutral),
        "exactly half is not more than half"
    );
    assert_eq!(regime(&down, Some(0.4)), Some(Regime::Bear));
    assert_eq!(regime(&down, Some(0.6)), Some(Regime::Neutral));
    assert_eq!(regime(&up[..149], Some(0.6)), None, "EMA50 needs 150 sessions");
    assert_eq!(regime(&up, None), None);
}

#[test]
fn liquid_means_five_billion_rupiah_or_more() {
    assert!(is_liquid(Some(5_000_000_000.0)));
    assert!(!is_liquid(Some(4_999_999_999.0)));
    assert!(!is_liquid(None));
}
