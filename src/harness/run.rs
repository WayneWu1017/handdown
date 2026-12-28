//! The task loop: model turns, tool batches, verify, report.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::web::web_tool_defs;
use crate::codegraph::{self, CodegraphClient};
use crate::commands::{self, NamedCommand};
use crate::config::{CommandsConfig, Limits};
use crate::llm::{
    ChatBackend, ChatMessage, ChatOutcome, ChatRequest, LlmError, StreamPhase, is_context_overflow,
};
use crate::progress::{Phase, ProgressSink};
use crate::prompt::{system_prompt, task_message};
use crate::report::{PhaseTimes, RunStats, VerifyContext, compute_changes, one_line, render};
use crate::sandbox::Sandbox;
use crate::snapshot::{self, CommandChanges, MAX_SNAPSHOT_BYTES, Snapshot};
use crate::stats::FailureKind;
use crate::stats::classify;
use crate::store::{TaskRecorder, TaskStatus, TaskStore, now_secs};
use crate::tools::truncate_output;

use super::guard::{Repeat, RepeatGuard};
use super::screens::{FileState, Screens};
use super::todo::{Todo, render_todos, restore_from_history, unfinished_summary};
use super::tools::{
    ask_cloud_tool_def, check_tool_def, command_tool_def, local_tool_defs, tool_label,
};
use super::{ACCOUNT_REQUEST, HarnessOutcome, NUDGE, TaskInput};
use crate::verify::{VerifyResult, run_verify_cancellable};

mod run_commands;

