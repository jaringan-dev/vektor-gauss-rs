//! Screener: stocks ranked by foreign flow (IDX account domicile, `price_bars.foreign_buy_vol / foreign_sell_vol`) and by foreign and retail
//! broker net flow (`broker_flows_full`). Same rules as production `foreignflow.py` and `ranking.py`. Pure functions; SQL is in `app.rs`.
//! Descriptive only: who traded, not what happens next. Not tested as a signal.

pub const WINDOW: usize = 5;
pub const LIMIT: usize = 15;
pub const MIN_AVG_VALUE: f64 = 1e9;
pub const MIN_SHARE: f64 = 0.05;
pub const MIN_NET_IDR: f64 = 50e9;

/// One day of one stock from `price_bars`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bar {
    pub volume: Option<f64>,
    pub value: Option<f64>,
    pub fbuy: Option<f64>,
    pub fsell: Option<f64>,
}

/// Foreign net of a day in rupiah: (bought - sold shares) x the day's average price (engine `nff_idr`); 0 when a figure is missing.
pub fn nff_idr(b: &Bar) -> f64 {
    match (b.volume, b.value, b.fbuy, b.fsell) {
        (Some(vol), Some(val), Some(fb), Some(fs)) if vol != 0.0 => (fb - fs) * (val / vol),
        _ => 0.0,
    }
}

