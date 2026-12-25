//! Runs tasks in the background: per-project queueing, long-poll waiting, cancel, revert.

mod observe;
mod request;
mod start;
#[cfg(test)]
mod tests;

pub use request::{
    ContinueRequest, DelegateRequest, check_listed, effective_limits, effective_reasoning,
    effective_thinking_budget, plan_model, request_fields,
};

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::codegraph::CodegraphPool;
use crate::config::{Config, LlmConfig};
use crate::llm::ChatBackend;
use crate::progress::{Progress, ProgressSink};
use crate::report::RunStats;
use crate::stats::record::{RunRecord, append};
use crate::store::{HEARTBEAT_SECS, STALE_CONFIRM_SECS, TaskId, TaskState, TaskStore, now_secs};

#[derive(Clone)]
pub struct TaskManager {
    inner: Arc<Inner>,
}

struct Inner {
    backend: Arc<dyn ChatBackend>,
    config: Config,
    store: TaskStore,
    pool: CodegraphPool,
    log_dir: PathBuf,
    tasks: Mutex<HashMap<TaskId, Handle>>,
    project_locks: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
    /// Tasks whose `continue_task` is being set up right now.
    continuing: Mutex<std::collections::HashSet<TaskId>>,
    heartbeat: Duration,
    /// How long a waiter watches a stale heartbeat before declaring the task dead.
    stale_confirm: Duration,
    /// GPU information resolved for this manager's configured server.
    hardware: crate::hardware::Hardware,
}

struct Handle {
    state: watch::Receiver<TaskState>,
    progress: watch::Receiver<Progress>,
    cancel: CancellationToken,
    /// Set when a newer run of the task replaces this one: its heartbeat must stop writing.
    retired: Arc<std::sync::atomic::AtomicBool>,
    slot: Slot,
}

/// The last state meant for disk. Every write goes through its lock, so a heartbeat
/// can never land after (and overwrite) the final state.
type Slot = Arc<Mutex<Persisted>>;

struct Persisted {
    state: TaskState,
    /// False when the last save failed; the heartbeat keeps retrying until it succeeds.
    saved: bool,
}

/// What `cancel` found or did.
#[derive(Debug)]
pub enum CancelOutcome {
    /// The task had already ended; nothing was cancelled.
    AlreadyFinished(TaskState),
    /// Cancelled; this is its final state.
    Stopped(TaskState),
    /// Cancel requested, but it had not stopped within the grace period.
    Stopping,
    /// The task belongs to another handdown process, which is still alive.
    OtherSession,
}

impl TaskManager {
    pub fn new(
        backend: Arc<dyn ChatBackend>,
        config: Config,
        store: TaskStore,
        pool: CodegraphPool,
        log_dir: PathBuf,
    ) -> Self {
        // Do not probe here: production startup resolves detection and uses
        // `new_with_hardware`. This constructor is also used by tests and embedders,
        // which must not depend on the machine's nvidia-smi.
        let hardware = crate::hardware::Hardware {
            gpu: (!config.hardware.gpu.trim().is_empty())
                .then(|| config.hardware.gpu.trim().to_string()),
            vram_gb: (config.hardware.vram_gb != 0).then_some(config.hardware.vram_gb),
            ram_gb: (config.hardware.ram_gb != 0).then_some(config.hardware.ram_gb),
        };
        Self::new_with_hardware(backend, config, store, pool, log_dir, hardware)
    }

    /// Construct a manager with hardware already resolved for its server.
    /// Production callers use this after `hardware::resolve`; tests can inject it
    /// without running a system GPU probe.
    pub fn new_with_hardware(
        backend: Arc<dyn ChatBackend>,
        config: Config,
        store: TaskStore,
        pool: CodegraphPool,
        log_dir: PathBuf,
        hardware: crate::hardware::Hardware,
    ) -> Self {
        TaskManager {
            inner: Arc::new(Inner {
                backend,
                config,
                store,
                pool,
                log_dir,
                tasks: Mutex::new(HashMap::new()),
                project_locks: Mutex::new(HashMap::new()),
                continuing: Mutex::new(Default::default()),
                heartbeat: Duration::from_secs(HEARTBEAT_SECS),
                stale_confirm: Duration::from_secs(STALE_CONFIRM_SECS),
                hardware,
            }),
        }
    }

    /// The `[llm]` settings this manager runs with.
    pub fn llm_config(&self) -> &LlmConfig {
        &self.inner.config.llm
    }

    /// One line for `handdown_status`: can tasks search the web, and if not, why.
    pub fn web_line(&self) -> String {
        match crate::web::off_reason(&self.inner.config.web, &self.inner.config.limits) {
            None => "web search: on (Exa)".into(),
            Some(why) => format!("web search: off ({why})"),
        }
    }

    /// The GPU information resolved for this manager's server (as `hardware::resolve`
    /// returned it), used by the records block of `handdown_status`.
    pub fn hardware(&self) -> &crate::hardware::Hardware {
        &self.inner.hardware
    }

    /// Change how long a stale heartbeat is watched before a task counts as dead (tests).
    pub fn with_stale_confirm(mut self, confirm: Duration) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("with_stale_confirm before the manager is shared")
            .stale_confirm = confirm;
        self
    }

    /// Change the heartbeat interval (tests). Call before delegating anything.
    pub fn with_heartbeat(mut self, every: Duration) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("with_heartbeat before the manager is shared")
            .heartbeat = every;
        self
    }
}

impl Inner {
    /// Write one line to `<data>/stats.jsonl` and save the run's report in the task folder.
    /// A failure is only logged: the task's result stands.
    fn record_run(&self, state: &TaskState, model: &str, started_at: u64, stats: &RunStats) {
        let record = RunRecord::new_with_hardware(
            state,
            model,
            started_at,
            now_secs(),
            stats,
            &self.hardware,
        );
        if let Err(e) = append(&self.store.stats_path(), &record) {
            tracing::warn!("cannot record the run of task {}: {e}", state.id);
        }
        if let Some(report) = state.report.as_deref()
            && let Err(e) = self.store.save_report(&state.id, state.runs, report)
        {
            tracing::warn!("cannot save the report of task {}: {e}", state.id);
        }
    }

    /// Record a status change: on disk (with a fresh heartbeat) and for waiters.
    fn publish(&self, slot: &Slot, tx: &watch::Sender<TaskState>, state: &TaskState) {
        let mut stored = slot.lock().unwrap();
        stored.state = TaskState {
            heartbeat_at: now_secs(),
            ..state.clone()
        };
        stored.saved = match self.store.save(&stored.state) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("cannot persist task {} (will retry): {e}", state.id);
                false
            }
        };
        let _ = tx.send(state.clone());
    }
}

/// Rewrite an unfinished task's state every `inner.heartbeat`, with its progress, so
/// other processes can tell it is alive. Once the task has ended it only retries a
/// final state whose save failed, then stops.
async fn heartbeat(
    inner: Arc<Inner>,
    slot: Slot,
    sink: ProgressSink,
    retired: Arc<std::sync::atomic::AtomicBool>,
) {
    loop {
        tokio::time::sleep(inner.heartbeat).await;
        let mut stored = slot.lock().unwrap();
        // A newer run of the same task owns the state file now.
        if retired.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let finished = stored.state.status.is_finished();
        if finished && stored.saved {
            return;
        }
        if !finished {
            stored.state.heartbeat_at = now_secs();
            stored.state.progress = Some(sink.get());
        }
        match inner.store.save(&stored.state) {
            Ok(()) => stored.saved = true,
            Err(e) => tracing::warn!("cannot write state of task {}: {e}", stored.state.id),
        }
    }
}
