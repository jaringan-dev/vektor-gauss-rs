use crate::params::{BPI_HIGH, WASH_OVERLAP_MIN};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowState {
    Unknown,
    Wash,
    Accumulating,
    Distributing,
    Neutral,
}

/// D.1, with the thresholds the tags already use (`BPI_HIGH`, `WASH_OVERLAP_MIN`).
pub fn flow_state(bpi3: Option<f64>, overlap3: Option<usize>) -> FlowState {
    let (Some(bpi), Some(overlap)) = (bpi3, overlap3) else {
        return FlowState::Unknown;
    };
    let wash = overlap >= WASH_OVERLAP_MIN;
    if bpi >= BPI_HIGH {
        if wash {
            FlowState::Wash
        } else {
            FlowState::Accumulating
        }
    } else if bpi <= -BPI_HIGH && !wash {
        FlowState::Distributing
    } else {
        FlowState::Neutral
    }
}