/// Foreign net over the window: None when any day has no bar at all (engine `wsum`).
pub fn window_net(bars: &[Option<Bar>]) -> Option<f64> {
    bars.iter().map(|b| b.as_ref().map(nff_idr)).sum::<Option<f64>>()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Win {
    pub ticker: String,
    pub net: f64,
    /// Traded value over the window days that have value > 0, and how many such days.
    pub val: f64,
    pub n: usize,
    pub close: Option<f64>,
    pub prev: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub ticker: String,
    pub net: f64,
    pub share: f64,
    pub close: Option<f64>,
    pub prev: Option<f64>,
}

impl Listed {
    /// The session's change against the reference price.
    pub fn day_change(&self) -> Option<f64> {
        match (self.close, self.prev) {
            (Some(c), Some(p)) if c != 0.0 && p != 0.0 => Some(c / p - 1.0),
            _ => None,
        }
    }
}

/// (buyers, sellers, count of buyers, count of sellers): listed when it traded at least `MIN_AVG_VALUE` a session on average and the net is
/// at least `MIN_SHARE` of the traded value or at least `MIN_NET_IDR`; largest rupiah first, ties by ticker; each side cut to `limit`.
pub fn build(rows: &[Win], limit: usize) -> (Vec<Listed>, Vec<Listed>, usize, usize) {
    let (mut buy, mut sell) = (Vec::new(), Vec::new());
    for r in rows {
        if r.val <= 0.0 || r.n == 0 || r.val / (r.n as f64) < MIN_AVG_VALUE {
            continue;
        }
        let share = r.net / r.val;
        if share.abs() < MIN_SHARE && r.net.abs() < MIN_NET_IDR {
            continue;
        }
        let l = Listed {
            ticker: r.ticker.clone(),
            net: r.net,
            share,
            close: r.close,
            prev: r.prev,
        };
        if r.net > 0.0 {
            buy.push(l)
        } else if r.net < 0.0 {
            sell.push(l)
        }
    }
    buy.sort_by(|a, b| b.net.total_cmp(&a.net).then(a.ticker.cmp(&b.ticker)));
    sell.sort_by(|a, b| a.net.total_cmp(&b.net).then(a.ticker.cmp(&b.ticker)));
    let (nb, ns) = (buy.len(), sell.len());
    buy.truncate(limit);
    sell.truncate(limit);
    (buy, sell, nb, ns)
}

/// One stock's broker nets over a window: (ticker, distinct days with a complete table, foreign net, retail net).
pub type BrokerNet = (String, usize, f64, f64);

/// (stocks ranked from, top rows) for one list: only stocks with a complete table on all `n_days` days; buyers keep net buyers only,
/// sellers net sellers only, largest first, ties by ticker.
pub fn rank(
    nets: &[BrokerNet],
    retail: bool,
    buying: bool,
    n_days: usize,
    limit: usize,
) -> (usize, Vec<(String, f64)>) {
    let full: Vec<(&String, f64)> = nets
        .iter()
        .filter(|r| r.1 == n_days)
        .map(|r| (&r.0, if retail { r.3 } else { r.2 }))
        .collect();
    let mut side: Vec<(String, f64)> = full
        .iter()
        .filter(|(_, v)| if buying { *v > 0.0 } else { *v < 0.0 })
        .map(|(t, v)| ((*t).clone(), *v))
        .collect();
    side.sort_by(|a, b| {
        if buying {
            b.1.total_cmp(&a.1)
        } else {
            a.1.total_cmp(&b.1)
        }
        .then(a.0.cmp(&b.0))
    });
    side.truncate(limit);
    (full.len(), side)
}

pub fn valid_horizon(raw: Option<&str>) -> &'static str {
    match raw {
        Some("1d") => "1d",
        _ => "5d",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(vol: f64, val: f64, fb: f64, fs: f64) -> Option<Bar> {
        Some(Bar {
            volume: Some(vol),
            value: Some(val),
            fbuy: Some(fb),
            fsell: Some(fs),
        })
    }

    #[test]
    fn nff_is_net_shares_times_average_price() {
        assert_eq!(nff_idr(&bar(100.0, 5000.0, 30.0, 10.0).unwrap()), 1000.0); // 20 shares x 50
        assert_eq!(
            nff_idr(&Bar {
                volume: Some(0.0),
                value: Some(0.0),
                fbuy: Some(1.0),
                fsell: Some(0.0)
            }),
            0.0
        );
        assert_eq!(
            nff_idr(&Bar {
                volume: Some(10.0),
                value: Some(10.0),
                fbuy: None,
                fsell: Some(0.0)
            }),
            0.0
        );
    }

    #[test]
    fn window_needs_every_day() {
        let b = bar(100.0, 5000.0, 30.0, 10.0);
        assert_eq!(window_net(&[b, b]), Some(2000.0));
        assert_eq!(window_net(&[b, None]), None);
    }

    fn win(t: &str, net: f64, val: f64, n: usize) -> Win {
        Win {
            ticker: t.into(),
            net,
            val,
            n,
            close: Some(110.0),
            prev: Some(100.0),
        }
    }

    #[test]
    fn listing_rules() {
        let rows = vec![
            win("AAA", 6e9, 100e9, 5),   // 6% of value, avg 20B: listed
            win("BBB", 4e9, 100e9, 5),   // 4% and under 50B: out
            win("CCC", 60e9, 5000e9, 5), // 1.2% but over 50B: listed
            win("DDD", 9e9, 5e9, 5),     // avg value 1B? 5B/5 = 1B: listed (exactly the minimum)
            win("EEE", 9e9, 4e9, 5),     // avg 0.8B: out
            win("FFF", -8e9, 100e9, 5),
            win("ZZZ", 6e9, 100e9, 5),
        ];
        let (b, s, nb, ns) = build(&rows, 3);
        assert_eq!((nb, ns), (4, 1));
        assert_eq!(
            b.iter().map(|x| x.ticker.as_str()).collect::<Vec<_>>(),
            ["CCC", "DDD", "AAA"]
        ); // 60B, 9B, 6B (AAA before ZZZ on the tie)
        assert_eq!(s[0].ticker, "FFF");
        assert!((b[2].day_change().unwrap() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn broker_rank_needs_all_days_and_orders_both_ways() {
        let nets: Vec<BrokerNet> = vec![
            ("A".into(), 5, 10.0, -1.0),
            ("B".into(), 5, 30.0, -9.0),
            ("C".into(), 4, 99.0, -99.0),
            ("D".into(), 5, -7.0, 4.0),
            ("E".into(), 5, 30.0, 0.0),
        ];
        let (n, buyers) = rank(&nets, false, true, 5, 2);
        assert_eq!(n, 4);
        assert_eq!(buyers, vec![("B".to_string(), 30.0), ("E".to_string(), 30.0)]);
        let (_, sellers) = rank(&nets, true, false, 5, 5);
        assert_eq!(sellers, vec![("B".to_string(), -9.0), ("A".to_string(), -1.0)]);
        assert_eq!(valid_horizon(Some("1d")), "1d");
        assert_eq!(valid_horizon(Some("x")), "5d");
    }
}
