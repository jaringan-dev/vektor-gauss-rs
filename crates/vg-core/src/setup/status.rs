use super::flow::FlowState;
use crate::technical::{Indicators, PriceTrend};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupStatus {
    Unknown,
    Wash,
    Distribution,
    LateMarkup,
    Prime,
    Watch,
    None,
}

impl SetupStatus {
    /// Label shown to the user (D.2).
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "N/A",
            Self::Wash => "Wash warning",
            Self::Distribution => "Distribution",
            Self::LateMarkup => "HOLD / TRAILING",
            Self::Prime => "PRIME ACCUMULATION",
            Self::Watch => "Accumulation, no confirmation",
            Self::None => "-",
        }
    }
}

/// D.2, checked in order, the first match wins. "Required indicators" are the ones the rules read: `trend`,
/// `atr14_ta`, `extension`, `squeeze_recent` and `breakout`; a stock without enough history for them is `Unknown`.
pub fn setup_status(flow: FlowState, ind: &Indicators, liquid: bool) -> SetupStatus {
    let (Some(trend), Some(_), Some(_), Some(squeeze_recent), Some(breakout)) =
        (ind.trend, ind.atr14_ta, ind.extension, ind.squeeze_recent, ind.breakout)
    else {
        return SetupStatus::Unknown;
    };
    match flow {
        FlowState::Unknown => SetupStatus::Unknown,
        FlowState::Wash => SetupStatus::Wash,
        FlowState::Distributing => SetupStatus::Distribution,
        _ if ind.overextended == Some(true) && trend == PriceTrend::Up => SetupStatus::LateMarkup,
        FlowState::Accumulating if squeeze_recent && breakout && trend != PriceTrend::Down && liquid => {
            SetupStatus::Prime
        }
        FlowState::Accumulating => SetupStatus::Watch,
        FlowState::Neutral => SetupStatus::None,
    }
}

/// The three arms of the test (F.1): which of A, B and C a ticker-session belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arms {
    /// Flow only: accumulating and liquid.
    pub a: bool,
    /// Combined: status `Prime`.
    pub b: bool,
    /// Technical only: `squeeze_recent`, `breakout`, trend not down, liquid.
    pub c: bool,
}

pub fn arms(flow: FlowState, ind: &Indicators, liquid: bool) -> Arms {
    Arms {
        a: flow == FlowState::Accumulating && liquid,
        b: setup_status(flow, ind, liquid) == SetupStatus::Prime,
        c: ind.squeeze_recent == Some(true)
            && ind.breakout == Some(true)
            && ind.trend.is_some_and(|t| t != PriceTrend::Down)
            && liquid,
    }
}
