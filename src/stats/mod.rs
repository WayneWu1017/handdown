//! Why a task did not succeed, and the record of every run.

pub mod failure;
pub mod record;
pub mod summary;

pub(crate) use failure::classify;
pub use failure::{FailureKind, failure_line};
pub use record::{PhasesMs, RunRecord, append, load, stats_path};
pub use summary::{Summary, parse_last, render_text, summarize};
