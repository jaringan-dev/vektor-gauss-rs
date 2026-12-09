use super::flow::FlowState;
use super::zone::EntryZone;

/// A setup is valid for this many sessions after the signal day.
pub const VALID_SESSIONS: usize = 5;

/// What the trigger rule reads of one later session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayObs {
    pub flow: FlowState,
    pub close: f64,
    pub low: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Cancelled on this session (1-based after the signal day).
    Cancelled(usize),
    /// Triggered on this session; the reference entry price is the VWAP of the next session.
    Triggered(usize),
    Expired,
    Pending,
}

pub type TriggerOutcome = Trigger;

/// D.4, `OnCloseAboveEntryMid`: for each of the 5 sessions after the signal, in order: cancel if the flow turns wash or
/// distributing, or the close is under the stop; trigger if the low reached the top of the zone and the close is above
/// the mid. The zone, stop and levels are fixed at the signal day. `days` may hold fewer than 5 sessions
/// (`Pending` while nothing happened yet).
pub fn evaluate_trigger(zone: &EntryZone, days: &[DayObs]) -> Trigger {
    for (i, d) in days.iter().take(VALID_SESSIONS).enumerate() {
        let n = i + 1;
        if matches!(d.flow, FlowState::Wash | FlowState::Distributing) || d.close < zone.stop {
            return Trigger::Cancelled(n);
        }
        if d.low <= zone.upper && d.close > zone.mid {
            return Trigger::Triggered(n);
        }
    }
    if days.len() >= VALID_SESSIONS {
        Trigger::Expired
    } else {
        Trigger::Pending
    }
}
