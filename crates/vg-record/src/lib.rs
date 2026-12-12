//! Stage 4: the daily forward recorder. Pure logic here (`compute`, `gate`, `sqlgen`); the database and the CLI live in `main.rs`.
//! The numbers come only from frozen code (`vg_core::technical`, `vg_core::setup`, parameters 2.0.0); nothing in this crate decides a threshold.

pub mod compute;
pub mod d5;
pub mod eval;
pub mod export;
pub mod forward;
pub mod gate;
pub mod load;
pub mod shadow;
pub mod sqlgen;

/// Version of the frozen parameter set the rows are computed with (docs/registry/FREEZE-1.md).
pub const PARAMS_VERSION: &str = "2.0.0";
/// sha256 of `freeze/v2.0.0.sha256`. A test compares it with the file, so it cannot drift from the freeze.
pub const FREEZE_FINGERPRINT: &str = "4b5c1a7aa4ff512465fbeb053832f939ac36cadbf475576935aab93550eac77e";
/// Git commit this binary was built from.
pub const BINARY_VERSION: &str = env!("VG_GIT");
