//! D.4 and D.5 for arm B setups: what happened to each setup after the signal. DESCRIPTIVE and `Not tested`; not part of the primary questions (F.1).
//! Derived after the fact from the append-only snapshot and the prices, so nothing is written for it (decision D-020).
//! D.4 is the frozen `vg_core::setup::evaluate_trigger`. D.5: after a trigger, finish at the first of: low <= stop; high >= 2R target; 20 sessions.
//! A session that touches both counts as the stop. `LATE_MARKUP` trailing does not apply: a B signal is never `LATE_MARKUP`.

use std::collections::BTreeMap;

use vg_core::setup::{evaluate_trigger, DayObs, EntryZone, FlowState, Trigger, VALID_SESSIONS};
use vg_core::{Bar, Date};

/// Sessions after the trigger session during which D.5 watches the position.
pub const POST_TRIGGER_SESSIONS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Post {
    /// Entry VWAP (session s+1) not known yet, or the 20 sessions are not over and neither level was touched.
    Open,
    Stop(usize),
    Target(usize),
    /// 20 sessions passed; result at the close of the last one.
    Time,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Life {
    Pending,
    Cancelled(usize),
    Expired,
    /// Triggered on session `n` after the signal; `r` = result in R multiples once D.5 has finished.
    Triggered {
        n: usize,
        post: Post,
        r: Option<f64>,
    },
}

pub fn zone_from(lower: f64, upper: f64, mid: f64, stop: f64) -> EntryZone {
    let r = mid - stop;
    EntryZone {
        lower,
        upper,
        mid,
        stop,
        r,
        target_1r: mid + r,
        target_2r: mid + 2.0 * r,
    }
}

/// `i` = index of the signal day in `cal`. `flow` = the recorded flow state of this ticker on later sessions (missing = unknown).
pub fn lifecycle(
    zone: &EntryZone,
    i: usize,
    cal: &[Date],
    bars: &BTreeMap<Date, Bar>,
    flow: &BTreeMap<Date, FlowState>,
) -> Life {
    let obs: Vec<DayObs> = (1..=VALID_SESSIONS)
        .map_while(|k| {
            let d = cal.get(i + k)?;
            let b = bars.get(d)?;
            Some(DayObs {
                flow: flow.get(d).copied().unwrap_or(FlowState::Unknown),
                close: b.close?,
                low: b.low?,
            })
        })
        .collect();
    match evaluate_trigger(zone, &obs) {
        Trigger::Pending => Life::Pending,
        Trigger::Expired => Life::Expired,
        Trigger::Cancelled(n) => Life::Cancelled(n),
        Trigger::Triggered(n) => {
            let s = i + n;
            let entry = cal
                .get(s + 1)
                .and_then(|d| bars.get(d))
                .and_then(|b| Some(b.value? / b.volume.filter(|v| *v > 0.0)?));
            let Some(entry) = entry else {
                return Life::Triggered {
                    n,
                    post: Post::Open,
                    r: None,
                };
            };
            for k in 1..=POST_TRIGGER_SESSIONS {
                let Some((low, high, close)) = cal
                    .get(s + k)
                    .and_then(|d| bars.get(d))
                    .and_then(|b| Some((b.low?, b.high?, b.close?)))
                else {
                    return Life::Triggered {
                        n,
                        post: Post::Open,
                        r: None,
                    };
                };
                let r = |exit: f64| Some((exit - entry) / zone.r);
                if low <= zone.stop {
                    return Life::Triggered {
                        n,
                        post: Post::Stop(k),
                        r: r(zone.stop),
                    };
                }
                if high >= zone.target_2r {
                    return Life::Triggered {
                        n,
                        post: Post::Target(k),
                        r: r(zone.target_2r),
                    };
                }
                if k == POST_TRIGGER_SESSIONS {
                    return Life::Triggered {
                        n,
                        post: Post::Time,
                        r: r(close),
                    };
                }
            }
            unreachable!("the loop returns on its last iteration")
        }
    }
}

/// Summary lines for a set of setups.
pub fn summary(lives: &[Life]) -> String {
    let (mut pending, mut cancelled, mut expired) = (0, 0, 0);
    let (mut trig, mut open, mut stop, mut target, mut time) = (0, 0, 0, 0, 0);
    let mut rs = Vec::new();
    for l in lives {
        match l {
            Life::Pending => pending += 1,
            Life::Cancelled(_) => cancelled += 1,
            Life::Expired => expired += 1,
            Life::Triggered { post, r, .. } => {
                trig += 1;
                match post {
                    Post::Open => open += 1,
                    Post::Stop(_) => stop += 1,
                    Post::Target(_) => target += 1,
                    Post::Time => time += 1,
                }
                rs.extend(r);
            }
        }
    }
    let mean = if rs.is_empty() {
        "-".to_string()
    } else {
        format!("{:+.2}R", rs.iter().sum::<f64>() / rs.len() as f64)
    };
    format!(
        "B setups {}: pending {pending}, cancelled {cancelled}, expired {expired}, triggered {trig} (still open {open}; stop {stop}, target 2R {target}, 20 sessions {time}); mean result of finished positions {mean} over {}. Descriptive, Not tested; the stop is assumed filled at its level.",
        lives.len(),
        rs.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal(n: usize) -> Vec<Date> {
        (0..n).map(|k| Date::new(2026, 1, 1 + k as u8)).collect()
    }

    fn bar(low: f64, high: f64, close: f64) -> Bar {
        Bar {
            low: Some(low),
            high: Some(high),
            close: Some(close),
            volume: Some(1000.0),
            value: Some(close * 1000.0),
            ..Bar::default()
        }
    }

    // zone 100..104, mid 102, stop 96 -> R = 6, 2R target = 114
    fn zone() -> EntryZone {
        zone_from(100.0, 104.0, 102.0, 96.0)
    }

    /// Sessions after the signal day 0: day 1 touches the zone and closes above mid (trigger), then `after` for the following sessions.
    fn run(after: &[(f64, f64, f64)]) -> Life {
        let cal = cal(40);
        let mut bars = BTreeMap::new();
        bars.insert(cal[1], bar(103.0, 106.0, 105.0)); // low <= 104 and close > 102
        for (k, (l, h, c)) in after.iter().enumerate() {
            bars.insert(cal[2 + k], bar(*l, *h, *c));
        }
        lifecycle(&zone(), 0, &cal, &bars, &BTreeMap::new())
    }

    #[test]
    fn stop_wins_when_both_levels_are_touched_on_one_session() {
        let l = run(&[(105.0, 106.0, 105.0), (95.0, 115.0, 100.0)]); // entry VWAP 105 (session 2), session 3 touches both
        assert!(
            matches!(l, Life::Triggered { n: 1, post: Post::Stop(2), r: Some(r) } if (r - (96.0 - 105.0) / 6.0).abs() < 1e-9),
            "{l:?}"
        );
    }

    #[test]
    fn target_is_reached() {
        let l = run(&[(105.0, 106.0, 105.0), (110.0, 114.5, 113.0)]);
        assert!(
            matches!(l, Life::Triggered { post: Post::Target(2), r: Some(r), .. } if (r - (114.0 - 105.0) / 6.0).abs() < 1e-9),
            "{l:?}"
        );
    }

    #[test]
    fn twenty_quiet_sessions_end_at_the_close() {
        let mut after = vec![(105.0, 106.0, 105.0)];
        after.extend(std::iter::repeat_n((104.0, 108.0, 107.0), 20));
        let l = run(&after);
        assert!(
            matches!(l, Life::Triggered { post: Post::Time, r: Some(r), .. } if (r - (107.0 - 105.0) / 6.0).abs() < 1e-9),
            "{l:?}"
        );
    }

    #[test]
    fn entry_not_known_yet_stays_open() {
        assert!(matches!(
            run(&[]),
            Life::Triggered {
                n: 1,
                post: Post::Open,
                r: None
            }
        ));
    }

    #[test]
    fn flow_turning_to_wash_cancels() {
        let cal = cal(40);
        let bars = BTreeMap::from([(cal[1], bar(103.0, 106.0, 105.0))]);
        let flow = BTreeMap::from([(cal[1], FlowState::Wash)]);
        assert_eq!(lifecycle(&zone(), 0, &cal, &bars, &flow), Life::Cancelled(1));
    }

    #[test]
    fn nothing_for_five_sessions_expires() {
        let cal = cal(40);
        let bars: BTreeMap<Date, Bar> = (1..=5).map(|k| (cal[k], bar(110.0, 112.0, 111.0))).collect(); // never back to the zone
        assert_eq!(lifecycle(&zone(), 0, &cal, &bars, &BTreeMap::new()), Life::Expired);
    }
}
