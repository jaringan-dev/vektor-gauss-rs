//! Results of one ticker-day.

use crate::cohort::RetailDivergence;
use crate::concentration::{BandarPower, NetBuyerConcentration};
use crate::orderflow::AggressorRatio;

/// Why a measure is not available. The texts are the Python ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub net_buyers: Option<&'static str>,
    pub bandar: Option<&'static str>,
    pub aggressor: Option<&'static str>,
    pub divergence: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionScore {
    pub bandar: Option<BandarPower>,
    pub net_buyers: Option<NetBuyerConcentration>,
    pub aggressor: Option<AggressorRatio>,
    pub divergence: Option<RetailDivergence>,
    pub missing: Missing,
}
