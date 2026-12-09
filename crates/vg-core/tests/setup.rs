//! Section D of `V2-ALGORITHMS.md`: flow state, status order, entry zone and trigger, with worked numbers.

use vg_core::setup::*;
use vg_core::technical::{Indicators, PriceTrend};

#[test]
fn flow_state_table() {
    assert_eq!(flow_state(None, Some(0)), FlowState::Unknown);
    assert_eq!(flow_state(Some(0.2), None), FlowState::Unknown);
    assert_eq!(
        flow_state(Some(0.10), Some(2)),
        FlowState::Wash,
        "0.10 and 2 both count"
    );
    assert_eq!(flow_state(Some(0.10), Some(1)), FlowState::Accumulating);
    assert_eq!(flow_state(Some(0.0999), Some(0)), FlowState::Neutral);
    assert_eq!(flow_state(Some(-0.10), Some(1)), FlowState::Distributing);
    assert_eq!(
        flow_state(Some(-0.30), Some(2)),
        FlowState::Neutral,
        "heavy overlap on the sell side is not distribution"
    );
}

fn ind() -> Indicators {
    Indicators {
        trend: Some(PriceTrend::Up),
        atr14_ta: Some(20.0),
        extension: Some(1.0),
        overextended: Some(false),
        squeeze_recent: Some(true),
        breakout: Some(true),
        ..Indicators::default()
    }
}

#[test]
fn status_order_first_match_wins() {
    use SetupStatus::*;
    assert_eq!(setup_status(FlowState::Accumulating, &ind(), true), Prime);
    assert_eq!(
        setup_status(FlowState::Accumulating, &ind(), false),
        Watch,
        "not liquid"
    );
    assert_eq!(
        setup_status(
            FlowState::Accumulating,
            &Indicators {
                squeeze_recent: Some(false),
                ..ind()
            },
            true
        ),
        Watch
    );
    assert_eq!(
        setup_status(
            FlowState::Accumulating,
            &Indicators {
                breakout: Some(false),
                ..ind()
            },
            true
        ),
        Watch
    );
    assert_eq!(
        setup_status(
            FlowState::Accumulating,
            &Indicators {
                trend: Some(PriceTrend::Down),
                ..ind()
            },
            true
        ),
        Watch
    );
    assert_eq!(
        setup_status(
            FlowState::Accumulating,
            &Indicators {
                trend: Some(PriceTrend::Side),
                ..ind()
            },
            true
        ),
        Prime
    );
    // overextended in an uptrend outranks PRIME and WATCH, but not wash or distribution
    let hot = Indicators {
        overextended: Some(true),
        ..ind()
    };
    assert_eq!(setup_status(FlowState::Accumulating, &hot, true), LateMarkup);
    assert_eq!(setup_status(FlowState::Neutral, &hot, true), LateMarkup);
    assert_eq!(setup_status(FlowState::Wash, &hot, true), Wash);
    assert_eq!(setup_status(FlowState::Distributing, &hot, true), Distribution);
    assert_eq!(setup_status(FlowState::Neutral, &ind(), true), None);
    // overextended but not in an uptrend is not late markup
    let hot_side = Indicators {
        overextended: Some(true),
        trend: Some(PriceTrend::Side),
        ..ind()
    };
    assert_eq!(setup_status(FlowState::Neutral, &hot_side, true), None);
}

#[test]
fn status_is_unknown_without_flow_or_required_indicators() {
    use SetupStatus::Unknown;
    assert_eq!(setup_status(FlowState::Unknown, &ind(), true), Unknown);
    for broken in [
        Indicators { trend: None, ..ind() },
        Indicators {
            atr14_ta: None,
            ..ind()
        },
        Indicators {
            extension: None,
            ..ind()
        },
        Indicators {
            squeeze_recent: None,
            ..ind()
        },
        Indicators {
            breakout: None,
            ..ind()
        },
    ] {
        assert_eq!(setup_status(FlowState::Accumulating, &broken, true), Unknown);
        assert_eq!(
            setup_status(FlowState::Wash, &broken, true),
            Unknown,
            "even wash is N/A without the indicators"
        );
    }
}

