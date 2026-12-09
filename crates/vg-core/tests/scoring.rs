//! Cases of `tests/test_scoring.py`. The read-only SQL test has no counterpart: vg-core has no database.

mod common;

use common::*;
use vg_core::cohort::brokers::{retail_brokers, RETAIL_BROKERS};
use vg_core::{
    aggressor_ratio, bandar_power, evaluate_session, foreign_bound_cohort, foreign_institutions,
    net_buyer_concentration, retail_divergence, BrokerFlowInput, BrokerLevelInput, Date, DivergenceState,
    DoneLevelInput, RetailDivergence, SessionMarketContext,
};

const DAY: Date = Date::new(2026, 11, 5);

type Rows<'a> = Vec<(&'a str, Option<f64>)>;

fn rows<'a>(pairs: &[(&'a str, f64)]) -> Rows<'a> {
    pairs.iter().map(|&(c, v)| (c, Some(v))).collect()
}

fn buys() -> Rows<'static> {
    rows(&[
        ("A", 40.0),
        ("B", 30.0),
        ("C", 10.0),
        ("D", 5.0),
        ("E", 5.0),
        ("F", 1.0),
    ])
}

fn sells() -> Rows<'static> {
    rows(&[("X", 30.0), ("Y", 20.0), ("Z", 10.0), ("W", 5.0)])
}

#[test]
fn bandar_power_shares_and_index() {
    let b = bandar_power(&buys(), &sells(), Some(100.0)).unwrap();
    for (got, want) in [
        (b.cr3_buy, 0.80),
        (b.cr5_buy, 0.90),
        (b.cr3_sell, 0.60),
        (b.cr5_sell, 0.65),
    ] {
        close(got, want);
    }
    close(b.bpi3, 0.20);
    close(b.bpi5, 0.25);
    assert_eq!((b.top_buyer.as_str(), b.top_seller.as_str(), b.overlap3), ("A", "X", 0));
    assert_eq!((b.n_buy_rungs, b.n_sell_rungs), (6, 4));
}

#[test]
fn bandar_power_is_order_independent_and_ignores_empty_values() {
    let all = buys();
    let shuffled = vec![
        all[3],
        all[0],
        ("G", None),
        all[5],
        all[2],
        all[1],
        all[4],
        ("H", Some(0.0)),
    ];
    let a = bandar_power(&shuffled, &sells(), Some(100.0)).unwrap();
    let b = bandar_power(&all, &sells(), Some(100.0)).unwrap();
    close(a.bpi3, b.bpi3);
    close(a.bpi5, b.bpi5);
    assert_eq!(
        (a.top_buyer, a.overlap3, a.n_buy_rungs),
        (b.top_buyer, b.overlap3, b.n_buy_rungs)
    );
}

#[test]
fn bandar_power_overlap_and_negative_index() {
    let b = bandar_power(&buys(), &rows(&[("A", 35.0), ("Y", 20.0), ("Z", 10.0)]), Some(100.0)).unwrap();
    assert_eq!((b.overlap3, b.top_seller.as_str()), (1, "A"));
    let n = bandar_power(
        &rows(&[("A", 10.0), ("B", 10.0)]),
        &rows(&[("X", 50.0), ("Y", 30.0)]),
        Some(100.0),
    )
    .unwrap();
    close(n.bpi3, 0.20 - 0.80);
}

#[test]
fn bandar_power_none_when_it_cannot_be_trusted() {
    assert_eq!(bandar_power(&[], &sells(), Some(100.0)), None);
    assert_eq!(bandar_power(&buys(), &[], Some(100.0)), None);
    assert_eq!(bandar_power(&buys(), &sells(), None), None);
    assert_eq!(bandar_power(&buys(), &sells(), Some(0.0)), None);
    assert_eq!(bandar_power(&buys(), &sells(), Some(50.0)), None); // units disagree
}

