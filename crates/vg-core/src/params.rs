//! Every threshold of the tag layer, copied from `vg/engine/__init__.py@426189d`. All are guesses that the forward test
//! judges; they are frozen for it. Stage 2 keeps the Python values exactly. Versioning and hashing come with stage 3.

pub const PRICE_FLAT_BAND: f64 = 0.02;
pub const CONSISTENCY_ACC: i32 = 6;
pub const CONSISTENCY_DIST: i32 = 3;
pub const NONREG_HIGH: f64 = 0.20;
pub const KSEI_TREND_BAND: f64 = 0.005;
pub const REF_JUMP: f64 = 0.02;
pub const TICKET_Z_HIGH: f64 = 1.5;
pub const TICKET_Z_LOW: f64 = -1.0;
pub const FLOAT_ACCUM_BAND: f64 = 0.01;
pub const MIN_FREQ_FOR_TICKET: f64 = 20.0;
pub const DISCLOSURE_MIN_5D: i64 = 3;
pub const DISCLOSURE_SURGE_MULT: f64 = 2.0;
pub const BROKER_FOREIGN_BAND: f64 = 0.05;
pub const BROKER_XCHECK_BAND: f64 = 0.01;
pub const PARTICIPANT_BAND: f64 = 0.05;
pub const BANDAR_CR1_HIGH: f64 = 0.40;
pub const BANDAR_TICKET_MIN: f64 = 50_000_000.0;
pub const WASH_OVERLAP_MIN: usize = 2;
pub const BPI_HIGH: f64 = 0.10;
pub const SCRIPLESS_JUMP: f64 = 0.05;