#[test]
fn labels() {
    assert_eq!(SetupStatus::Prime.label(), "PRIME ACCUMULATION");
    assert_eq!(SetupStatus::Unknown.label(), "N/A");
}

#[test]
fn arms_a_b_c() {
    let a = arms(
        FlowState::Accumulating,
        &Indicators {
            breakout: Some(false),
            ..ind()
        },
        true,
    );
    assert_eq!((a.a, a.b, a.c), (true, false, false));
    let c_only = arms(FlowState::Neutral, &ind(), true);
    assert_eq!((c_only.a, c_only.b, c_only.c), (false, false, true));
    let both = arms(FlowState::Accumulating, &ind(), true);
    assert_eq!((both.a, both.b, both.c), (true, true, true));
    let illiquid = arms(FlowState::Accumulating, &ind(), false);
    assert_eq!((illiquid.a, illiquid.b, illiquid.c), (false, false, false));
    // arm C does not need flow: it holds even when the flow is unknown
    let unknown_flow = arms(FlowState::Unknown, &ind(), true);
    assert!(unknown_flow.c && !unknown_flow.b);
}

#[test]
fn price_fractions_and_rounding() {
    assert_eq!(
        [tick_size(199.0), tick_size(200.0), tick_size(499.0), tick_size(500.0)],
        [1.0, 2.0, 2.0, 5.0]
    );
    assert_eq!(
        [
            tick_size(1999.0),
            tick_size(2000.0),
            tick_size(4999.0),
            tick_size(5000.0)
        ],
        [5.0, 10.0, 10.0, 25.0]
    );
    assert_eq!((floor_to_tick(1003.0), ceil_to_tick(1003.0)), (1000.0, 1005.0));
    assert_eq!(
        (floor_to_tick(1005.0), ceil_to_tick(1005.0)),
        (1005.0, 1005.0),
        "already on a tick"
    );
    assert_eq!((floor_to_tick(199.5), ceil_to_tick(199.5)), (199.0, 200.0));
    assert_eq!(floor_to_tick(7013.0), 7000.0);
    assert_eq!(ceil_to_tick(7013.0), 7025.0);
}

#[test]
fn cost3_is_the_volume_weighted_average_price() {
    // 100bn at 1000, 100bn at 1000, 100bn at 1500: 300bn / (0.1 + 0.1 + 0.0667)bn shares = 1125.
    let lv = [
        (Some(1e11), Some(1000.0)),
        (Some(1e11), Some(1000.0)),
        (Some(1e11), Some(1500.0)),
    ];
    assert!((cost3(&lv).unwrap() - 1125.0).abs() < 1e-9);
    assert_eq!(cost3(&lv[..2]), None, "needs three buyers");
    assert_eq!(cost3(&[lv[0], lv[1], (Some(1e11), None)]), None);
    assert_eq!(cost3(&[lv[0], lv[1], (None, Some(1500.0))]), None);
    assert_eq!(cost3(&[lv[0], lv[1], (Some(1e11), Some(0.0))]), None);
}

#[test]
fn zone_between_cost_and_ema_when_they_are_close() {
    // ema20 1000, ATR 20, cost3 1010 (10 away, under one ATR): zone [1000, 1010].
    let z = entry_zone(Some(1010.0), 1000.0, 20.0);
    assert_eq!((z.lower, z.upper, z.mid), (1000.0, 1010.0, 1005.0));
    assert_eq!(z.stop, 980.0, "lower edge 1000 minus one ATR");
    assert_eq!(z.r, 25.0);
    assert_eq!((z.target_1r, z.target_2r), (1030.0, 1055.0));
    // cost below the ema gives the same zone the other way round
    let z = entry_zone(Some(1000.0), 1010.0, 20.0);
    assert_eq!((z.lower, z.upper), (1000.0, 1010.0));
}

