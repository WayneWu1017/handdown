//! Why a task did not succeed, and the record of every run.

pub mod correction;
pub mod export;
pub mod failure;
pub mod mark;
pub mod models;
pub mod record;
pub mod summary;
pub mod task_kind;

pub use correction::{
    Correction, Judgement, append_correction, apply, corrections_path, load_corrections,
};
pub use export::{Export, Group, export, export_json, render_export};
pub(crate) use failure::classify;
pub use failure::{FailureKind, failure_line};
pub use mark::{latest, mark};
pub use models::{ModelsOptions, render_models, render_status};
pub use record::{PhasesMs, RunRecord, append, load, stats_path};
pub use summary::{Summary, parse_last, render_text, summarize};
pub use task_kind::{DelegateAgain, Delivery, ShortfallCause, TaskSize, TaskType};
