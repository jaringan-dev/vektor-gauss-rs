//! Broker stalker: one broker, a window of sessions, the stocks it bought and sold the most (net). Same rules as production `stalker.py`:
//! complete stock-days only (bought and sold totals within 1%), and nothing is shown unless at least half of the window's stock-days are complete.
//! Pure functions; the SQL is in `app.rs`. Descriptive only: Not tested as a signal.

pub const COVERAGE_MIN: f64 = 0.5;
pub const LIMIT: usize = 20;
pub const WINDOWS: [(usize, &str); 7] = [
    (1, "Today"),
    (2, "2d"),
    (3, "3d"),
    (5, "5d"),
    (10, "10d"),
    (20, "20d"),
    (60, "60d"),
];
pub const DEFAULT_WINDOW: usize = 5;
/// A code with no trade for this many calendar days before the newest day in the table is marked inactive.
pub const INACTIVE_DAYS: i64 = 30;

/// Per ticker, summed over the window's complete stock-days: (ticker, bought value, sold value, bought lots, sold lots, days net buyer, days traded).
pub type Totals = (String, f64, f64, f64, f64, usize, usize);

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub ticker: String,
    pub net: f64,
    pub buy: f64,
    pub sell: f64,
    pub avg_buy: Option<f64>,
    pub avg_sell: Option<f64>,
    /// Sessions on the side of the window's net, and sessions traded.
    pub side_days: usize,
    pub days: usize,
}

impl Row {
    /// Net on the same side on every session, and on at least three of them.
    pub fn steady(&self) -> bool {
        self.days >= 3 && self.side_days == self.days
    }
}

pub fn shape(totals: &[Totals]) -> Vec<Row> {
    totals
        .iter()
        .map(|(t, b, s, bv, sv, up, traded)| {
            let net = b - s;
            Row {
                ticker: t.clone(),
                net,
                buy: *b,
                sell: *s,
                avg_buy: (*bv > 0.0).then(|| b / bv),
                avg_sell: (*sv > 0.0).then(|| s / sv),
                side_days: if net > 0.0 { *up } else { traded.saturating_sub(*up) },
                days: *traded,
            }
        })
        .collect()
}

/// (net buys largest first, net sells most negative first), ties by ticker, each cut to `LIMIT`; also the full counts.
pub fn split(rows: &[Row]) -> (Vec<&Row>, Vec<&Row>, usize, usize) {
    let mut buys: Vec<&Row> = rows.iter().filter(|r| r.net > 0.0).collect();
    buys.sort_by(|a, b| b.net.total_cmp(&a.net).then(a.ticker.cmp(&b.ticker)));
    let mut sells: Vec<&Row> = rows.iter().filter(|r| r.net < 0.0).collect();
    sells.sort_by(|a, b| a.net.total_cmp(&b.net).then(a.ticker.cmp(&b.ticker)));
    let (nb, ns) = (buys.len(), sells.len());
    buys.truncate(LIMIT);
    sells.truncate(LIMIT);
    (buys, sells, nb, ns)
}

pub fn valid_window(raw: Option<&str>) -> usize {
    raw.and_then(|r| r.parse::<usize>().ok())
        .filter(|w| WINDOWS.iter().any(|x| x.0 == *w))
        .unwrap_or(DEFAULT_WINDOW)
}

/// Two uppercase letters, as every broker code.
pub fn valid_broker(raw: &str) -> bool {
    raw.len() == 2 && raw.bytes().all(|b| b.is_ascii_uppercase())
}

/// True when enough stock-days of the window are complete to show anything.
pub fn covered(n_pairs: usize, n_complete: usize) -> bool {
    n_pairs > 0 && (n_complete as f64) >= COVERAGE_MIN * n_pairs as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(tk: &str, b: f64, s: f64, up: usize, traded: usize) -> Totals {
        (tk.into(), b, s, b / 100.0, s / 100.0, up, traded)
    }

    #[test]
    fn net_averages_and_side_days() {
        let rows = shape(&[t("AAA", 500.0, 200.0, 4, 5), t("BBB", 100.0, 400.0, 1, 5)]);
        assert_eq!(rows[0].net, 300.0);
        assert_eq!(rows[0].avg_buy, Some(100.0));
        assert_eq!((rows[0].side_days, rows[0].days), (4, 5)); // buyer: days up
        assert_eq!((rows[1].side_days, rows[1].days), (4, 5)); // seller: days not up
        assert!(!rows[0].steady() && !rows[1].steady());
        assert!(shape(&[t("CCC", 90.0, 10.0, 3, 3)])[0].steady());
        assert!(!shape(&[t("DDD", 90.0, 10.0, 2, 2)])[0].steady()); // fewer than three sessions
    }

    #[test]
    fn no_shares_means_no_average() {
        let r = shape(&[("X".into(), 10.0, 0.0, 0.0, 0.0, 1, 1)]);
        assert_eq!((r[0].avg_buy, r[0].avg_sell), (None, None));
    }

    #[test]
    fn split_orders_cuts_and_counts() {
        let rows: Vec<Row> = (0..30)
            .map(|i| shape(&[t(&format!("T{i:02}"), 100.0 + i as f64, 0.0, 1, 1)]).remove(0))
            .collect();
        let (b, s, nb, ns) = split(&rows);
        assert_eq!((b.len(), s.len(), nb, ns), (20, 0, 30, 0));
        assert_eq!(b[0].ticker, "T29");
        let tie = shape(&[t("ZZZ", 5.0, 0.0, 1, 1), t("AAA", 5.0, 0.0, 1, 1)]);
        assert_eq!(split(&tie).0[0].ticker, "AAA");
    }

    #[test]
    fn rules_for_inputs_and_coverage() {
        assert_eq!(valid_window(Some("10")), 10);
        assert_eq!(valid_window(Some("7")), 5);
        assert_eq!(valid_window(None), 5);
        assert!(
            valid_broker("AK")
                && !valid_broker("ak")
                && !valid_broker("AKK")
                && !valid_broker("A;")
                && !valid_broker("")
        );
        assert!(covered(10, 5) && !covered(10, 4) && !covered(0, 0));
    }
}