#[allow(clippy::too_many_arguments)] // each is a distinct dependency of one task run
pub async fn run_task(
    backend: &dyn ChatBackend,
    input: TaskInput,
    limits: &Limits,
    codegraph: Option<Arc<CodegraphClient>>,
    store: &TaskStore,
    log_path: &Path,
    cancel: CancellationToken,
    progress: ProgressSink,
) -> HarnessOutcome {
    progress.update(|p| {
        p.phase = Phase::Starting;
        p.max_tool_calls = input.max_tool_calls;
        p.max_verify_attempts = limits.max_verify_attempts;
        p.timeout_secs = input.timeout_secs;
        if p.started_at == 0 {
            p.started_at = now_secs();
        }
    });
    let sb = match Sandbox::new(&input.project_root) {
        Ok(sb) => sb
            .with_deps(input.deps.clone())
            .with_protected_tests(&input.protected_tests),
        Err(e) => {
            return HarnessOutcome {
                status: TaskStatus::Error,
                report: format!("task: {}\nstatus: error\nnote: {e}", input.id),
                stats: RunStats {
                    failure: Some(FailureKind::Other),
                    ..RunStats::default()
                },
            };
        }
    };
    let rec = match store.recorder(&input.id, sb.root()) {
        Ok(r) => r,
        Err(e) => {
            return HarnessOutcome {
                status: TaskStatus::Error,
                report: format!(
                    "task: {}\nstatus: error\nnote: cannot record task state: {e}",
                    input.id
                ),
                stats: RunStats {
                    failure: Some(FailureKind::Other),
                    ..RunStats::default()
                },
            };
        }
    };
    // Detection happens once the task really starts, and only while a snapshot still fits.
    let commands = if !matches!(input.commands, CommandsConfig::Enabled(false))
        && snapshot::within_limit(sb.root(), MAX_SNAPSHOT_BYTES)
    {
        commands::resolve(sb.root(), &input.commands)
    } else {
        Vec::new()
    };
    let mut command_lines: Vec<String> = input
        .verify
        .iter()
        .chain(input.check.iter())
        .cloned()
        .collect();
    for command in &commands {
        command_lines.push(command.run.clone());
        command_lines.extend(command.filter.clone());
    }
    command_lines.extend(input.screenshot.iter().map(|shot| shot.command.clone()));
    let command_lines: Vec<&str> = command_lines.iter().map(String::as_str).collect();
    let sb = sb.guard_commands(&command_lines, &input.verify_env);
    // Missing or unreadable only means that nothing is counted against an earlier run.
    let repeats: RepeatStates = input
        .resume
        .as_ref()
        .and_then(|_| store.task_dir(&input.id))
        .and_then(|dir| std::fs::read(dir.join(REPEATS_FILE)).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut run = Run {
        commands,
        sb,
        rec,
        codegraph,
        log_path: log_path.to_path_buf(),
        store: store.clone(),
        stats: RunStats {
            run: input.resume.as_ref().map_or(0, |r| r.run),
            continued_from: input.resume.as_ref().map(|r| r.previous_status),
            max_tool_calls: input.max_tool_calls,
            context_window: input.context_window,
            max_verify_attempts: limits.max_verify_attempts,
            reasoning_effort: input.reasoning_effort.clone(),
            model: input.model.clone(),
            server: input.server,
            ..RunStats::default()
        },
        last_verify: None,
        unchanged_since_failure: false,
        timeouts: std::collections::BTreeMap::new(),
        last_verify_state: repeats.verify,
        last_check_state: repeats.check,
        note: String::new(),
        account: String::new(),
        progress,
        stop: None,
        reminded: false,
        window_reminded: false,
        // Empty at the start of every run, resume included.
        guard: RepeatGuard::default(),
        todos: input
            .resume
            .as_ref()
            .map_or_else(Vec::new, |r| restore_from_history(&r.history)),
        pending_question: None,
        questions_asked: input
            .resume
            .as_ref()
            .map_or(0, |r| questions_in(&r.history)),
        screens: Screens::new(store.shots_dir(&input.id), input.project_root.clone()),
    };
    let started = Instant::now();
    // The baseline is part of the task's time budget, so it is taken before the loop starts.
    if input.screenshot.is_some() {
        let budget = Duration::from_secs(input.timeout_secs);
        let timeout = budget.min(Duration::from_secs(limits.check_timeout_secs));
        // The judging turns inside count as screenshot time, not model time.
        let timer = Instant::now();
        let protected = Snapshot::take_protected_tests(&run.sb);
        run.screens
            .capture_baseline(&input, run.sb.root(), timeout, &cancel, &run.progress)
            .await;
        run.settle_protected(protected);
        run.stats.phases.screenshot += timer.elapsed();
        run.rec.mark_seen();
    }
    let mut status = run.drive(backend, &input, limits, &cancel, started).await;
    run.stats.verify_context = match run.stop {
        Some(StopReason::TimeLimit) => VerifyContext::TimeLimit,
        Some(StopReason::ToolLimit | StopReason::Repeat | StopReason::ContextFull) => {
            // The model was stopped before finishing: still tell the caller whether its edits work.
            let changed = !compute_changes(&run.sb, &run.rec.touched()).is_empty();
            if let (true, Some(cmd)) = (changed, input.verify.as_deref()) {
                let remaining = Duration::from_secs(input.timeout_secs)
                    .saturating_sub(started.elapsed())
                    .max(Duration::from_secs(60))
                    .min(Duration::from_secs(limits.verify_timeout_secs));
                match run.run_verify(cmd, &input, remaining, &cancel).await {
                    None => status = TaskStatus::Cancelled,
                    Some(v) if v.passed => {
                        // The code works, but the model never said it was done.
                        status = TaskStatus::Success;
                        run.note.push_str(
                            "; verify passed, but the model never called finish, so the work may be incomplete; compare the diff with the task",
                        );
                    }
                    Some(_) => {}
                }
                match run.stop {
                    Some(StopReason::Repeat | StopReason::ContextFull) => VerifyContext::AfterStop,
                    _ => VerifyContext::AfterToolLimit,
                }
            } else {
                VerifyContext::Normal
            }
        }
        None => VerifyContext::Normal,
    };
    // A task stopped at a limit: its screens are checked once when the verify after the stop
    // passed, and the result never goes back to the model.
    let after_limit = matches!(
        run.stop,
        Some(StopReason::ToolLimit | StopReason::Repeat | StopReason::ContextFull)
    ) && status == TaskStatus::Success;
    if after_limit && input.screenshot.is_some() {
        let budget = Duration::from_secs(input.timeout_secs);
        run.rec.check_outside();
        let timer = Instant::now();
        let protected = Snapshot::take_protected_tests(&run.sb);
        let checked = run
            .screens
            .check(
                backend,
                &input,
                run.sb.root(),
                budget,
                limits.check_timeout_secs,
                started,
                &cancel,
                &run.progress,
            )
            .await;
        run.settle_protected(protected);
        run.stats.phases.screenshot += timer.elapsed();
        run.rec.mark_seen();
        if checked.is_none() {
            status = TaskStatus::Cancelled;
        }
    }
    let repeats = RepeatStates {
        verify: run.last_verify_state.take(),
        check: run.last_check_state.take(),
    };
    if let (Some(dir), Ok(bytes)) = (store.task_dir(&input.id), serde_json::to_vec(&repeats)) {
        let _ = std::fs::write(dir.join(REPEATS_FILE), bytes);
    }
    let files = run.file_state();
    run.screens.mark_stale_if_broken(status, &files);
    run.screens.publish(&mut run.stats);
    run.stats.elapsed = started.elapsed();
    let _ = run.rec.finalize();
    run.stats.mixed = run
        .rec
        .edited_outside()
        .iter()
        .map(|p| run.sb.relative(p))
        .collect();
    let mut changes = compute_changes(&run.sb, &run.rec.touched());
    let command_only: Vec<String> = run
        .rec
        .command_only()
        .iter()
        .map(|p| run.sb.relative(p))
        .collect();
    for c in &mut changes {
        c.by_command = command_only.contains(&c.rel);
    }
    let task_changes: Vec<_> = changes.iter().filter(|c| !c.by_command).collect();
    run.stats.files = task_changes.len() as u32;
    run.stats.lines_added = task_changes.iter().map(|c| c.added as u64).sum();
    run.stats.lines_removed = task_changes.iter().map(|c| c.removed as u64).sum();
    run.stats.language = crate::report::dominant_language(&task_changes);
    let mut note = if run.account.is_empty() {
        run.note.clone()
    } else {
        format!(
            "{}\nthe model's own account of the work (handdown has not checked it):\n{}",
            run.note, run.account
        )
    };
    // Only for a task that did not succeed: the final status, after the post-limit verify.
    if status != TaskStatus::Success && !run.todos.is_empty() {
        note.push_str(&format!(
            "\ntodo list at the end (the model's own claim; handdown has not checked it):\n{}",
            render_todos(&run.todos)
        ));
    }
    run.stats.failure = classify(status, run.stop, run.last_verify.as_ref());
    let report = render(
        &input.id,
        status,
        &changes,
        run.last_verify.as_ref(),
        input.verify.as_deref(),
        &run.stats,
        &note,
    );
    HarnessOutcome {
        status,
        report,
        stats: run.stats.clone(),
    }
}

/// The task's own files that differ from their original, with what each holds now (None =
/// deleted). A file holding its original content is left out, so putting an edit back gives
/// the earlier state again.
type WorkState = std::collections::BTreeMap<PathBuf, Option<String>>;

/// The last [`WorkState`] of each kind, saved in the task's folder so that a continued run
/// compares with the run before it.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct RepeatStates {
    verify: Option<WorkState>,
    check: Option<WorkState>,
}

