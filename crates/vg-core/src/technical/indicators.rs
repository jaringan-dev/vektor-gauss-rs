use super::params::*;
use super::series::AdjBar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Up,
    Down,
    Side,
}

/// Indicators as of the last session of the series. `None` when the history is too short; never filled with 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Indicators {
    pub close: Option<f64>,
    pub ema20: Option<f64>,
    pub ema50: Option<f64>,
    pub atr14_ta: Option<f64>,
    pub trend: Option<Trend>,
    pub bbw20: Option<f64>,
    pub squeeze: Option<bool>,
    pub squeeze_recent: Option<bool>,
    pub r20: Option<f64>,
    pub s20: Option<f64>,
    pub breakout: Option<bool>,
    pub extension: Option<f64>,
    pub overextended: Option<bool>,
    pub up_vol_ratio: Option<f64>,
    pub down_vol_ratio: Option<f64>,
}

/// EMA with k = 2/(N+1), seeded with the mean of the first N values; needs 3N values.
pub(super) fn ema(values: &[f64], n: usize) -> Option<f64> {
    if values.len() < EMA_HISTORY_FACTOR * n {
        return None;
    }
    let k = 2.0 / (n as f64 + 1.0);
    let mut e = values[..n].iter().sum::<f64>() / n as f64;
    for v in &values[n..] {
        e = (v - e) * k + e;
    }
    Some(e)
}

/// 4 x population standard deviation over the mean of the 20 closes ending at `end` (exclusive index end).
fn bbw(closes: &[f64], end: usize) -> Option<f64> {
    if end < BBW_PERIOD {
        return None;
    }
    let w = &closes[end - BBW_PERIOD..end];
    let mean = w.iter().sum::<f64>() / BBW_PERIOD as f64;
    if mean == 0.0 {
        return None;
    }
    let var = w.iter().map(|c| (c - mean).powi(2)).sum::<f64>() / BBW_PERIOD as f64;
    Some(4.0 * var.sqrt() / mean)
}

/// Linear-interpolation percentile (the numpy default) of `values`, `q` in 0..=1.
pub(super) fn percentile(values: &[f64], q: f64) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let pos = q * (v.len() - 1) as f64;
    let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (pos - lo as f64)
}

/// `bbw20` of session `i` against the 10th percentile of `bbw20` of the 60 sessions before it.
fn squeeze_at(closes: &[f64], i: usize) -> Option<bool> {
    let now = bbw(closes, i + 1)?;
    if i < SQUEEZE_LOOKBACK {
        return None;
    }
    let prior: Option<Vec<f64>> = (i - SQUEEZE_LOOKBACK..i).map(|j| bbw(closes, j + 1)).collect();
    Some(now <= percentile(&prior?, SQUEEZE_PERCENTILE))
}

pub fn compute_indicators(series: &[AdjBar]) -> Indicators {
    let n = series.len();
    let mut out = Indicators::default();
    let Some(last) = series.last() else { return out };
    let closes: Vec<f64> = series.iter().map(|b| b.close).collect();
    out.close = Some(last.close);
    out.ema20 = ema(&closes, EMA_FAST);
    out.ema50 = ema(&closes, EMA_SLOW);

    // ATR on adjusted prices: mean of the last 14 true ranges, at least 10.
    let trs: Vec<f64> = series
        .windows(2)
        .map(|w| {
            let (pc, b) = (w[0].close, &w[1]);
            (b.high - b.low).max((b.high - pc).abs()).max((b.low - pc).abs())
        })
        .collect();
    if trs.len() >= ATR_MIN_TR {
        let tail = &trs[trs.len().saturating_sub(ATR_PERIOD)..];
        out.atr14_ta = Some(tail.iter().sum::<f64>() / tail.len() as f64);
    }

    if let (Some(e20), Some(e50)) = (out.ema20, out.ema50) {
        let c = last.close;
        out.trend = Some(if c > e20 && e20 > e50 {
            Trend::Up
        } else if c < e20 && e20 < e50 {
            Trend::Down
        } else {
            Trend::Side
        });
    }

    out.bbw20 = bbw(&closes, n);
    out.squeeze = squeeze_at(&closes, n - 1);
    if n >= SQUEEZE_LOOKBACK + BBW_PERIOD + SQUEEZE_RECENT_DAYS {
        out.squeeze_recent = (1..=SQUEEZE_RECENT_DAYS)
            .map(|k| squeeze_at(&closes, n - 1 - k))
            .try_fold(false, |acc, s| s.map(|s| acc || s));
    }

    // Support and resistance: the 20 sessions BEFORE today.
    if n > BREAKOUT_LOOKBACK {
        let prior = &series[n - 1 - BREAKOUT_LOOKBACK..n - 1];
        let r = prior.iter().map(|b| b.high).fold(f64::NEG_INFINITY, f64::max);
        let s = prior.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
        out.r20 = Some(r);
        out.s20 = Some(s);
        out.breakout = Some(last.close > r);
    }

    if let (Some(e20), Some(atr)) = (out.ema20, out.atr14_ta) {
        if atr > 0.0 {
            let x = (last.close - e20) / atr;
            out.extension = Some(x);
            out.overextended = Some(x >= OVEREXTENDED_ATR);
        }
    }

    // Volume on up and down days over the last 20 sessions (needs the close before the first of them).
    if n > VOLUME_WINDOW {
        let w = &series[n - VOLUME_WINDOW - 1..];
        let mean_all = w[1..].iter().map(|b| b.volume).sum::<f64>() / VOLUME_WINDOW as f64;
        let side = |up: bool| -> Option<f64> {
            let v: Vec<f64> = w
                .windows(2)
                .filter(|p| (p[1].close > p[0].close) == up && p[1].close != p[0].close)
                .map(|p| p[1].volume)
                .collect();
            (!v.is_empty() && mean_all > 0.0).then(|| (v.iter().sum::<f64>() / v.len() as f64) / mean_all)
        };
        out.up_vol_ratio = side(true);
        out.down_vol_ratio = side(false);
    }
    out
}
