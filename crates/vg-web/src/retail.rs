//! Brokers tab "Retail flow": the retail-app brokers' net per stock over the last 15 sessions of the complete broker table. Same rules as
//! production `retailflow.py`. Who traded, not why and not what happens next. Pure functions; SQL is in `app.rs`.

use std::collections::BTreeMap;

pub const WINDOW: usize = 15;
pub const MIN_SESSIONS: usize = 10;
pub const MIN_AVG_VALUE: f64 = 1e9;
pub const MIN_SHARE: f64 = 0.05;
pub const MIN_NET_IDR: f64 = 50e9;

/// One stock on one session: retail bought/sold (rupiah and shares) and the traded value (every broker's bought value).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Day {
    pub ticker: String,
    pub session: String,
    pub buy: f64,
    pub sell: f64,
    pub buy_vol: f64,
    pub sell_vol: f64,
    pub value: f64,
}

/// The price figures of one stock over the window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Price {
    /// Reference price before the first session, and the last close.
    pub before: Option<f64>,
    pub now: Option<f64>,
    /// Change chained from each day's close / reference price, so a split inside the window is not a jump.
    pub change: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub ticker: String,
    pub net: f64,
    pub share: f64,
    pub buy: f64,
    pub sell: f64,
    pub value: f64,
    pub days: usize,
    pub sold_days: usize,
    pub bought_days: usize,
    pub last_net: f64,
    pub last_day: String,
    pub avg_buy: Option<f64>,
    pub avg_sell: Option<f64>,
    pub price: Price,
    /// The last close against the retail average price of the side the stock is listed on.
    pub vs_avg: Option<f64>,
    /// Listed by the rupiah rule only (the share is below the minimum).
    pub rupiah_only: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Built {
    pub sell: Vec<Row>,
    pub buy: Vec<Row>,
    pub n_stocks: usize,
    /// Left out: data on too few sessions, or too little traded.
    pub thin: usize,
    pub small: usize,
}

pub fn valid_sort(raw: Option<&str>) -> &'static str {
    match raw {
        Some("share") => "share",
        _ => "rp",
    }
}