const REPEATS_FILE: &str = "repeats.json";

fn content_hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Identifies one command the model can run: the check command, or a named command by its
/// working directory and its resolved command line (the filter included).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TimeoutKey(String);

pub(super) struct Run {
    /// The named commands of the project, resolved when the run started; empty = none.
    commands: Vec<NamedCommand>,
    store: TaskStore,
    pub(super) sb: Sandbox,
    pub(super) rec: TaskRecorder,
    pub(super) codegraph: Option<Arc<CodegraphClient>>,
    log_path: PathBuf,
    pub(super) stats: RunStats,
    last_verify: Option<VerifyResult>,
    /// The last verify failed and nothing was edited since: the next `finish` is refused,
    /// once, without running verify.
    unchanged_since_failure: bool,
    /// Per command (see [`TimeoutKey`]): how often it timed out, and the [`WorkState`] the
    /// last of those runs left. From the second on, the command is refused while the files
    /// still hold that. A run that ends without a timeout clears the entry.
    timeouts: std::collections::BTreeMap<TimeoutKey, (u32, WorkState)>,
    /// What [`Run::work_state`] gave just before the previous verify (and check) ran; None
    /// until one ran.
    last_verify_state: Option<WorkState>,
    last_check_state: Option<WorkState>,
    note: String,
    /// What the model says it finished and did not, asked for once when it is stopped.
    account: String,
    progress: ProgressSink,
    stop: Option<StopReason>,
    /// The near-limit reminder was already sent.
    reminded: bool,
    /// The context-window reminder was already sent.
    window_reminded: bool,
    /// Counts repeated identical tool calls; empty at the start of every run.
    guard: RepeatGuard,
    /// The model's own checklist, replaced whole by every `todo_write` call.
    pub(super) todos: Vec<Todo>,
    /// The question asked in the batch being run; only one is accepted per batch.
    pending_question: Option<String>,
    /// Questions earlier runs of this task asked.
    questions_asked: u32,
    /// The screenshot check of this task.
    screens: Screens,
}

/// The least time left for screen problems to be worth sending back to the model.
/// Added to the feedback when the verify command ran out of time instead of failing.
const VERIFY_TIMEOUT_HINT: &str = "\nThe command did not fail; it hung until it was stopped. In a test run \
this usually means a deadlock, a wait that nothing wakes up, or a loop that never ends in the code you wrote. \
Look for locks held across a wait, threads or tasks that are never joined or signalled, and channels that are \
never closed, then fix that instead of running the same command again.";

const MIN_FIX_ROUND: Duration = Duration::from_secs(30);
/// The tool result the model sees for an accepted `ask_cloud` call. Saved conversations mark
/// that message with `asks_cloud`, so this wording is free to change.
const QUESTION_SENT: &str =
    "Question sent. The task pauses now; the answer arrives in the next message.";
/// What `QUESTION_SENT` said up to v0.20.0, when a saved question was told by its text
/// alone. Never change it: tasks paused by those versions have nothing else to go by.
const LEGACY_QUESTION_SENT: &str =
    "Question sent. The task pauses now; the answer arrives in the next message.";
const MAX_QUESTION_CHARS: usize = 1000;

/// True when the conversation stops on a question the model never got an answer to.
pub(crate) fn awaits_answer(history: &[ChatMessage]) -> bool {
    history
        .iter()
        .rev()
        .take_while(|m| m.role == "tool")
        .any(is_question)
}

/// Whether a saved message is the result of an accepted question.
fn is_question(m: &ChatMessage) -> bool {
    m.role == "tool" && (m.asks_cloud || m.content.as_deref() == Some(LEGACY_QUESTION_SENT))
}

/// How many questions a saved conversation has had accepted.
fn questions_in(history: &[ChatMessage]) -> u32 {
    history.iter().filter(|m| is_question(m)).count() as u32
}

/// How long the "what is left" turn may take; the task's own time budget is not used for it.
const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(120);
const ACCOUNT_MAX_CHARS: usize = 2000;

/// Adds one finished tool call to `tools`: the time it took (`call_started` to now) minus
/// what the other phases grew while it ran (they never overlap, so nothing is double counted).
fn add_tools(stats: &mut RunStats, call_started: Instant, before: PhaseTimes) {
    let after = stats.phases;
    let measured = after.model.saturating_sub(before.model)
        + after.snapshot.saturating_sub(before.snapshot)
        + after.check.saturating_sub(before.check)
        + after.verify.saturating_sub(before.verify)
        + after.screenshot.saturating_sub(before.screenshot);
    stats.phases.tools += call_started.elapsed().saturating_sub(measured);
}

/// Times one model turn, also when the turn is dropped by a cancel or the task limit:
/// every early return of the code that waits for the model calls [`ModelTimer::add`] first.
struct ModelTimer {
    started: Instant,
}

