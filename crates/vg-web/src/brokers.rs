//! Stocks where one broker bought, or sold, more than half of the session's traded value. Same rules as the production page `dominant.py`:
//! complete broker tables only (bought and sold totals within 1%), the day's value is the sum of what every broker bought, a share must be
//! strictly above 50%. Pure functions over rows; the database part is in `app.rs`. Descriptive only: Not tested as a signal.

/// Largest difference between the bought and the sold total for a stock-day to count as complete (share of the bought total).
pub const COMPLETE_TOLERANCE: f64 = 0.01;
/// A broker must hold MORE than this share of a side; exactly half is not marked.
pub const DOMINANT_SHARE: f64 = 0.50;
pub const LIQUID_VALUE: f64 = 5_000_000_000.0;
/// Minimum day values offered, in rupiah; the first listed is the default.
pub const MIN_VALUES: [(u64, &str); 4] = [
    (1_000_000_000, "Rp1B+"),
    (0, "All"),
    (100_000_000, "Rp100M+"),
    (5_000_000_000, "Rp5B+ (liquid)"),
];

/// One broker row of one stock-day: (ticker, broker code, bought value, sold value).
pub type FlowRow = (String, String, f64, f64);

#[derive(Debug, Clone, PartialEq)]
pub struct Stock {
    pub ticker: String,
    /// Sum of what every broker bought.
    pub value: f64,
    pub buyer: String,
    pub buy_val: f64,
    pub buy_share: f64,
    /// The top buyer's share of the sold side.
    pub buyer_sell_share: f64,
    pub seller: String,
    pub sell_val: f64,
    pub sell_share: f64,
    /// The top seller's share of the bought side.
    pub seller_buy_share: f64,
}

/// Per complete stock-day: the day's value, the biggest buyer and seller with their shares. Returns (stocks, stock-days left out as incomplete).
/// Ties on value go to the larger broker code, as in production.
pub fn shape(rows: &[FlowRow]) -> (Vec<Stock>, usize) {
    let mut per: std::collections::BTreeMap<&str, Vec<(&str, f64, f64)>> = std::collections::BTreeMap::new();
    for (t, c, b, s) in rows {
        per.entry(t.as_str()).or_default().push((
            c.as_str(),
            if b.is_finite() { *b } else { 0.0 },
            if s.is_finite() { *s } else { 0.0 },
        ));
    }
    let (mut out, mut incomplete) = (Vec::new(), 0usize);
    for (ticker, brokers) in per {
        let tb: f64 = brokers.iter().map(|x| x.1).sum();
        let ts: f64 = brokers.iter().map(|x| x.2).sum();
        if tb <= 0.0 || (tb - ts).abs() > COMPLETE_TOLERANCE * tb {
            incomplete += 1;
            continue;
        }
        let buyer = brokers
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)))
            .expect("non-empty");
        let seller = brokers
            .iter()
            .max_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(b.0)))
            .expect("non-empty");
        out.push(Stock {
            ticker: ticker.to_string(),
            value: tb,
            buyer: buyer.0.to_string(),
            buy_val: buyer.1,
            buy_share: buyer.1 / tb,
            buyer_sell_share: if ts > 0.0 { buyer.2 / ts } else { 0.0 },
            seller: seller.0.to_string(),
            sell_val: seller.2,
            sell_share: if ts > 0.0 { seller.2 / ts } else { 0.0 },
            seller_buy_share: seller.1 / tb,
        });
    }
    (out, incomplete)
}

/// Stocks above the minimum value, split into buy-dominated and sell-dominated, each by share then value (largest first), then ticker.
pub fn dominant(stocks: &[Stock], min_value: f64) -> (Vec<&Stock>, Vec<&Stock>) {
    let shown = || stocks.iter().filter(move |s| s.value >= min_value);
    let order = |a: &&Stock, b: &&Stock, sa: f64, sb: f64| {
        sb.total_cmp(&sa)
            .then(b.value.total_cmp(&a.value))
            .then(a.ticker.cmp(&b.ticker))
    };
    let mut buys: Vec<&Stock> = shown().filter(|s| s.buy_share > DOMINANT_SHARE).collect();
    buys.sort_by(|a, b| order(a, b, a.buy_share, b.buy_share));
    let mut sells: Vec<&Stock> = shown().filter(|s| s.sell_share > DOMINANT_SHARE).collect();
    sells.sort_by(|a, b| order(a, b, a.sell_share, b.sell_share));
    (buys, sells)
}

