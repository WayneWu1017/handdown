//! Why a task did not succeed, and the record of every run.

pub mod failure;
pub mod record;

pub(crate) use failure::classify;
pub use failure::{FailureKind, failure_line};
pub use record::{PhasesMs, RunRecord, stats_path};