impl ModelTimer {
    fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    /// Adds the waiting time so far to `phases.model`.
    fn add(&self, phases: &mut PhaseTimes) {
        phases.model += self.started.elapsed();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    ToolLimit,
    TimeLimit,
    /// The same call repeated 5 times with the same result, no file changed in between.
    Repeat,
    /// The conversation reached 90% of the model's context window.
    ContextFull,
}

/// One nudge to wrap up when few tool calls or little time is left.
pub fn limit_reminder(
    tool_calls: u32,
    max_calls: u32,
    elapsed: Duration,
    timeout: Duration,
    unfinished: &str,
) -> Option<String> {
    let calls_left = max_calls.saturating_sub(tool_calls);
    if calls_left == 0 {
        return None;
    }
    let low_calls = calls_left <= (max_calls / 8).max(3);
    let low_time = elapsed >= timeout * 4 / 5;
    if !(low_calls || low_time) {
        return None;
    }
    let minutes_left = timeout
        .saturating_sub(elapsed)
        .as_secs()
        .div_ceil(60)
        .max(1);
    let mut tip = format!(
        "Only {calls_left} tool calls left (about {minutes_left} minutes). \
Stop exploring: make the remaining edits now and call finish."
    );
    if !unfinished.is_empty() {
        tip.push_str(&format!("\nUnfinished: {unfinished}"));
    }
    Some(tip)
}

impl Run {
    async fn drive(
        &mut self,
        backend: &dyn ChatBackend,
        input: &TaskInput,
        limits: &Limits,
        cancel: &CancellationToken,
        started: Instant,
    ) -> TaskStatus {
        let mut tools = local_tool_defs(!input.deps.is_empty());
        if limits.max_questions > 0 {
            tools.push(ask_cloud_tool_def());
        }
        if input.check.is_some() {
            tools.push(check_tool_def());
        }
        if !self.commands.is_empty() {
            tools.push(command_tool_def(&commands::listing(&self.commands)));
        }
        if self.codegraph.is_some() {
            tools.extend(codegraph::tool_defs());
        }
        if input.web.is_some() {
            tools.extend(web_tool_defs(
                limits.max_web_searches > 0,
                limits.max_web_fetches > 0,
            ));
        }
        let mut messages = match &input.resume {
            Some(r) => {
                let mut m = r.history.clone();
                m.push(ChatMessage::user(r.instruction.clone()));
                m
            }
            None => vec![
                ChatMessage::system(system_prompt(
                    self.codegraph.is_some(),
                    input.check.is_some(),
                    !input.deps.is_empty(),
                    input.web.is_some(),
                    !self.commands.is_empty(),
                )),
                ChatMessage::user(task_message(
                    &input.task,
                    &input.files,
                    &input.protected_tests,
                )),
            ],
        };
        // Messages before this index are on disk; only whole batches are ever saved.
        let mut saved = input.resume.as_ref().map_or(0, |r| r.history.len());
        self.save_messages(&input.id, &messages, &mut saved);
        let budget = Duration::from_secs(input.timeout_secs);
        let sink = self.progress.clone();
        let on_delta = move |p: StreamPhase| {
            sink.update(|g| {
                g.phase = match p {
                    StreamPhase::Thinking => Phase::ModelThinking,
                    StreamPhase::Writing => Phase::ModelWriting,
                };
                g.turn_output_tokens += 1;
            })
        };

        for round in 0.. {
            if cancel.is_cancelled() {
                return TaskStatus::Cancelled;
            }
            if self.stats.tool_calls >= input.max_tool_calls {
                self.stop = Some(StopReason::ToolLimit);
                self.note = format!(
                    "stopped after {} tool calls without finishing",
                    self.stats.tool_calls
                );
                self.account = self
                    .ask_what_is_left(backend, &messages, input, cancel)
                    .await;
                return TaskStatus::GaveUp;
            }
            if started.elapsed() >= budget {
                self.stop = Some(StopReason::TimeLimit);
                self.note = format!("stopped after the {}s task time limit", budget.as_secs());
                return TaskStatus::GaveUp;
            }
            let request_len = messages.len();
            self.progress.update(|p| {
                p.model_turns += 1;
                p.phase = Phase::ModelThinking;
                p.turn_output_tokens = 0;
            });
            let request = ChatRequest {
                model: &input.model,
                messages: &messages,
                tools: &tools,
                reasoning_effort: input.reasoning_effort.as_deref(),
                thinking_budget: input.thinking_budget,
            };
            // A streaming turn never hits the idle timeout, so the task limit is enforced here.
            let turn = ModelTimer::new();
            let deadline = tokio::time::Instant::from_std(started + budget);
            let outcome = tokio::select! {
                _ = cancel.cancelled() => {
                    turn.add(&mut self.stats.phases);
                    return TaskStatus::Cancelled;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    turn.add(&mut self.stats.phases);
                    self.stop = Some(StopReason::TimeLimit);
                    self.note = format!("stopped after the {}s task time limit", budget.as_secs());
                    return TaskStatus::GaveUp;
                }
                r = backend.chat(request, &on_delta) => r,
            };
            turn.add(&mut self.stats.phases);
            let outcome = match outcome {
                Ok(o) => o,
                Err(LlmError::Http(status, body)) if is_context_overflow(status, &body) => {
                    self.stop = Some(StopReason::ContextFull);
                    self.note = "stopped: the conversation no longer fits the model's context \
window. Do not use continue_task on this task (its conversation is full); delegate the \
remaining work as a new task, or give the model server a larger window."
                        .into();
                    return TaskStatus::GaveUp;
                }
                Err(e) => {
                    self.note = e.to_string();
                    return TaskStatus::Error;
                }
            };
            self.count_turn(&outcome);
            // Ollama only says how large the window is once the model is loaded.
            if self.stats.model_turns == 1 && self.stats.context_window.is_none() {
                self.stats.context_window = tokio::time::timeout(
                    Duration::from_secs(5),
                    backend.context_length(&input.model),
                )
                .await
                .ok()
                .flatten();
            }
            let calls = outcome.message.tool_calls.clone().unwrap_or_default();
            messages.push(outcome.message);

            let mut logged = Vec::new();
            if calls.is_empty() {
                self.stats.tool_calls += 1;
                let n = self.stats.tool_calls;
                self.progress.update(|p| p.tool_calls = n);
                messages.push(ChatMessage::user(NUDGE));
            }
            let mut finished = None;
            let mut repeats = None;
            // The call that reached the stop count, if one did.
            let mut stuck = None;
            // `run_check` and `run_command` (in call order) and then `finish` run after the
            // other calls of the same batch, so the checks and the verify command see their
            // edits.
            let ordered =
                calls
                    .iter()
                    .filter(|c| {
                        !matches!(
                            c.function.name.as_str(),
                            "run_check" | "run_command" | "finish"
                        )
                    })
                    .chain(calls.iter().filter(|c| {
                        matches!(c.function.name.as_str(), "run_check" | "run_command")
                    }))
                    .chain(calls.iter().filter(|c| c.function.name == "finish"));
            for call in ordered {
                // `tools` gets this call's time minus what the other phases grew meanwhile.
                let call_start = Instant::now();
                let phases_before = self.stats.phases;
                if finished.is_some() {
                    // A second `finish` in the same batch: answer it, so the saved
                    // conversation has a result for every call, but do no work.
                    messages.push(ChatMessage::tool_result(
                        &call.id,
                        "ignored: the task already finished",
                    ));
                    continue;
                }
                self.stats.tool_calls += 1;
                let n = self.stats.tool_calls;
                self.progress.update(|p| p.tool_calls = n);
                let result = if call.function.name == "finish" {
                    if self.pending_question.is_some() {
                        // Waiting for the answer to the question: finish does nothing.
                        "ignored: waiting for the answer to your question".to_string()
                    } else {
                        match self
                            .finish(
                                backend,
                                &call.function.arguments,
                                input,
                                limits,
                                started,
                                cancel,
                            )
                            .await
                        {
                            FinishOutcome::Done(status, text) => {
                                finished = Some(status);
                                text
                            }
                            FinishOutcome::Retry(feedback) => feedback,
                        }
                    }
                } else if call.function.name == "ask_cloud" {
                    self.ask_cloud(&call.function.arguments, limits.max_questions)
                } else if call.function.name == "run_check" && input.check.is_some() {
                    self.progress.update(|p| {
                        p.phase = Phase::Tool("run_check".into());
                        p.last_tool = Some("run_check".into());
                    });
                    match self.run_check(input, limits, started, cancel).await {
                        Some(text) => text,
                        None => return TaskStatus::Cancelled,
                    }
                } else if call.function.name == "run_command" {
                    let name = serde_json::from_str::<serde_json::Value>(&call.function.arguments)
                        .ok()
                        .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(String::from))
                        .unwrap_or_default();
                    let label = if name.is_empty() {
                        "run_command".to_string()
                    } else {
                        format!("run_command {name}")
                    };
                    self.progress.update(|p| {
                        p.phase = Phase::Tool(label.clone());
                        p.last_tool = Some(label);
                    });
                    match self
                        .run_command(input, limits, started, cancel, &call.function.arguments)
                        .await
                    {
                        Some(text) => text,
                        None => return TaskStatus::Cancelled,
                    }
                } else if matches!(call.function.name.as_str(), "web_search" | "web_fetch") {
                    let name = &call.function.name;
                    self.progress.update(|p| {
                        p.phase = Phase::Tool(name.clone());
                        p.last_tool = Some(name.clone());
                    });
                    let time_left = budget.saturating_sub(started.elapsed());
                    let web = input.web.as_ref();
                    tokio::select! {
                        biased;
                        _ = cancel.cancelled() => return TaskStatus::Cancelled,
                        r = self.web_call(name, &call.function.arguments, web, limits, time_left) => r,
                    }
                } else {
                    let label = tool_label(&call.function.name, &call.function.arguments);
                    self.progress.update(|p| {
                        p.phase = Phase::Tool(label.clone());
                        p.last_tool = Some(label);
                    });
                    tokio::select! {
                        biased;
                        _ = cancel.cancelled() => return TaskStatus::Cancelled,
                        r = self.dispatch(&call.function.name, &call.function.arguments) => r,
                    }
                };
                add_tools(&mut self.stats, call_start, phases_before);
                let repeat =
                    self.guard
                        .observe(&call.function.name, &call.function.arguments, &result);
                if repeat == Repeat::Warn && repeats.is_none() {
                    repeats = Some(call.function.name.clone());
                }
                // Acted on after the batch, so `finish` can still end the task.
                if repeat == Repeat::Stop {
                    let args: String = call.function.arguments.chars().take(200).collect();
                    let args = one_line(&args);
                    stuck = Some(format!("{} {args}", call.function.name));
                }
                // A successful file edit changes the code since the last verify (a command
                // that changed files is noted where its snapshot is settled).
                if matches!(
                    call.function.name.as_str(),
                    "edit_file" | "create_file" | "delete_file" | "move_file"
                ) && !result.starts_with("Error:")
                {
                    self.unchanged_since_failure = false;
                }
                logged.push(json!({
                    "name": call.function.name,
                    "arguments": call.function.arguments,
                    "result": result.chars().take(500).collect::<String>(),
                }));
                let asks_cloud = call.function.name == "ask_cloud" && result == QUESTION_SENT;
                let mut reply = ChatMessage::tool_result(&call.id, result);
                reply.asks_cloud = asks_cloud;
                messages.push(reply);
            }
            if let Some(name) = repeats.filter(|_| self.pending_question.is_none()) {
                // Appended only after every tool result of the batch, never inserted.
                messages.push(ChatMessage::user(format!(
                    "You have made the same {name} call 3 times and got the same result. \
Do something different. If you cannot get further, call finish and say what is blocking you."
                )));
            }
            // The context guards apply only when `finish` did not end the task in this batch.
            let used = outcome.prompt_tokens + outcome.completion_tokens;
            let window = self
                .stats
                .context_window
                .filter(|_| used > 0 && finished.is_none());
            if let Some(window) = window.filter(|w| used * 100 >= w * 90) {
                self.stop = Some(StopReason::ContextFull);
                self.note = format!(
                    "stopped: the conversation reached {used} of the model's {window} token \
context. Do not use continue_task on this task (its conversation is full); delegate the \
remaining work as a new task."
                );
            } else if let (Some(call), None, true) =
                (stuck, finished, self.pending_question.is_none())
            {
                self.stop = Some(StopReason::Repeat);
                self.note = format!(
                    "stopped: the same call was repeated 5 times with the same result \
({call}) and no file changed in between"
                );
            }
            // A pending question pauses the task: no "what is left" turn, no verify. Not with a
            // full context: the answer could not be taken in any more.
            if let Some(question) = self.pending_question.take()
                && self.stop != Some(StopReason::ContextFull)
            {
                self.save_messages(&input.id, &messages, &mut saved);
                self.log(json!({
                    "round": round,
                    "request_messages": request_len,
                    "tool_calls": logged,
                    "cache_n": outcome.cache_n,
                    "prompt_tokens": outcome.prompt_tokens,
                    "completion_tokens": outcome.completion_tokens,
                }));
                self.stats.question = Some(question);
                self.note = "the local model is waiting for an answer: call continue_task \
with this task_id and instruction=<your answer>; if only the user can decide, ask them first."
                    .into();
                return TaskStatus::NeedsInput;
            }
            if matches!(
                self.stop,
                Some(StopReason::Repeat | StopReason::ContextFull)
            ) {
                self.save_messages(&input.id, &messages, &mut saved);
                self.log(json!({
                    "round": round,
                    "request_messages": request_len,
                    "tool_calls": logged,
                    "cache_n": outcome.cache_n,
                    "prompt_tokens": outcome.prompt_tokens,
                    "completion_tokens": outcome.completion_tokens,
                }));
                self.account = self
                    .ask_what_is_left(backend, &messages, input, cancel)
                    .await;
                return TaskStatus::GaveUp;
            }
            if let Some(window) = window
                && used * 100 >= window * 75
                && !self.window_reminded
            {
                // Appended after every tool result of the batch, never inserted.
                let mut tip = format!(
                    "The conversation is using {}% of the context window. \
Stop exploring: make the remaining edits now and call finish.",
                    used * 100 / window
                );
                let unfinished = unfinished_summary(&self.todos);
                if !unfinished.is_empty() {
                    tip.push_str(&format!("\nUnfinished: {unfinished}"));
                }
                messages.push(ChatMessage::user(tip));
                self.window_reminded = true;
            }
            if finished.is_none() && !self.reminded {
                let tip = limit_reminder(
                    self.stats.tool_calls,
                    input.max_tool_calls,
                    started.elapsed(),
                    budget,
                    &unfinished_summary(&self.todos),
                );
                if let Some(tip) = tip {
                    // Appended, never inserted: earlier messages stay byte-identical for the cache.
                    messages.push(ChatMessage::user(tip));
                    self.reminded = true;
                }
            }
            self.save_messages(&input.id, &messages, &mut saved);
            self.log(json!({
                "round": round,
                "request_messages": request_len,
                "tool_calls": logged,
                "cache_n": outcome.cache_n,
                "prompt_tokens": outcome.prompt_tokens,
                "completion_tokens": outcome.completion_tokens,
            }));
            if let Some(status) = finished {
                return status;
            }
        }
        unreachable!("loop exits by return")
    }

