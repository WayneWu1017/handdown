//! The MCP surface the cloud agent sees: delegate / await / cancel / revert / status.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use serde::Deserialize;

use crate::llm::LlmClient;
use crate::manager::{CancelOutcome, ContinueRequest, DelegateRequest, TaskManager};
use crate::progress::{state_text, status_line};
use crate::stats::{self, DelegateAgain, Delivery, ShortfallCause, TaskSize, TaskType};
use crate::store::now_secs;

pub const DEFAULT_WAIT_SECS: u64 = 45;
pub const MAX_WAIT_SECS: u64 = 50;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DelegateParams {
    /// Absolute path of the git repository to work in.
    // Listed as required so that clients send it, but a call without it is not refused: a
    // client that deferred this schema guesses the names and tends to miss this one.
    #[schemars(required)]
    pub project_root: Option<String>,
    /// What to change, with a clear definition of done.
    pub task: String,
    /// Files or symbols the local model should look at first.
    #[serde(default)]
    pub files: Option<Vec<String>>,
    /// Build/test command to verify the change; overrides the project's .handdown.toml.
    /// It already runs under `cmd /C` on Windows and `sh -c` elsewhere:
    /// do not wrap it in another shell.
    #[serde(default)]
    pub verify: Option<String>,
    /// Seconds to wait for the result before returning "running" (default 45).
    #[serde(default)]
    pub wait_secs: Option<u64>,
    /// How long the local model thinks before acting. "low" for small, fully specified
    /// changes; "medium" (default) otherwise; "high" only for tricky logic. Avoid "none":
    /// in tests it made noticeably more mistakes. Ignored when the local server does not
    /// accept this field.
    #[serde(default)]
    pub reasoning: Option<Reasoning>,
    /// Only set this when handdown_status says model switching is supported; naming a model
    /// other than the default on a server that cannot switch returns an error.
    #[serde(default)]
    pub model: Option<String>,
    /// Tool-call budget for this task (default and maximum: the server's limit, 160).
    /// 30 for a change in one file; otherwise leave it unset. A budget that is too small
    /// only ends the task early.
    #[serde(default)]
    pub max_tool_calls: Option<u32>,
    /// Time limit for this task in seconds (60 up to the server's limit, default 3600).
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// What kind of work this is: single_file = one module or script with a clear interface;
    /// cross_file = wiring several files or layers together; ui = front-end components, styles,
    /// layout; tests = writing tests; refactor_fix = rewriting existing logic, fixing failures
    /// or bugs; data_script = one-off data scripts, docs or config files.
    #[serde(default)]
    pub task_type: Option<TaskType>,
    /// size is the estimate before the work, lines = added + removed; large = 7 or more files or
    /// over 400 lines; small = at most 2 files and at most 100 lines; otherwise medium.
    #[serde(default)]
    pub size: Option<TaskSize>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Reasoning {
    None,
    Low,
    Medium,
    High,
}

impl Reasoning {
    pub fn as_str(self) -> &'static str {
        match self {
            Reasoning::None => "none",
            Reasoning::Low => "low",
            Reasoning::Medium => "medium",
            Reasoning::High => "high",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AwaitParams {
    /// Task id from delegate_task.
    pub task_id: String,
    /// Seconds to wait before returning "running" again (default 45).
    #[serde(default)]
    pub wait_secs: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ContinueParams {
    /// Task id from delegate_task.
    pub task_id: String,
    /// What to do next, e.g. "also handle the empty list" (default: finish the task).
    /// Also how you answer a task that ended needs_input: pass the answer as instruction
    /// (required then).
    #[serde(default)]
    pub instruction: Option<String>,
    /// Tool calls for this run (default: same as the task's last run; at most the server's limit).
    #[serde(default)]
    pub extra_tool_calls: Option<u32>,
    /// Seconds to wait for the result before returning "running" (default 45).
    #[serde(default)]
    pub wait_secs: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskIdParams {
    /// Task id from delegate_task.
    pub task_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RevertParams {
    /// Task id from delegate_task.
    pub task_id: String,
    /// Also undo what force=false leaves: files changed after the task ended, and files
    /// that only changed while the task's commands ran (default false).
    #[serde(default)]
    pub force: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReportOutcomeParams {
    /// Task id from delegate_task.
    pub task_id: String,
    /// How the final result came about: independent, assisted, partial or failed.
    #[serde(default)]
    pub delivery: Option<Delivery>,
    /// Correct the task type recorded for its runs.
    #[serde(default)]
    pub task_type: Option<TaskType>,
    /// Correct the estimated task size recorded for its runs.
    #[serde(default)]
    pub size: Option<TaskSize>,
    /// Main reason the task was not done right the first time: unclear_task = the task was
    /// not explained well enough; model_limit = the local model could not do it; task_too_large =
    /// the task should have been split; verify_or_env = verification or environment problems;
    /// other. Leave it out when the task was done right the first time.
    #[serde(default)]
    pub shortfall_cause: Option<ShortfallCause>,
    /// Whether you would delegate a similar task again: yes; split = split it smaller first;
    /// no.
    #[serde(default)]
    pub delegate_again: Option<DelegateAgain>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EmptyParams {}

#[derive(Clone)]
pub struct HanddownServer {
    manager: TaskManager,
    llm: LlmClient,
    tool_router: ToolRouter<Self>,
}

fn ok(text: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn fail(text: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::error(vec![ContentBlock::text(text)]))
}

#[tool_router]
impl HanddownServer {
    pub fn new(manager: TaskManager, llm: LlmClient) -> Self {
        HanddownServer {
            manager,
            llm,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Delegate a coding task to the local model. Suited to work a verify command can check (not only that it compiles) that needs much reading or writing, including features spanning several files; not small edits (about 40 lines). It reads the repo, edits files directly, runs the verify command and returns a compact report (status, changed files, verify result, note). The task can also end needs_input, carrying a question for you; answer it with continue_task. It cannot change files that run commands or instruct agents (.handdown.toml, .mcp.json and .vscode/ in the root; .claude/, .codex/, .agents/, CLAUDE.md, CLAUDE.local.md, AGENTS.md, AGENTS.override.md, GEMINI.md anywhere): edit those yourself and leave them out of the task. Returns 'running' with a task id if not done within wait_secs."
    )]
    async fn delegate_task(
        &self,
        Parameters(p): Parameters<DelegateParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let (project_root, defaulted) =
            match resolve_project_root(p.project_root, std::env::current_dir()) {
                Ok(r) => r,
                Err(e) => return fail(e),
            };
        let note = defaulted.then(|| default_root_note(&project_root));
        let req = DelegateRequest {
            project_root,
            task: p.task,
            files: p.files.unwrap_or_default(),
            verify: p.verify,
            reasoning: p.reasoning.map(|r| r.as_str().to_string()),
            model: p.model,
            max_tool_calls: p.max_tool_calls,
            timeout_secs: p.timeout_secs,
            task_type: p.task_type,
            size: p.size,
        };
        let id = match self.manager.delegate(req).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        self.wait_text(&id, p.wait_secs, note).await
    }

    #[tool(
        description = "Resume a finished task from where it stopped: same task id, keeps the files it changed and what the local model already read. Use it after gave_up or verify_failed when the changes head the right way, or to ask for a follow-up change after success. Also how you answer a task that ended needs_input: pass the answer as instruction (required then). Returns 'running' with the task id if not done within wait_secs."
    )]
    async fn continue_task(
        &self,
        Parameters(p): Parameters<ContinueParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let req = ContinueRequest {
            task_id: p.task_id,
            instruction: p.instruction,
            extra_tool_calls: p.extra_tool_calls,
        };
        let id = match self.manager.continue_task(req).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        self.wait_text(&id, p.wait_secs, None).await
    }

    #[tool(description = "Keep waiting for a delegated task; returns its report when done.")]
    async fn await_task(
        &self,
        Parameters(p): Parameters<AwaitParams>,
    ) -> Result<CallToolResult, ErrorData> {
        self.wait_text(&p.task_id, p.wait_secs, None).await
    }

    #[tool(description = "Stop a running delegated task. Changes made so far are kept.")]
    async fn cancel_task(
        &self,
        Parameters(p): Parameters<TaskIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let id = &p.task_id;
        match self.manager.cancel(id).await {
            Ok(CancelOutcome::AlreadyFinished(s)) => ok(format!(
                "task: {id}\nstatus: {}\nnote: already finished; nothing to cancel",
                s.status.as_str()
            )),
            Ok(CancelOutcome::Stopped(s)) => ok(s
                .report
                .unwrap_or_else(|| format!("task: {id}\nstatus: {}", s.status.as_str()))),
            Ok(CancelOutcome::Stopping) => {
                ok(format!("task: {id}\ncancel requested; still stopping"))
            }
            Ok(CancelOutcome::OtherSession) => fail(format!(
                "task '{id}' runs in another handdown session (another client); cancel it from there"
            )),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Undo a finished task's file changes. Files changed by someone else after the task ended are skipped, and files that only changed while the task's commands ran (a formatter, or someone else working in the project) are left, unless force is true."
    )]
    async fn revert_task(
        &self,
        Parameters(p): Parameters<RevertParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match self.manager.revert(&p.task_id, p.force.unwrap_or(false)) {
            Ok(r) => {
                let list = |v: &[String]| {
                    if v.is_empty() {
                        "(none)".to_string()
                    } else {
                        v.join(", ")
                    }
                };
                let mut text = format!(
                    "restored: {}\ndeleted: {}\nskipped (changed since task ended; use force=true to overwrite): {}",
                    list(&r.restored),
                    list(&r.deleted),
                    list(&r.skipped_conflicts)
                );
                if !r.kept_command_changes.is_empty() {
                    text.push_str(&format!(
                        "\nleft (changed while commands ran, maybe by someone else; use force=true to undo them too): {}",
                        list(&r.kept_command_changes)
                    ));
                }
                ok(text)
            }
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "After reviewing a delegated task, record how it turned out. independent = passed the needed verification and neither the cloud agent nor the user changed the code; assisted = the local work survived into the final result but was fixed, completed or integrated by someone else; partial = usable code, but still unfinished or not passing; failed = reverted, abandoned or rewritten. Do not change task_type or size because of how the task turned out. At least one of delivery, task_type, size, shortfall_cause or delegate_again is required."
    )]
    async fn report_outcome(
        &self,
        Parameters(p): Parameters<ReportOutcomeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let edits = crate::stats::mark::JudgementEdits {
            delivery: p.delivery,
            task_type: p.task_type,
            size: p.size,
            shortfall_cause: p.shortfall_cause,
            delegate_again: p.delegate_again,
        };
        match self.manager.report_outcome(&p.task_id, edits) {
            Ok(correction) => {
                let mut fields = Vec::new();
                if let Some(value) = correction.delivery {
                    fields.push(format!("delivery={}", value.as_str()));
                }
                if let Some(value) = correction.task_type {
                    fields.push(format!("type={}", value.as_str()));
                }
                if let Some(value) = correction.size {
                    fields.push(format!("size={}", value.as_str()));
                }
                if let Some(value) = correction.shortfall_cause {
                    fields.push(format!("shortfall_cause={}", value.as_str()));
                }
                if let Some(value) = correction.delegate_again {
                    fields.push(format!("delegate_again={}", value.as_str()));
                }
                ok(format!(
                    "task: {}\nrecorded: {}",
                    p.task_id,
                    fields.join(", ")
                ))
            }
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Check whether the local model server is reachable and list running tasks and tasks waiting for an answer."
    )]
    async fn handdown_status(
        &self,
        Parameters(_): Parameters<EmptyParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let models = tokio::time::timeout(Duration::from_secs(5), self.llm.list_models()).await;
        let reach = match models {
            Ok(Ok(m)) => format!("reachable: yes\nmodels: {}", m.join(", ")),
            Ok(Err(e)) => format!("reachable: no ({e})"),
            Err(_) => "reachable: no (no answer within 5s)".to_string(),
        };
        let active = self.manager.active();
        let tasks = if active.is_empty() {
            "active tasks: (none)".to_string()
        } else {
            let now = now_secs();
            let lines: Vec<String> = active.iter().map(|s| status_line(s, now)).collect();
            format!("active tasks:\n{}", lines.join("\n"))
        };
        let paused = self.manager.paused();
        let tasks = if paused.is_empty() {
            tasks
        } else {
            let now = now_secs();
            let lines: Vec<String> = paused.iter().map(|s| status_line(s, now)).collect();
            format!(
                "{tasks}\nwaiting for your answer (await_task shows the question, continue_task answers):\n{}",
                lines.join("\n")
            )
        };
        let llm = self.manager.llm_config();
        let hardware = self.manager.hardware();
        // The records never fail the status call: unreadable local records skip the local
        // values, and the rest of the output stands.
        let local = local_export()
            .map(|(records, corrections)| stats::export(&records, &corrections, None, None))
            .ok();
        let records = stats::render_status(
            local.as_ref(),
            hardware.gpu.as_deref(),
            hardware.vram_gb,
            &llm.model,
        );
        ok(format!(
            "handdown: {}\nlocal model: {}\n{}\ndefault model: {}\n{}\n{}\n{reach}\n{tasks}\n{records}",
            crate::version::build_id(),
            self.llm.base_url(),
            llm.sends_line(),
            llm.model,
            llm.switching_line(),
            self.manager.web_line()
        ))
    }

    async fn wait_text(
        &self,
        id: &str,
        wait_secs: Option<u64>,
        extra: Option<String>,
    ) -> Result<CallToolResult, ErrorData> {
        match self.manager.wait(id, effective_wait(wait_secs)).await {
            Ok(state) => {
                let mut text = state_text(&state, now_secs());
                if !state.status.is_finished()
                    && let Some(note) = cap_note(wait_secs)
                {
                    text.push('\n');
                    text.push_str(&note);
                }
                if let Some(extra) = extra {
                    text.push('\n');
                    text.push_str(&extra);
                }
                ok(text)
            }
            Err(e) => fail(e),
        }
    }
}

#[tool_handler(
    router = self.tool_router,
    name = "handdown",
    instructions = "Delegates coding work to a local model to save cloud quota.\nGood fits: a command can check it (not only that it compiles), behaviour and interfaces are decided, and it means reading much code you have not read or writing a lot (a multi-file feature, a long test suite, a compile-and-fix loop). Put the definition of done and the decisions in `task`, known files/symbols in `files`.\nKeep for yourself what no command can judge: requirements, design, how a screen compares with a design, cross-system behaviour no test exercises, the final review.\nWhen the project's .handdown.toml sets `screenshot`, handdown checks screenshots for broken layouts, so front-end changes are good fits too; read any WARNING in the report.\nPoor fits: what you have already read and can finish in a few steps, edits of about 40 lines or less (the round trip costs more), and splitting test and implementation into two delegations.\nSize it: `reasoning: \"low\"` for small, fully specified changes; default `medium`; `high` only for tricky logic; avoid `none`. `max_tool_calls`: 30 for one file, otherwise leave it unset (limit 160 by default).\nIf the result says status: running, wait without polling: run `handdown wait <task_id> [<task_id> ...]` as a background command (see AGENTS.md / CLAUDE.md), or call await_task.\nTo compare local models, pass `model` to delegate_task, but only when handdown_status says model switching is supported.\nOn gave_up or verify_failed with a diff that heads the right way, call continue_task instead of starting over.\nOn needs_input, answer the question with continue_task (instruction); answer it yourself only when that follows from what the user asked, the code or decisions already made, otherwise ask the user first.\nA `diff:` section in the report is the whole change of every file except those on the `not in the diff:` line (it is attached when the diff is 600 lines and 48000 bytes or less): read it instead of running `git diff`; without one spot-check the listed files with `git diff` instead of re-reading everything. A passing verify covers only what it runs: read tests the local model wrote.\nBefore reporting, review the diff where it writes, deletes or queries data; send larger fixes back with `continue_task`.\nIf the change is wrong, call revert_task, or fix it yourself."
)]
impl ServerHandler for HanddownServer {}

/// The root to work in: the one given, else the directory the server runs in, but only when
/// that is a project set up for handdown, so a server started somewhere else never edits
/// whatever it happens to be in. The bool says the default was used.
fn resolve_project_root(
    given: Option<String>,
    cwd: std::io::Result<PathBuf>,
) -> Result<(PathBuf, bool), String> {
    if let Some(root) = given.filter(|r| !r.trim().is_empty()) {
        return Ok((PathBuf::from(root), false));
    }
    match cwd {
        Ok(dir) if dir.join(".handdown.toml").is_file() => Ok((dir, true)),
        _ => Err(
            "missing project_root: pass project_root, the absolute path of the git \
                  repository to work in (it may be left out only when the server runs in a \
                  project with a .handdown.toml)"
                .to_string(),
        ),
    }
}

fn default_root_note(root: &Path) -> String {
    format!(
        "note: project_root was not given, so the directory the handdown server runs in was \
         used: {}. If you meant another checkout, revert_task and pass project_root.",
        root.display()
    )
}

/// Long-poll seconds actually used. Capped so a call never outlives a client's
/// tool timeout (Codex defaults to about 60s).
/// A note for the caller when it asked to wait longer than one call can: the wait was shortened, and
/// repeating the call is a polling loop that costs a model turn each time.
pub fn cap_note(requested: Option<u64>) -> Option<String> {
    requested.filter(|w| *w > MAX_WAIT_SECS).map(|w| {
        format!(
            "note: you asked to wait {w}s but one call waits at most {MAX_WAIT_SECS}s. To wait \
longer without spending a turn every {MAX_WAIT_SECS}s, run `handdown wait <task_id>` as a background command."
        )
    })
}

pub fn effective_wait(wait_secs: Option<u64>) -> u64 {
    wait_secs.unwrap_or(DEFAULT_WAIT_SECS).min(MAX_WAIT_SECS)
}

/// The local run records and corrections, best-effort: a missing file is empty, and an
/// unreadable one is an error the caller turns into "no local records".
fn local_export() -> anyhow::Result<(Vec<stats::RunRecord>, Vec<stats::Correction>)> {
    let data_dir = crate::config::data_dir();
    let (records, _) = stats::load(&stats::stats_path(&data_dir))?;
    let (corrections, _) = stats::load_corrections(&stats::corrections_path(&data_dir))?;
    Ok((records, corrections))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_note_only_when_the_wait_was_cut() {
        assert_eq!(cap_note(None), None);
        assert_eq!(cap_note(Some(MAX_WAIT_SECS)), None);
        let n = cap_note(Some(900)).unwrap();
        assert!(n.contains("900s") && n.contains("at most 50s"), "{n}");
        assert!(n.contains("handdown wait <task_id>"), "{n}");
    }

    #[test]
    fn wait_is_defaulted_and_capped() {
        assert_eq!(effective_wait(None), DEFAULT_WAIT_SECS);
        assert_eq!(effective_wait(Some(0)), 0);
        assert_eq!(effective_wait(Some(30)), 30);
        assert_eq!(effective_wait(Some(600)), MAX_WAIT_SECS);
        const { assert!(MAX_WAIT_SECS < 60) };
    }
}
