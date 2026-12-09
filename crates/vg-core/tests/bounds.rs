//! Cases of `tests/test_broker_bounds.py` (the parser and archive tests there are not part of vg-core).

mod common;

use std::collections::BTreeSet;

use common::*;
use vg_core::cohort::bounds::DEPTH;
use vg_core::{cohort_net_bounds, group_net_bounds, roundtrip_floor, BrokerLevelInput};

fn set(codes: &[&'static str]) -> BTreeSet<&'static str> {
    codes.iter().copied().collect()
}

fn cohort() -> BTreeSet<&'static str> {
    set(&["F1", "F2", "F3"])
}

#[test]
fn none_without_a_ladder() {
    assert_eq!(cohort_net_bounds(&[flow("F1", 100.0, 10.0)], &[], &cohort()), None);
}

#[test]
fn exact_when_ladders_are_not_full() {
    let levels = [buy("F1", 100.0), sell("F1", 30.0), sell("F2", 50.0), buy("X", 70.0)];
    let b = cohort_net_bounds(&[], &levels, &cohort()).unwrap();
    assert_eq!((b.lo, b.hi), (20.0, 20.0));
    assert_eq!((b.cut_buy, b.cut_sell), (0.0, 0.0));
}

#[test]
fn full_ladder_widens_by_the_cutoff_only_for_unseen_sides() {
    let mut levels = ladder(buy, "Z", 1000.0, DEPTH - 1);
    levels.push(buy("F1", 976.0));
    levels.extend(ladder(sell, "Y", 900.0, DEPTH));
    let (cut_buy, cut_sell) = (976.0, 900.0 - (DEPTH - 1) as f64);
    let b = cohort_net_bounds(&[], &levels, &cohort()).unwrap();
    assert_eq!((b.cut_buy, b.cut_sell), (cut_buy, cut_sell));
    close(b.lo, 976.0 - cut_sell - 2.0 * cut_sell);
    close(b.hi, 976.0 + 2.0 * cut_buy);
}

#[test]
fn net_buyer_rows_fill_gaps_with_exact_values() {
    let mut levels = ladder(buy, "Z", 500.0, DEPTH);
    levels.extend(ladder(sell, "Y", 400.0, DEPTH));
    let only_ladder = cohort_net_bounds(&[], &levels, &set(&["F1"])).unwrap();
    let with_row = cohort_net_bounds(&[flow("F1", 80.0, 60.0)], &levels, &set(&["F1"])).unwrap();
    assert_eq!((with_row.lo, with_row.hi), (20.0, 20.0));
    assert!(only_ladder.width() > with_row.width());
}

#[test]
fn buyers_only_sum_can_have_the_wrong_sign() {
    let flows = [flow("F1", 100.0, 40.0), flow("F2", 60.0, 20.0)];
    let levels = [
        sell("F3", 160.0),
        buy("F1", 100.0),
        buy("F2", 60.0),
        sell("F1", 40.0),
        sell("F2", 20.0),
    ];
    let b = cohort_net_bounds(&flows, &levels, &cohort()).unwrap();
    assert!(b.hi < 0.0);
}

fn all_visible() -> [BrokerLevelInput; 6] {
    [
        buy("AK", 100.0),
        sell("AK", 40.0),
        buy("YP", 30.0),
        sell("YP", 90.0),
        buy("ZZ", 20.0),
        sell("ZZ", 20.0),
    ]
}

#[test]
fn three_groups_cover_every_broker_and_add_up_to_zero() {
    let g = group_net_bounds(&[], &all_visible(), &set(&["AK"]), &set(&["YP"])).unwrap();
    assert_eq!(
        (g.foreign, g.retail, g.other),
        ((60.0, 60.0), (-60.0, -60.0), (0.0, 0.0))
    );
}

#[test]
fn other_is_the_complement_and_as_wide_as_the_other_two_added() {
    let mut levels = ladder(buy, "Z", 1000.0, DEPTH);
    levels.extend(ladder(sell, "Y", 900.0, DEPTH));
    let g = group_net_bounds(&[], &levels, &set(&["AK"]), &set(&["YP"])).unwrap();
    let (f, r, o) = (g.foreign, g.retail, g.other);
    close(o.0, -(f.1 + r.1));
    close(o.1, -(f.0 + r.0));
    close(o.1 - o.0, (f.1 - f.0) + (r.1 - r.0));
    assert!(f.0 <= f.1 && r.0 <= r.1 && o.0 <= o.1);
}

#[test]
fn group_bounds_none_without_a_ladder() {
    assert_eq!(
        group_net_bounds(&[flow("AK", 100.0, 10.0)], &[], &set(&["AK"]), &set(&["YP"])),
        None
    );
}

#[test]
fn roundtrip_floor_is_the_smaller_side_of_each_fully_visible_broker() {
    assert_eq!(roundtrip_floor(&[], &all_visible()), Some(90.0));
}

#[test]
fn roundtrip_floor_ignores_one_sided_brokers_and_needs_a_ladder() {
    let levels = [buy("AK", 100.0), sell("YP", 90.0)];
    assert_eq!(roundtrip_floor(&[], &levels), Some(0.0));
    assert_eq!(roundtrip_floor(&[flow("AK", 100.0, 10.0)], &[]), None);
    assert_eq!(roundtrip_floor(&[flow("AK", 100.0, 10.0)], &levels), Some(10.0));
}
