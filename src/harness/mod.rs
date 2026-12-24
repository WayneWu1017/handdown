//! One task's tool-calling loop: model ⇄ sandboxed tools, then verify, then a report.

use std::path::PathBuf;
use std::sync::Arc;

use crate::config::CommandsConfig;
use crate::deps::DepRoots;
use crate::llm::ChatMessage;
use crate::store::{TaskId, TaskStatus};

pub const NUDGE: &str = "Use tools to continue, or call finish when done.";

/// The last turn of a task that ran out of tool calls: no tools, so the model can only answer.
pub const ACCOUNT_REQUEST: &str = "This task is being stopped, so this is the last turn and no tools are available. \
Reply in plain text, at most 10 short lines, in two parts: `Done:` the requirements of the task you finished and \
checked, then `Not done:` the requirements you did not finish or are not sure about. Name the file or behaviour \
for each. Do not claim anything you did not do.";

/// The project's screenshot command and what to say about the task when judging its screens.
#[derive(Debug, Clone)]
pub struct ScreenshotSetup {
    /// Run in the project root with `HANDDOWN_SHOTS` set to a fresh folder.
    pub command: String,
    /// Sent as `reasoning_effort` with every judging request; None = the server default.
    pub effort: Option<String>,
    /// Sent with every judging request (only with low/medium effort), under the key the server kind uses.
    pub thinking_budget: Option<u32>,
    /// The task's later instructions, shown to the model with the task.
    pub instructions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TaskInput {
    pub id: TaskId,
    pub project_root: PathBuf,
    pub task: String,
    pub files: Vec<String>,
    pub verify: Option<String>,
    /// Extra environment for the verify command (the project's `[env]`, expanded).
    pub verify_env: Vec<(String, String)>,
    /// Command behind the `run_check` tool; None = the tool is not offered.
    pub check: Option<String>,
    /// `[commands]` of the project's config; the named commands are detected once the run starts.
    pub commands: CommandsConfig,
    /// Acceptance-test patterns from `.handdown.toml`; empty = no protected tests.
    pub protected_tests: Vec<String>,
    /// Dependency sources the model may read through `dep:` paths; empty = none.
    pub deps: Arc<DepRoots>,
    /// The model every request of this run names.
    pub model: String,
    /// The server kind (`ServerKind::as_str`), shown in the report.
    pub server: &'static str,
    /// Sent as `reasoning_effort` with every model request.
    pub reasoning_effort: Option<String>,
    /// Sent with every model request (only with low/medium effort), under the key the server kind uses.
    pub thinking_budget: Option<u32>,
    /// This task's limits (already clamped to the global ones).
    pub max_tool_calls: u32,
    pub timeout_secs: u64,
    /// Set when this run continues an earlier one (`continue_task`).
    pub resume: Option<Resume>,
    /// The model's context window in tokens, learned before the run; None = unknown.
    pub context_window: Option<u64>,
    /// Set when this task may search the web; None = the web tools are not offered.
    pub web: Option<crate::web::WebAccess>,
    /// Set when the project has a screenshot command; None = no screen check.
    pub screenshot: Option<ScreenshotSetup>,
}

/// An earlier run's conversation, to be continued with a new instruction.
#[derive(Debug, Clone)]
pub struct Resume {
    /// Everything saved so far, system message included; sent unchanged.
    pub history: Vec<ChatMessage>,
    /// Appended to the history as a user message.
    pub instruction: String,
    /// 2 for the first continuation, 3 for the next, ...
    pub run: u32,
    /// How the run before this one ended.
    pub previous_status: TaskStatus,
}

#[derive(Debug, Clone)]
pub struct HarnessOutcome {
    pub status: TaskStatus,
    pub report: String,
    /// The run's statistics.
    pub stats: crate::report::RunStats,
}

mod guard;
mod run;
mod screens;
mod todo;
mod tools;
mod web;

pub(crate) use run::StopReason;
pub(crate) use run::awaits_answer;
pub use run::{limit_reminder, run_task};
pub use tools::{check_tool_def, command_tool_def, local_tool_defs};

#[cfg(test)]
mod tests;