    /// Add one answered model turn to the run's numbers.
    fn count_turn(&mut self, outcome: &ChatOutcome) {
        self.stats.model_turns += 1;
        self.stats.peak_context = self.stats.peak_context.max(outcome.prompt_tokens);
        self.stats.completion_tokens += outcome.completion_tokens;
        self.stats.prompt_tokens += outcome.prompt_tokens;
        if let Some(cached) = outcome.cache_n {
            self.stats.cached_tokens += cached;
            self.stats.cache_reported_turns += 1;
        }
        if let Some(r) = outcome.reasoning_tokens {
            *self.stats.reasoning_tokens.get_or_insert(0) += r;
        }
        let context = outcome.prompt_tokens;
        self.progress.update(|p| p.context_tokens = context);
    }

    /// One last turn without tools, so a task that is stopped says what it finished
    /// and what it did not. Best effort: a failed or cancelled turn, or an empty answer, gives
    /// "" and the report keeps only the plain note. The turn is not saved in the conversation.
    async fn ask_what_is_left(
        &mut self,
        backend: &dyn ChatBackend,
        messages: &[ChatMessage],
        input: &TaskInput,
        cancel: &CancellationToken,
    ) -> String {
        let mut asked = messages.to_vec();
        asked.push(ChatMessage::user(ACCOUNT_REQUEST));
        self.progress.update(|p| {
            p.model_turns += 1;
            p.phase = Phase::ModelThinking;
            p.turn_output_tokens = 0;
        });
        let request = ChatRequest {
            model: &input.model,
            messages: &asked,
            tools: &[],
            reasoning_effort: input.reasoning_effort.as_deref(),
            thinking_budget: input.thinking_budget,
        };
        let ignore = |_: StreamPhase| {};
        let turn = ModelTimer::new();
        let outcome = tokio::select! {
            _ = cancel.cancelled() => {
                turn.add(&mut self.stats.phases);
                return String::new();
            }
            r = tokio::time::timeout(ACCOUNT_TIMEOUT, backend.chat(request, &ignore)) => match r {
                Ok(Ok(o)) => o,
                _ => {
                    turn.add(&mut self.stats.phases);
                    return String::new();
                }
            },
        };
        turn.add(&mut self.stats.phases);
        self.count_turn(&outcome);
        let text = outcome.message.content.unwrap_or_default();
        text.trim().chars().take(ACCOUNT_MAX_CHARS).collect()
    }

