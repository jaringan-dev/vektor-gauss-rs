//! Stock page, tab Tape: what the recorded trade tape says about one stock on one session. The minute buckets of `trade_flow_1m`
//! (rupiah and trade counts on each side, price range) and the large trades kept in `trade_tape` (at least Rp500 million each).
//!
//! "Buy" and "sell" are the side the feed labels each match with (documented as the aggressive side, not verified here). No price range is
//! taken from the tape: it holds off-market prints (negotiated trades), so its low and high are far wider than the day's official range
//! (BBCA 8 Dec 2026: tape 5650 to 7506, daily bar 6000 to 6075). The tape is recorded by the production recorder only; this module reads, never connects to a feed. Descriptive only.
//!
//! Pure: the database access is in `app.rs`, the markup in `pages.rs`.

/// Sessions offered in the session picker.
pub const DAYS: usize = 30;
/// Large trades listed for a session.
pub const BIG_ROWS: usize = 100;
/// Width of a flow bar, in minutes.
pub const BUCKET_MIN: i32 = 15;

/// One `trade_flow_1m` row of the stock and session; `minute` counts from 00:00 exchange time.
#[derive(Clone, Debug, Default)]
pub struct MinuteRow {
    pub minute: i32,
    pub n_buy: f64,
    pub n_sell: f64,
    pub buy_val: f64,
    pub sell_val: f64,
    pub max_val: Option<f64>,
}

/// One large trade, newest first as stored.
#[derive(Clone, Debug, PartialEq)]
pub struct Big {
    pub at: String,
    pub buy: bool,
    pub price: f64,
    pub lots: f64,
    pub value: f64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Day {
    pub minutes: usize,
    pub buy_val: f64,
    pub sell_val: f64,
    pub n_buy: f64,
    pub n_sell: f64,
    pub largest: Option<f64>,
    /// Net value (buy minus sell) per `BUCKET_MIN`-minute bucket, oldest first, with its start time.
    pub buckets: Vec<(String, f64)>,
}

pub fn clock(minute: i32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// The session's totals and its flow by bucket. A bucket with no row is left out, not shown as zero.
pub fn summarise(rows: &[MinuteRow]) -> Day {
    let mut sorted: Vec<&MinuteRow> = rows.iter().collect();
    sorted.sort_by_key(|r| r.minute);
    let mut d = Day {
        minutes: rows.len(),
        ..Default::default()
    };
    let mut buckets: Vec<(i32, f64)> = Vec::new();
    for r in &sorted {
        d.buy_val += r.buy_val;
        d.sell_val += r.sell_val;
        d.n_buy += r.n_buy;
        d.n_sell += r.n_sell;
        d.largest = match (d.largest, r.max_val) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let start = r.minute.div_euclid(BUCKET_MIN) * BUCKET_MIN;
        match buckets.last_mut() {
            Some((s, v)) if *s == start => *v += r.buy_val - r.sell_val,
            _ => buckets.push((start, r.buy_val - r.sell_val)),
        }
    }
    d.buckets = buckets.into_iter().map(|(s, v)| (clock(s), v)).collect();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(minute: i32, buy: f64, sell: f64) -> MinuteRow {
        MinuteRow {
            minute,
            buy_val: buy,
            sell_val: sell,
            n_buy: 1.0,
            n_sell: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn totals_and_buckets() {
        let rows = vec![
            MinuteRow {
                max_val: Some(5e8),
                ..m(541, 10.0, 4.0)
            },
            MinuteRow {
                max_val: Some(9e8),
                ..m(545, 1.0, 5.0)
            },
            m(540, 2.0, 2.0),
            m(600, 7.0, 0.0),
        ];
        let d = summarise(&rows);
        assert_eq!(
            (d.minutes, d.buy_val, d.sell_val, d.n_buy, d.n_sell),
            (4, 20.0, 11.0, 4.0, 8.0)
        );
        assert_eq!(d.largest, Some(9e8));
        assert_eq!(
            d.buckets,
            vec![
                ("09:00".to_string(), (2.0 - 2.0) + (10.0 - 4.0) + (1.0 - 5.0)),
                ("10:00".to_string(), 7.0)
            ]
        );
    }

    #[test]
    fn an_empty_session_is_empty_not_zero_filled() {
        let d = summarise(&[]);
        assert_eq!(d, Day::default());
        assert!(d.buckets.is_empty() && d.largest.is_none());
    }

    #[test]
    fn clock_reads_exchange_time() {
        assert_eq!(clock(538), "08:58");
        assert_eq!(clock(964), "16:04");
    }
}
