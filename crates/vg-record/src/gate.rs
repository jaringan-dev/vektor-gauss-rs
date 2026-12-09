//! Is the session's data complete enough to record? A day recorded from half-arrived data cannot be corrected later (the tables are append-only),
//! so the gate is strict and a late day is better than a wrong one.

/// Row counts the gate looks at. `*_prev` are for the previous trading session.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub in_calendar: bool,
    pub bars: usize,
    pub bars_prev: usize,
    /// Tickers with a stored `bpi3` on the session (signal_components).
    pub flow: usize,
    pub flow_prev: usize,
    /// Tickers with buyer ranks 1..3 in `broker_levels` on the session.
    pub buyers: usize,
    pub buyers_prev: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    Ready,
    /// Not a trading day: nothing to record, not a failure.
    NotATradingDay,
    Wait(String),
}

fn short(today: usize, prev: usize) -> bool {
    // below 90% of the previous session
    today * 10 < prev * 9
}

pub fn decide(c: &Counts) -> Gate {
    if !c.in_calendar {
        return Gate::NotATradingDay;
    }
    for (name, today, prev) in [
        ("price_bars", c.bars, c.bars_prev),
        ("signal_components (bpi3)", c.flow, c.flow_prev),
        ("broker_levels (buyers)", c.buyers, c.buyers_prev),
    ] {
        if today == 0 {
            return Gate::Wait(format!("{name}: no rows yet"));
        }
        if short(today, prev) {
            return Gate::Wait(format!(
                "{name}: {today} rows, under 90% of the previous session ({prev})"
            ));
        }
    }
    Gate::Ready
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Counts {
        Counts {
            in_calendar: true,
            bars: 950,
            bars_prev: 955,
            flow: 700,
            flow_prev: 690,
            buyers: 940,
            buyers_prev: 945,
        }
    }

    #[test]
    fn complete_day_is_ready() {
        assert_eq!(decide(&full()), Gate::Ready);
    }

    #[test]
    fn missing_or_partial_tables_wait() {
        assert!(matches!(decide(&Counts { flow: 0, ..full() }), Gate::Wait(_)));
        assert!(matches!(decide(&Counts { bars: 800, ..full() }), Gate::Wait(_)));
        assert!(matches!(decide(&Counts { buyers: 100, ..full() }), Gate::Wait(_)));
    }

    #[test]
    fn exactly_ninety_percent_is_enough() {
        assert_eq!(
            decide(&Counts {
                bars: 900,
                bars_prev: 1000,
                ..full()
            }),
            Gate::Ready
        );
        assert!(matches!(
            decide(&Counts {
                bars: 899,
                bars_prev: 1000,
                ..full()
            }),
            Gate::Wait(_)
        ));
    }

    #[test]
    fn a_holiday_is_not_a_failure() {
        assert_eq!(
            decide(&Counts {
                in_calendar: false,
                ..full()
            }),
            Gate::NotATradingDay
        );
    }
}