#[test]
fn net_buyer_concentration_counts_positive_nets_only() {
    let vals = [
        Some(50.0),
        Some(30.0),
        Some(10.0),
        Some(5.0),
        Some(5.0),
        Some(-20.0),
        None,
        Some(0.0),
    ];
    let n = net_buyer_concentration(vals).unwrap();
    close(n.cr1, 0.5);
    close(n.cr3, 0.9);
    close(n.cr5, 1.0);
    assert_eq!((n.n_net_buyers, n.total_net_buying), (5, 100.0));
    assert_eq!(net_buyer_concentration([Some(-5.0), None, Some(0.0)]), None);
}

fn trades() -> Vec<DoneLevelInput> {
    vec![
        done("RG", 100.0, Some(60.0), Some(30.0)),
        done("RG", 50.0, Some(20.0), Some(20.0)),
        done("NG", 1000.0, Some(1000.0), Some(0.0)),
    ]
}

#[test]
fn aggressor_ratio_uses_the_regular_board_unless_asked() {
    let a = aggressor_ratio(&trades(), &["RG"]).unwrap();
    assert_eq!(
        (a.qty, a.haka_qty, a.haki_qty, a.unclassified_qty),
        (150.0, 80.0, 50.0, 20.0)
    );
    close(a.haka_share.unwrap(), 80.0 / 130.0);
    close(a.ratio.unwrap(), 1.6);
    close(a.coverage, 130.0 / 150.0);
    assert_eq!((a.price_levels, a.boards), (2, vec!["RG".to_string()]));
    let both = aggressor_ratio(&trades(), &["RG", "NG"]).unwrap();
    assert_eq!((both.haka_qty, both.haki_qty), (1080.0, 50.0));
}

#[test]
fn aggressor_ratio_one_sided_missing_and_empty() {
    let only = aggressor_ratio(&[done("RG", 10.0, Some(10.0), Some(0.0))], &["RG"]).unwrap();
    assert_eq!((only.haka_share, only.ratio), (Some(1.0), None));
    let unflagged = aggressor_ratio(&[done("RG", 10.0, None, None)], &["RG"]).unwrap();
    assert_eq!(
        (unflagged.haka_share, unflagged.ratio, unflagged.coverage),
        (None, None, 0.0)
    );
    for rows in [
        vec![],
        vec![done("NG", 5.0, Some(5.0), Some(0.0))],
        vec![done("RG", 0.0, Some(0.0), Some(0.0))],
    ] {
        assert_eq!(aggressor_ratio(&rows, &["RG"]), None);
    }
}

const RETAIL: &str = "AG";
const INST: &str = "AI";

/// (buy, sell) per cohort; every broker is on both ladders, so the bounds are exact.
fn scenario(r: (f64, f64), i: (f64, f64), o: (f64, f64)) -> (Vec<BrokerFlowInput>, Vec<BrokerLevelInput>) {
    assert_eq!(r.0 + i.0 + o.0, r.1 + i.1 + o.1, "every buy needs a seller");
    let book = [(RETAIL, r), (INST, i), ("ZZ", o)];
    let flows = book.iter().map(|&(c, (b, s))| flow(c, b, s)).collect();
    let levels = book.iter().flat_map(|&(c, (b, s))| [buy(c, b), sell(c, s)]).collect();
    (flows, levels)
}

fn divergence(
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    dv: Option<f64>,
    band: f64,
) -> Option<RetailDivergence> {
    retail_divergence(flows, levels, dv, band, &retail_brokers(), &foreign_institutions())
}

#[test]
fn divergence_states_when_the_data_settles_it() {
    use DivergenceState::*;
    for (r, i, o, state) in [
        (
            (60.0, 20.0),
            (10.0, 40.0),
            (30.0, 40.0),
            RetailBuyingInstitutionsSelling,
        ),
        (
            (20.0, 60.0),
            (40.0, 10.0),
            (40.0, 30.0),
            RetailSellingInstitutionsBuying,
        ),
        ((60.0, 20.0), (30.0, 10.0), (10.0, 70.0), BothBuying),
        ((20.0, 60.0), (10.0, 30.0), (70.0, 10.0), BothSelling),
    ] {
        let (flows, levels) = scenario(r, i, o);
        assert_eq!(divergence(&flows, &levels, Some(100.0), 0.0).unwrap().state, state);
    }
}