#[test]
fn zone_falls_back_to_ema_plus_half_an_atr() {
    for cost in [None, Some(1100.0), Some(1020.0)] {
        // 1020 is exactly one ATR away: not "less than", so the fallback applies
        let z = entry_zone(cost, 1000.0, 20.0);
        assert_eq!((z.lower, z.upper), (1000.0, 1010.0), "cost {cost:?}");
    }
    // edges snap outward to the fraction: [1002.3, 1005.8] -> [1000, 1010]; stop = floor(1000 - 7) = 990
    let z = entry_zone(None, 1002.3, 7.0);
    assert_eq!(
        (z.lower, z.upper, z.mid, z.stop, z.r),
        (1000.0, 1010.0, 1005.0, 990.0, 15.0)
    );
}

fn zone() -> EntryZone {
    entry_zone(Some(1010.0), 1000.0, 20.0) // [1000, 1010], mid 1005, stop 980
}

fn d(flow: FlowState, close: f64, low: f64) -> DayObs {
    DayObs { flow, close, low }
}

#[test]
fn trigger_needs_a_touch_of_the_zone_and_a_close_above_the_mid() {
    use FlowState::Accumulating as A;
    // day 1: close under the mid; day 2: the low is in the zone and the close above the mid
    assert_eq!(
        evaluate_trigger(&zone(), &[d(A, 1001.0, 995.0), d(A, 1012.0, 1008.0)]),
        Trigger::Triggered(2)
    );
    // after a breakout the close is above the mid but the low never returns to the zone: no trigger, expired on day 5
    let away: Vec<DayObs> = (0..5).map(|_| d(A, 1100.0, 1090.0)).collect();
    assert_eq!(evaluate_trigger(&zone(), &away), Trigger::Expired);
    assert_eq!(evaluate_trigger(&zone(), &away[..3]), Trigger::Pending);
    // the low touches the top of the zone exactly
    assert_eq!(
        evaluate_trigger(&zone(), &[d(A, 1006.0, 1010.0)]),
        Trigger::Triggered(1)
    );
    // a close exactly at the mid is not above it
    assert_eq!(evaluate_trigger(&zone(), &[d(A, 1005.0, 1000.0)]), Trigger::Pending);
}

#[test]
fn trigger_is_cancelled_by_the_flow_or_by_a_close_under_the_stop() {
    use FlowState::*;
    assert_eq!(
        evaluate_trigger(&zone(), &[d(Accumulating, 970.0, 965.0)]),
        Trigger::Cancelled(1),
        "close under 980"
    );
    assert_eq!(
        evaluate_trigger(
            &zone(),
            &[d(Accumulating, 980.0, 970.0), d(Accumulating, 1012.0, 1008.0)]
        ),
        Trigger::Triggered(2),
        "980 is not under the stop"
    );
    assert_eq!(
        evaluate_trigger(
            &zone(),
            &[d(Accumulating, 1001.0, 995.0), d(Distributing, 1012.0, 1008.0)]
        ),
        Trigger::Cancelled(2)
    );
    // cancellation is checked before the trigger on the same session
    assert_eq!(
        evaluate_trigger(&zone(), &[d(Wash, 1012.0, 1008.0)]),
        Trigger::Cancelled(1)
    );
    // an unknown or neutral flow does not cancel
    assert_eq!(
        evaluate_trigger(&zone(), &[d(Unknown, 1012.0, 1008.0)]),
        Trigger::Triggered(1)
    );
    assert_eq!(
        evaluate_trigger(&zone(), &[d(Neutral, 1012.0, 1008.0)]),
        Trigger::Triggered(1)
    );
}

#[test]
fn sessions_after_the_fifth_are_ignored() {
    use FlowState::Accumulating as A;
    let mut days: Vec<DayObs> = (0..5).map(|_| d(A, 1100.0, 1090.0)).collect();
    days.push(d(A, 1012.0, 1008.0)); // a sixth session that would have triggered
    assert_eq!(evaluate_trigger(&zone(), &days), Trigger::Expired);
}