/// `n_days` is how many sessions the window really has; `prices` is keyed by ticker.
pub fn build(days: &[Day], n_days: usize, prices: &BTreeMap<String, Price>, sort: &str) -> Built {
    let mut per: BTreeMap<&str, Vec<&Day>> = BTreeMap::new();
    for d in days {
        per.entry(&d.ticker).or_default().push(d);
    }
    let mut out = Built::default();
    let need = MIN_SESSIONS.min(n_days);
    for (ticker, mut ds) in per {
        out.n_stocks += 1;
        if ds.len() < need {
            out.thin += 1;
            continue;
        }
        ds.sort_by(|a, b| a.session.cmp(&b.session));
        let sum = |f: fn(&Day) -> f64| ds.iter().map(|d| f(d)).sum::<f64>();
        let value = sum(|d| d.value);
        if value == 0.0 || value / (ds.len() as f64) < MIN_AVG_VALUE {
            out.small += 1;
            continue;
        }
        let (buy, sell) = (sum(|d| d.buy), sum(|d| d.sell));
        let (net, share) = (buy - sell, (buy - sell) / value);
        let selling = share <= -MIN_SHARE || net <= -MIN_NET_IDR;
        if !selling && !(share >= MIN_SHARE || net >= MIN_NET_IDR) {
            continue;
        }
        let ratio = |a: f64, b: f64| (b != 0.0).then(|| a / b);
        let avg_buy = ratio(buy, sum(|d| d.buy_vol));
        let avg_sell = ratio(sell, sum(|d| d.sell_vol));
        let price = prices.get(ticker).copied().unwrap_or_default();
        let side_avg = if net < 0.0 {
            avg_sell
        } else if net > 0.0 {
            avg_buy
        } else {
            None
        };
        let vs_avg = match (price.now, side_avg) {
            (Some(n), Some(a)) if n != 0.0 && a != 0.0 => Some(n / a - 1.0),
            _ => None,
        };
        let last = ds[ds.len() - 1];
        let row = Row {
            ticker: ticker.to_string(),
            net,
            share,
            buy,
            sell,
            value,
            days: ds.len(),
            sold_days: ds.iter().filter(|d| d.buy < d.sell).count(),
            bought_days: ds.iter().filter(|d| d.buy > d.sell).count(),
            last_net: last.buy - last.sell,
            last_day: last.session.clone(),
            avg_buy,
            avg_sell,
            price,
            vs_avg,
            rupiah_only: share.abs() < MIN_SHARE,
        };
        if selling {
            out.sell.push(row);
        } else {
            out.buy.push(row);
        }
    }
    let key = |r: &Row| {
        if sort == "share" {
            r.share.abs()
        } else {
            r.net.abs()
        }
    };
    for side in [&mut out.sell, &mut out.buy] {
        side.sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.ticker.cmp(&b.ticker)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` equal sessions of one stock.
    fn days(t: &str, n: usize, buy: f64, sell: f64, value: f64) -> Vec<Day> {
        (1..=n)
            .map(|i| Day {
                ticker: t.into(),
                session: format!("2026-12-{i:02}"),
                buy,
                sell,
                buy_vol: buy / 100.0,
                sell_vol: sell / 200.0,
                value,
            })
            .collect()
    }

    fn run(d: Vec<Day>, sort: &str) -> Built {
        build(&d, 15, &BTreeMap::new(), sort)
    }

    fn names(r: &[Row]) -> Vec<&str> {
        r.iter().map(|x| x.ticker.as_str()).collect()
    }

    #[test]
    fn thin_and_small_stocks_are_counted_not_listed() {
        let mut d = days("AAAA", 9, 2e9, 0.0, 10e9);
        d.extend(days("BBBB", 10, 0.5e9, 0.0, 0.9e9));
        d.extend(days("CCCC", 10, 0.5e9, 0.0, 1e9));
        let b = run(d, "rp");
        assert_eq!((b.n_stocks, b.thin, b.small), (3, 1, 1));
        assert_eq!(names(&b.buy), ["CCCC"]);
    }

    #[test]
    fn listed_by_share_or_by_rupiah_and_sorted_either_way() {
        let mut d = days("BIGG", 10, 0.0, 6e9, 1000e9); // -60B net, -0.6%: rupiah rule
        d.extend(days("SMAL", 10, 0.0, 1e9, 5e9)); // -10B net, -20%: share rule
        d.extend(days("NONE", 10, 0.1e9, 0.0, 10e9)); // 1%, 1B: neither
        let b = run(d.clone(), "rp");
        assert_eq!(names(&b.sell), ["BIGG", "SMAL"]);
        assert!(b.sell[0].rupiah_only && !b.sell[1].rupiah_only);
        assert_eq!(names(&run(d, "share").sell), ["SMAL", "BIGG"]);
    }

    #[test]
    fn averages_and_the_comparison_use_the_listed_side() {
        let price = Price {
            before: Some(90.0),
            now: Some(150.0),
            change: Some(0.1),
        };
        let prices = BTreeMap::from([("AAAA".to_string(), price)]);
        let b = build(&days("AAAA", 10, 1e9, 3e9, 10e9), 15, &prices, "rp");
        let r = &b.sell[0];
        assert_eq!((r.avg_buy, r.avg_sell), (Some(100.0), Some(200.0)));
        assert!((r.vs_avg.unwrap() + 0.25).abs() < 1e-12); // 150 against the selling average 200
        assert_eq!((r.sold_days, r.bought_days, r.days), (10, 0, 10));
        assert_eq!((r.last_day.as_str(), r.last_net), ("2026-12-10", -2e9));
    }

    #[test]
    fn a_short_history_lowers_the_session_need() {
        let b = build(&days("AAAA", 3, 2e9, 0.0, 10e9), 3, &BTreeMap::new(), "rp");
        assert_eq!(names(&b.buy), ["AAAA"]);
        assert_eq!(valid_sort(Some("share")), "share");
        assert_eq!(valid_sort(Some("x")), "rp");
    }
}