#[test]
fn divergence_intervals_gap_complement_and_band() {
    let (flows, levels) = scenario((60.0, 20.0), (10.0, 40.0), (30.0, 40.0));
    let d = divergence(&flows, &levels, Some(100.0), 0.0).unwrap();
    assert_eq!(
        (d.retail, d.foreign_institutions, d.other),
        ((40.0, 40.0), (-30.0, -30.0), (-10.0, -10.0))
    );
    close(d.gap.0, -0.70);
    close(d.gap.1, -0.70);
    let at = |band| divergence(&flows, &levels, Some(100.0), band).unwrap().state;
    assert_eq!(at(0.25), DivergenceState::RetailBuyingInstitutionsSelling);
    assert_eq!(at(0.35), DivergenceState::Indeterminate);
}

#[test]
fn divergence_indeterminate_when_the_ladder_cuts_brokers_off() {
    let mut levels = ladder(buy, "B", 100.0, 25);
    levels.extend(ladder(sell, "S", 100.0, 25));
    let d = divergence(&[], &levels, Some(5000.0), 0.0).unwrap();
    assert_eq!(d.state, DivergenceState::Indeterminate);
    assert!(d.retail.0 < 0.0 && d.retail.1 > 0.0);
}

#[test]
fn divergence_none_without_ladder_or_day_value() {
    let (flows, levels) = scenario((60.0, 20.0), (10.0, 40.0), (30.0, 40.0));
    assert_eq!(divergence(&flows, &[], Some(100.0), 0.0), None);
    assert_eq!(divergence(&flows, &levels, None, 0.0), None);
    assert_eq!(divergence(&flows, &levels, Some(0.0), 0.0), None);
}

#[test]
fn cohorts_do_not_overlap() {
    assert!(foreign_institutions().iter().all(|c| !RETAIL_BROKERS.contains(c)));
}

#[test]
fn dormant_houses_leave_the_cohort_unless_seen() {
    let none = Default::default();
    assert!(foreign_bound_cohort(Date::new(2023, 10, 10), &none).contains("CS"));
    assert!(!foreign_bound_cohort(Date::new(2023, 10, 11), &none).contains("CS"));
    assert!(foreign_bound_cohort(DAY, &["CS"].into_iter().collect()).contains("CS"));
}

#[test]
fn evaluate_session_full_day() {
    let (flows, levels) = scenario((60.0, 20.0), (10.0, 40.0), (30.0, 40.0));
    let market = SessionMarketContext {
        session_date: DAY,
        day_value: Some(100.0),
    };
    let s = evaluate_session(market, &flows, &levels, &trades());
    assert_eq!(s.missing, Default::default());
    close(s.bandar.unwrap().cr3_buy, 1.0);
    assert_eq!(
        s.divergence.unwrap().state,
        DivergenceState::RetailBuyingInstitutionsSelling
    );
    close(s.aggressor.unwrap().ratio.unwrap(), 1.6);
    assert_eq!(s.net_buyers.unwrap().n_net_buyers, 1);
}

#[test]
fn evaluate_session_reports_why_a_measure_is_missing() {
    let market = SessionMarketContext {
        session_date: DAY,
        day_value: Some(100.0),
    };
    let s = evaluate_session(market, &[flow("YP", 10.0, 5.0)], &[], &[]);
    assert!(s.bandar.is_none() && s.divergence.is_none() && s.aggressor.is_none() && s.net_buyers.is_some());
    assert!(s.missing.bandar.unwrap().contains("ladder"));
    assert!(s.missing.divergence.unwrap().contains("ladder"));
    assert!(s.missing.aggressor.unwrap().contains("done_by_price"));

    let none = evaluate_session(
        SessionMarketContext {
            session_date: DAY,
            day_value: None,
        },
        &[],
        &[],
        &[],
    );
    assert!(none.missing.bandar.unwrap().contains("price_bars"));
    assert!(none.missing.net_buyers.is_some());
}