pub fn valid_min_value(raw: Option<&str>) -> u64 {
    raw.and_then(|r| r.parse::<u64>().ok())
        .filter(|v| MIN_VALUES.iter().any(|m| m.0 == *v))
        .unwrap_or(MIN_VALUES[0].0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(t: &str, c: &str, b: f64, s: f64) -> FlowRow {
        (t.into(), c.into(), b, s)
    }

    #[test]
    fn a_broker_above_half_is_dominant_and_exactly_half_is_not() {
        let rows = vec![
            r("AAA", "X1", 60.0, 10.0),
            r("AAA", "X2", 40.0, 90.0),
            r("BBB", "X1", 50.0, 50.0),
            r("BBB", "X2", 50.0, 50.0),
        ];
        let (st, inc) = shape(&rows);
        assert_eq!(inc, 0);
        let (buys, sells) = dominant(&st, 0.0);
        assert_eq!(buys.iter().map(|s| s.ticker.as_str()).collect::<Vec<_>>(), ["AAA"]);
        assert_eq!(sells.iter().map(|s| s.ticker.as_str()).collect::<Vec<_>>(), ["AAA"]);
        assert!((st[0].buy_share - 0.6).abs() < 1e-12 && (st[0].buyer_sell_share - 0.1).abs() < 1e-12);
    }

    #[test]
    fn incomplete_tables_are_left_out_and_counted() {
        let rows = vec![
            r("AAA", "X1", 100.0, 10.0),
            r("BBB", "X1", 100.0, 100.5),
            r("CCC", "X1", 0.0, 0.0),
        ];
        let (st, inc) = shape(&rows);
        assert_eq!(st.iter().map(|s| s.ticker.as_str()).collect::<Vec<_>>(), ["BBB"]); // within 1%
        assert_eq!(inc, 2);
    }

    #[test]
    fn ties_go_to_the_larger_code_and_min_value_filters() {
        let rows = vec![r("AAA", "B1", 50.0, 50.0), r("AAA", "B2", 50.0, 50.0)];
        let (st, _) = shape(&rows);
        assert_eq!(st[0].buyer, "B2");
        assert!(dominant(&st, 1000.0).0.is_empty());
    }

    #[test]
    fn non_finite_numbers_count_as_zero() {
        let (st, inc) = shape(&[r("AAA", "X", f64::NAN, 1.0), r("AAA", "Y", 10.0, f64::INFINITY)]);
        assert_eq!(inc + st.len(), 1);
    }

    #[test]
    fn sorted_by_share_then_value() {
        let rows = vec![
            r("AAA", "X", 70.0, 70.0),
            r("AAA", "Y", 30.0, 30.0),
            r("BBB", "X", 900.0, 900.0),
            r("BBB", "Y", 100.0, 100.0),
            r("CCC", "X", 80.0, 80.0),
            r("CCC", "Y", 20.0, 20.0),
        ];
        let (st, _) = shape(&rows);
        let (buys, _) = dominant(&st, 0.0);
        assert_eq!(
            buys.iter().map(|s| s.ticker.as_str()).collect::<Vec<_>>(),
            ["BBB", "CCC", "AAA"]
        ); // 0.9, 0.8, 0.7
    }

    #[test]
    fn min_value_choice_is_whitelisted() {
        assert_eq!(valid_min_value(None), 1_000_000_000);
        assert_eq!(valid_min_value(Some("0")), 0);
        assert_eq!(valid_min_value(Some("5000000000")), 5_000_000_000);
        assert_eq!(valid_min_value(Some("7")), 1_000_000_000);
        assert_eq!(valid_min_value(Some("-1")), 1_000_000_000);
    }
}