    /// What the files touched so far hold now.
    fn file_state(&self) -> FileState {
        self.rec
            .touched()
            .iter()
            .map(|(path, ..)| (path.clone(), std::fs::read(path).ok()))
            .collect()
    }

    /// The [`WorkState`] of now. Files only a command changed are left out: a log or lock
    /// file a check writes itself must not make the next run look like new work.
    fn work_state(&self) -> WorkState {
        let task_files = self.rec.task_files();
        self.rec
            .touched()
            .into_iter()
            .filter(|(path, ..)| task_files.contains(path))
            .filter_map(|(path, _, original)| {
                let now = std::fs::read(&path).ok();
                (now != original).then(|| (path, now.map(|bytes| content_hash(&bytes))))
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)] // each is a distinct input of one finish
    async fn finish(
        &mut self,
        backend: &dyn ChatBackend,
        raw_args: &str,
        input: &TaskInput,
        limits: &Limits,
        started: Instant,
        cancel: &CancellationToken,
    ) -> FinishOutcome {
        self.note = serde_json::from_str::<serde_json::Value>(raw_args)
            .ok()
            .and_then(|v| v.get("summary").and_then(|s| s.as_str()).map(String::from))
            .unwrap_or_default();
        let budget = Duration::from_secs(input.timeout_secs);
        // A failed verify the model has not acted on: the first unchanged `finish` is
        // refused without running verify, so no attempt is wasted on it.
        if std::mem::take(&mut self.unchanged_since_failure) {
            return FinishOutcome::Retry(
                "Nothing changed since the failed verification. Edit the files the errors point \
                 at, then call finish again; calling finish again runs the verification anyway."
                    .to_string(),
            );
        }
        let passed = match input.verify.as_deref() {
            // Nothing to verify: the screens still decide whether the model hears about them.
            None => true,
            Some(cmd) => {
                let remaining = budget
                    .saturating_sub(started.elapsed())
                    .max(Duration::from_secs(10))
                    .min(Duration::from_secs(limits.verify_timeout_secs));
                let Some(result) = self.run_verify(cmd, input, remaining, cancel).await else {
                    return FinishOutcome::Done(
                        TaskStatus::Cancelled,
                        "cancelled before verification finished".into(),
                    );
                };
                result.passed
            }
        };
        if passed {
            // The verify passed: check the screens, then tell the model what is broken.
            // The judging turns inside count as screenshot time, not model time.
            self.rec.check_outside();
            let timer = Instant::now();
            let protected = Snapshot::take_protected_tests(&self.sb);
            let checked = self
                .screens
                .check(
                    backend,
                    input,
                    self.sb.root(),
                    budget,
                    limits.check_timeout_secs,
                    started,
                    cancel,
                    &self.progress,
                )
                .await;
            self.settle_protected(protected);
            self.stats.phases.screenshot += timer.elapsed();
            self.rec.mark_seen();
            if checked.is_none() {
                return FinishOutcome::Done(
                    TaskStatus::Cancelled,
                    "cancelled before the screen check finished".into(),
                );
            }
            let files = self.file_state();
            self.screens.checked(files);
            // With too little time for another round the task ends as the success it is,
            // and the report carries the warning.
            let another_round = budget.saturating_sub(started.elapsed()) >= MIN_FIX_ROUND;
            return match another_round
                .then(|| self.screens.take_feedback())
                .flatten()
            {
                Some(text) => FinishOutcome::Retry(text),
                None => FinishOutcome::Done(TaskStatus::Success, "finished".into()),
            };
        }
        let timed_out = self.last_verify.as_ref().is_some_and(|v| v.timed_out);
        let feedback = format!(
            "Verification `{}` failed. Fix the problem, then call finish again.\n{}{}",
            input.verify.as_deref().unwrap_or_default(),
            self.last_verify.as_ref().map_or("", |v| v.detail.as_str()),
            if timed_out { VERIFY_TIMEOUT_HINT } else { "" }
        );
        if self.stats.verify_attempts >= limits.max_verify_attempts {
            FinishOutcome::Done(TaskStatus::VerifyFailed, truncate_output(feedback))
        } else {
            FinishOutcome::Retry(truncate_output(feedback))
        }
    }

    /// One `ask_cloud` call: an accepted question is remembered for after the batch and
    /// answered with `QUESTION_SENT`; every refusal is an `Error: …` string.
    fn ask_cloud(&mut self, raw_args: &str, max_questions: u32) -> String {
        let args = serde_json::from_str::<serde_json::Value>(raw_args).unwrap_or_default();
        let question = args["question"].as_str().unwrap_or_default().trim();
        if question.is_empty() {
            return "Error: the question is empty; ask a real question or call finish".into();
        }
        if self.pending_question.is_some() {
            return "Error: a question was already accepted in this batch; wait for the answer"
                .into();
        }
        if self.questions_asked >= max_questions {
            return "Error: no more questions for this task; use your best judgment and state \
the assumption in finish's summary"
                .into();
        }
        self.pending_question = Some(question.chars().take(MAX_QUESTION_CHARS).collect());
        QUESTION_SENT.to_string()
    }

    /// Run the verify command once and record it; None when cancelled meanwhile.
    async fn run_verify(
        &mut self,
        cmd: &str,
        input: &TaskInput,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Option<VerifyResult> {
        self.progress.update(|p| p.phase = Phase::Verify);
        self.rec.check_outside();
        // The state is taken before the command runs, so a command that rewrites files makes
        // the next verify not a repeat.
        let state = self.work_state();
        let protected = Snapshot::take_protected_tests(&self.sb);
        let timer = Instant::now();
        let result =
            run_verify_cancellable(cmd, self.sb.root(), timeout, cancel, &input.verify_env).await;
        self.stats.phases.verify += timer.elapsed();
        // Only the last verify counts: it is the one the report gives the result of.
        self.stats.verify_changed_tests = self.settle_protected(protected);
        // A verify may rewrite files too (a formatter, a lock file).
        self.rec.mark_seen();
        if cancel.is_cancelled() {
            return None;
        }
        if self.last_verify_state.as_ref() == Some(&state) {
            self.stats.verify_repeats += 1;
        }
        self.last_verify_state = Some(state);
        self.stats.verify_attempts += 1;
        let attempts = self.stats.verify_attempts;
        self.progress.update(|p| p.verify_attempts = attempts);
        self.unchanged_since_failure = !result.passed;
        self.last_verify = Some(result.clone());
        Some(result)
    }

    /// Put back protected tests changed by a verify or screenshot command, without recording
    /// anything else; true when there was something to put back.
    fn settle_protected(&mut self, snapshot: Option<Snapshot>) -> bool {
        let Some(snapshot) = snapshot else {
            return false;
        };
        let timer = Instant::now();
        let changes = snapshot.settle(&self.sb, &self.rec);
        self.stats.phases.snapshot += timer.elapsed();
        self.stats
            .protected
            .extend(changes.protected.iter().cloned());
        changes != CommandChanges::default()
    }

    /// Append `messages[*saved..]` to the task's saved conversation. A failure is only
    /// logged: the task goes on, it just could not be continued later.
    fn save_messages(&self, id: &str, messages: &[ChatMessage], saved: &mut usize) {
        match self.store.append_messages(id, &messages[*saved..]) {
            Ok(()) => *saved = messages.len(),
            Err(e) => tracing::warn!("cannot save the conversation of task {id}: {e}"),
        }
    }

    fn log(&self, entry: serde_json::Value) {
        use std::io::Write;
        if let Some(parent) = self.log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = writeln!(f, "{entry}");
        }
    }
}

enum FinishOutcome {
    /// The task ends; the text is the `finish` call's result in the saved conversation.
    Done(TaskStatus, String),
    Retry(String),
}

/// A string argument of a tool call; `null` and non-strings are absent.
fn arg_str(args: &serde_json::Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

#[cfg(test)]
mod question_tests {
    use super::*;

    /// A tool result as a version without `asks_cloud` saved it.
    const SAVED_BY_V0_20: &str = r#"{"role":"tool","content":"Question sent. The task pauses now; the answer arrives in the next message.","tool_call_id":"c1"}"#;

    #[test]
    fn a_question_saved_before_the_flag_is_still_known() {
        let history = [serde_json::from_str::<ChatMessage>(SAVED_BY_V0_20).unwrap()];
        assert!(!history[0].asks_cloud);
        assert!(awaits_answer(&history));
        assert_eq!(questions_in(&history), 1);
    }

    #[test]
    fn a_flagged_question_is_known_whatever_it_says() {
        let mut question = ChatMessage::tool_result("c1", "some later wording");
        question.asks_cloud = true;
        let history = [question, ChatMessage::tool_result("c2", "ok")];
        assert!(awaits_answer(&history));
        assert_eq!(questions_in(&history), 1);
        let answered = [history[0].clone(), ChatMessage::user("yes")];
        assert!(!awaits_answer(&answered));
        assert_eq!(questions_in(&answered), 1);
    }
}
