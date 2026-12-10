//! Screener tab "Price movers": the five daily rankings of one session from `price_bars`. Same rules as production `movers.py`.
//! A plain sort of the day's numbers: not a pattern, not a score. Pure functions; SQL is in `app.rs`.

use vg_core::technical::params::LIQUID_VALUE_IDR;

pub const BOARDS: [(&str, &str); 5] = [
    ("gainer", "Top gainer"),
    ("loser", "Top loser"),
    ("value", "Top value"),
    ("volume", "Top volume"),
    ("freq", "Top frequency"),
];
pub const LIMIT: usize = 20;
pub const PREVIEW: usize = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stock {
    pub ticker: String,
    pub close: Option<f64>,
    pub prev: Option<f64>,
    pub volume: Option<f64>,
    pub value: Option<f64>,
    pub freq: Option<f64>,
    pub nonreg_volume: Option<f64>,
    pub nonreg_value: Option<f64>,
    pub nonreg_freq: Option<f64>,
    pub listed_shares: Option<f64>,
}

impl Stock {
    /// Fraction against the previous close; None when either is missing or the previous close is 0.
    pub fn change(&self) -> Option<f64> {
        match (self.close, self.prev) {
            (Some(c), Some(p)) if p != 0.0 => Some(c / p - 1.0),
            _ => None,
        }
    }
    pub fn market_cap(&self) -> Option<f64> {
        match (self.close, self.listed_shares) {
            (Some(c), Some(s)) if c > 0.0 && s > 0.0 => Some(c * s),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traded {
    pub value: Option<f64>,
    pub volume: Option<f64>,
    pub freq: Option<f64>,
}

/// All boards, or the regular board only (the negotiated and cash board taken off, never below zero; a missing figure counts as 0).
pub fn traded(s: &Stock, regular: bool) -> Traded {
    let f = |all: Option<f64>, nonreg: Option<f64>| {
        all.map(|v| {
            if regular {
                (v - nonreg.unwrap_or(0.0)).max(0.0)
            } else {
                v
            }
        })
    };
    Traded {
        value: f(s.value, s.nonreg_value),
        volume: f(s.volume, s.nonreg_volume),
        freq: f(s.freq, s.nonreg_freq),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub stock: Stock,
    pub traded: Traded,
}

/// Top `limit` of one board. Gainers must be up and losers down; the other boards need a positive figure; ties by ticker.
/// `liquid` keeps stocks that traded more than Rp5B (on the chosen board).
pub fn rank(rows: &[Stock], board: &str, liquid: bool, regular: bool, limit: usize) -> Vec<Ranked> {
    let board = valid_board(Some(board));
    let mut scored: Vec<(f64, &Stock, Traded)> = rows
        .iter()
        .filter_map(|s| {
            let t = traded(s, regular);
            if liquid && t.value.unwrap_or(0.0) <= LIQUID_VALUE_IDR {
                return None;
            }
            let m = match board {
                "gainer" => s.change().filter(|c| *c > 0.0),
                "loser" => s.change().filter(|c| *c < 0.0),
                "value" => t.value.filter(|v| *v > 0.0),
                "volume" => t.volume.filter(|v| *v > 0.0),
                _ => t.freq.filter(|v| *v > 0.0),
            }?;
            Some((m, s, t))
        })
        .collect();
    scored.sort_by(|a, b| {
        if board == "loser" {
            a.0.total_cmp(&b.0)
        } else {
            b.0.total_cmp(&a.0)
        }
        .then_with(|| a.1.ticker.cmp(&b.1.ticker))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, s, t)| Ranked {
            stock: s.clone(),
            traded: t,
        })
        .collect()
}

pub fn valid_board(raw: Option<&str>) -> &'static str {
    BOARDS
        .iter()
        .map(|b| b.0)
        .find(|k| Some(*k) == raw)
        .unwrap_or(BOARDS[0].0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str, close: f64, prev: f64, value: f64) -> Stock {
        Stock {
            ticker: t.into(),
            close: Some(close),
            prev: Some(prev),
            volume: Some(1000.0),
            value: Some(value),
            freq: Some(10.0),
            ..Default::default()
        }
    }

    fn names(v: &[Ranked]) -> Vec<&str> {
        v.iter().map(|r| r.stock.ticker.as_str()).collect()
    }

    #[test]
    fn gainers_are_up_losers_down_ties_by_ticker() {
        let rows = vec![
            s("BBBB", 110.0, 100.0, 1.0),
            s("AAAA", 110.0, 100.0, 1.0),
            s("CCCC", 90.0, 100.0, 1.0),
            s("DDDD", 100.0, 100.0, 1.0),
            s("EEEE", 80.0, 100.0, 1.0),
            s("FFFF", 80.0, 0.0, 1.0),
        ];
        assert_eq!(names(&rank(&rows, "gainer", false, false, 9)), ["AAAA", "BBBB"]);
        assert_eq!(names(&rank(&rows, "loser", false, false, 9)), ["EEEE", "CCCC"]);
        assert_eq!(names(&rank(&rows, "gainer", false, false, 1)), ["AAAA"]);
    }

    #[test]
    fn liquid_is_strictly_over_five_billion() {
        let rows = vec![s("AAAA", 110.0, 100.0, 5e9), s("BBBB", 105.0, 100.0, 5e9 + 1.0)];
        assert_eq!(names(&rank(&rows, "gainer", true, false, 9)), ["BBBB"]);
    }

    #[test]
    fn regular_board_takes_off_the_negotiated_part_and_stops_at_zero() {
        let mut block = s("AAAA", 100.0, 100.0, 100e9);
        block.nonreg_value = Some(99e9);
        let mut over = s("CCCC", 100.0, 100.0, 1e9);
        over.nonreg_value = Some(2e9);
        let rows = vec![block, s("BBBB", 100.0, 100.0, 10e9), over];
        assert_eq!(names(&rank(&rows, "value", false, false, 9)), ["AAAA", "BBBB", "CCCC"]);
        assert_eq!(names(&rank(&rows, "value", false, true, 9)), ["BBBB", "AAAA"]);
        assert_eq!(traded(&rows[2], true).value, Some(0.0));
    }

    #[test]
    fn unknown_board_falls_back() {
        assert_eq!(valid_board(Some("x")), "gainer");
        assert_eq!(valid_board(None), "gainer");
        assert_eq!(valid_board(Some("freq")), "freq");
    }
}
