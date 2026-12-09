//! Setup = flow x technical (`V2-ALGORITHMS.md` section D). The only place the two layers meet.
//! Proposals, not frozen. Nothing here predicts anything: the evidence status of every output is `Not tested`.

mod flow;
mod status;
mod tick;
mod trigger;
mod zone;

pub use flow::{flow_state, FlowState};
pub use status::{arms, setup_status, Arms, SetupStatus};
pub use tick::{ceil_to_tick, floor_to_tick, tick_size};
pub use trigger::{evaluate_trigger, DayObs, Trigger, TriggerOutcome, VALID_SESSIONS};
pub use zone::{cost3, entry_zone, EntryZone};
