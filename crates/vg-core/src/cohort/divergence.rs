//! Retail houses against foreign institutions (`vg/engine/scoring.py`). Descriptive only; not validated.

use std::collections::BTreeSet;

use super::bounds::group_net_bounds;
use crate::contracts::{BrokerFlowInput, BrokerLevelInput};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DivergenceState {
    RetailBuyingInstitutionsSelling,
    RetailSellingInstitutionsBuying,
    BothBuying,
    BothSelling,
    /// The data does not settle it: the normal outcome when the ladders cut brokers off.
    Indeterminate,
}

impl DivergenceState {
    /// The text Python stores in `signal_components.retail_div_state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RetailBuyingInstitutionsSelling => "retail_buying_institutions_selling",
            Self::RetailSellingInstitutionsBuying => "retail_selling_institutions_buying",
            Self::BothBuying => "both_buying",
            Self::BothSelling => "both_selling",
            Self::Indeterminate => "indeterminate",
        }
    }
}

/// Net flow of retail houses against foreign-institution houses, with certain bounds (IDR).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RetailDivergence {
    pub day_value: f64,
    pub retail: (f64, f64),
    pub foreign_institutions: (f64, f64),
    pub other: (f64, f64),
    /// (foreign institutions - retail) / day value, as an interval.
    pub gap: (f64, f64),
    pub state: DivergenceState,
}

/// +1 if the whole interval is above `floor`, -1 if wholly below `-floor`, else 0.
fn side_of((lo, hi): (f64, f64), floor: f64) -> i8 {
    if lo > floor {
        1
    } else if hi < -floor {
        -1
    } else {
        0
    }
}

/// `band`: minimum |net| as a fraction of the day value for a cohort to count (0 = any certain sign).
pub fn retail_divergence(
    flows: &[BrokerFlowInput],
    levels: &[BrokerLevelInput],
    day_value: Option<f64>,
    band: f64,
    retail: &BTreeSet<&str>,
    institutions: &BTreeSet<&str>,
) -> Option<RetailDivergence> {
    let dv = day_value.filter(|v| *v > 0.0)?;
    let foreign: BTreeSet<&str> = institutions.difference(retail).copied().collect();
    let groups = group_net_bounds(flows, levels, &foreign, retail)?;
    let (r, f) = (groups.retail, groups.foreign);
    let floor = band * dv;
    let state = match (side_of(r, floor), side_of(f, floor)) {
        (1, -1) => DivergenceState::RetailBuyingInstitutionsSelling,
        (-1, 1) => DivergenceState::RetailSellingInstitutionsBuying,
        (1, 1) => DivergenceState::BothBuying,
        (-1, -1) => DivergenceState::BothSelling,
        _ => DivergenceState::Indeterminate,
    };
    Some(RetailDivergence {
        day_value: dv,
        retail: r,
        foreign_institutions: f,
        other: groups.other,
        gap: ((f.0 - r.1) / dv, (f.1 - r.0) / dv),
        state,
    })
}
