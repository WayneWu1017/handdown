//! One line per run in `<data>/stats.jsonl`: numbers only, never the task's text,
//! code, commands or command output.

use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::report::RunStats;
use crate::stats::{FailureKind, TaskSize, TaskType};
use crate::store::{TaskState, TaskStatus};
use crate::version;

/// How long each phase of the run took, in milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhasesMs {
    pub model: u64,
    pub tools: u64,
    pub snapshot: u64,
    pub check: u64,
    pub verify: u64,
    pub screenshot: u64,
}

/// One finished run, as one line of JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    /// Version of this record's layout.
    pub v: u32,
    /// handdown's build id.
    pub handdown: String,
    pub id: String,
    pub project: PathBuf,
    /// Which run of the task: 1, 2, ...
    pub run: u32,
    pub started_at: u64,
    pub ended_at: u64,
    pub status: TaskStatus,
    pub failure: Option<FailureKind>,
    pub model: String,
    pub turns: u32,
    pub tool_calls: u32,
    pub verify_attempts: u32,
    pub elapsed_ms: u64,
    pub phases_ms: PhasesMs,
    pub prompt_tokens: u64,
    /// Some only when every turn reported it.
    pub cached_tokens: Option<u64>,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub reasoning: Option<String>,
    #[serde(default)]
    pub context_window: Option<u64>,
    #[serde(default)]
    pub peak_context: Option<u64>,
    #[serde(default)]
    pub completion_tokens: Option<u64>,
    #[serde(default)]
    pub max_tool_calls: Option<u32>,
    #[serde(default)]
    pub task_type: Option<TaskType>,
    #[serde(default)]
    pub size: Option<TaskSize>,
    #[serde(default)]
    pub files: Option<u32>,
    #[serde(default)]
    pub lines_added: Option<u64>,
    #[serde(default)]
    pub lines_removed: Option<u64>,
    #[serde(default)]
    pub language: Option<String>,
    /// GPU used by the server for this run, when known.
    #[serde(default)]
    pub gpu: Option<String>,
    /// Total VRAM in GiB, rounded, when known.
    #[serde(default)]
    pub vram_gb: Option<u32>,
    /// System RAM of the inference machine in GiB, rounded, when known.
    #[serde(default)]
    pub ram_gb: Option<u32>,
    /// Check commands that really ran; old records do not have it.
    #[serde(default)]
    pub check_runs: Option<u32>,
    /// Of those, the ones on unchanged files; old records do not have it.
    #[serde(default)]
    pub check_repeats: Option<u32>,
    /// Verifies on unchanged files; old records do not have it.
    #[serde(default)]
    pub verify_repeats: Option<u32>,
}

impl RunRecord {
    pub fn new(
        state: &TaskState,
        model: &str,
        started_at: u64,
        ended_at: u64,
        stats: &RunStats,
    ) -> RunRecord {
        Self::new_with_hardware(
            state,
            model,
            started_at,
            ended_at,
            stats,
            &Default::default(),
        )
    }

    pub fn new_with_hardware(
        state: &TaskState,
        model: &str,
        started_at: u64,
        ended_at: u64,
        stats: &RunStats,
        hardware: &crate::hardware::Hardware,
    ) -> RunRecord {
        let phase = |d: std::time::Duration| d.as_millis() as u64;
        RunRecord {
            v: 1,
            handdown: version::build_id(),
            id: state.id.clone(),
            project: state.project_root.clone(),
            run: state.runs,
            started_at,
            ended_at,
            status: state.status,
            failure: stats.failure,
            model: model.to_string(),
            turns: stats.model_turns,
            tool_calls: stats.tool_calls,
            verify_attempts: stats.verify_attempts,
            elapsed_ms: stats.elapsed.as_millis() as u64,
            phases_ms: PhasesMs {
                model: phase(stats.phases.model),
                tools: phase(stats.phases.tools),
                snapshot: phase(stats.phases.snapshot),
                check: phase(stats.phases.check),
                verify: phase(stats.phases.verify),
                screenshot: phase(stats.phases.screenshot),
            },
            prompt_tokens: stats.prompt_tokens,
            cached_tokens: (stats.model_turns > 0
                && stats.cache_reported_turns == stats.model_turns)
                .then_some(stats.cached_tokens),
            server: (!stats.server.is_empty()).then(|| stats.server.to_string()),
            reasoning: stats.reasoning_effort.clone(),
            context_window: stats.context_window,
            peak_context: Some(stats.peak_context),
            completion_tokens: Some(stats.completion_tokens),
            max_tool_calls: Some(stats.max_tool_calls),
            task_type: state.task_type,
            size: state.size,
            files: Some(stats.files),
            lines_added: Some(stats.lines_added),
            lines_removed: Some(stats.lines_removed),
            language: stats.language.map(String::from),
            gpu: hardware.gpu.clone(),
            vram_gb: hardware.vram_gb,
            ram_gb: hardware.ram_gb,
            check_runs: Some(stats.check_runs),
            check_repeats: Some(stats.check_repeats),
            verify_repeats: Some(stats.verify_repeats),
        }
    }
}

/// `<data>/stats.jsonl`, where every run of every task is recorded.
pub fn stats_path(data_dir: &Path) -> PathBuf {
    data_dir.join("stats.jsonl")
}

/// Append one record as one line. A half-written last line left by a killed process gets a
/// newline first, so the new record stays readable on its own.
pub fn append(path: &Path, r: &RunRecord) -> io::Result<()> {
    append_json(path, r)
}

/// Append any JSON value using the run record's newline handling.
pub(crate) fn append_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    use std::io::{Read, Seek};
    let mut line = serde_json::to_string(value).map_err(io::Error::other)?;
    line.push('\n');
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(path)?;
    // The last byte of what is there already, read through the append position.
    let mut needs_newline = false;
    if let Ok(len) = f.seek(io::SeekFrom::End(0))
        && len > 0
    {
        let mut last = [0u8; 1];
        f.seek(io::SeekFrom::End(-1))?;
        needs_newline = f.read(&mut last)? == 1 && last[0] != b'\n';
    }
    if needs_newline {
        f.write_all(b"\n")?;
    }
    // One write of the whole line, so several processes writing at once stay one line each.
    f.write_all(line.as_bytes())
}

/// Every record of `path`, in order, and how many lines could not be read (a missing file
/// has none).
pub fn load(path: &Path) -> io::Result<(Vec<RunRecord>, usize)> {
    use std::io::BufRead;
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut records = Vec::new();
    let mut skipped = 0;
    // Split on bytes: a half-written line can end inside a character.
    for line in std::io::BufReader::new(file).split(b'\n') {
        let line = line?;
        if line.trim_ascii().is_empty() {
            continue;
        }
        match serde_json::from_slice::<RunRecord>(&line) {
            Ok(r) => records.push(r),
            Err(_) => skipped += 1,
        }
    }
    Ok((records, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::PhaseTimes;
    use std::time::Duration;

    fn record(id: &str, run: u32) -> RunRecord {
        let state = TaskState {
            id: id.into(),
            project_root: "/p/one".into(),
            task: "do it".into(),
            status: TaskStatus::Success,
            report: None,
            pid: 1,
            created_at: 0,
            heartbeat_at: 0,
            progress: None,
            runs: run,
            task_type: Some(TaskType::RefactorFix),
            size: Some(TaskSize::Small),
        };
        let stats = RunStats {
            model_turns: 2,
            tool_calls: 3,
            verify_attempts: 1,
            elapsed: Duration::from_millis(1500),
            phases: PhaseTimes {
                model: Duration::from_millis(900),
                ..PhaseTimes::default()
            },
            prompt_tokens: 300,
            cached_tokens: 200,
            cache_reported_turns: 2,
            server: "strata",
            reasoning_effort: Some("high".into()),
            context_window: Some(8192),
            peak_context: 1234,
            completion_tokens: 56,
            max_tool_calls: 40,
            files: 2,
            lines_added: 7,
            lines_removed: 3,
            language: Some("rust"),
            check_runs: 3,
            check_repeats: 1,
            verify_repeats: 2,
            failure: Some(FailureKind::ToolLimit),
            ..RunStats::default()
        };
        RunRecord::new_with_hardware(
            &state,
            "iq3_s",
            100,
            101,
            &stats,
            &crate::hardware::Hardware {
                gpu: Some("RTX 5060 Ti".into()),
                vram_gb: Some(16),
                ram_gb: Some(31),
            },
        )
    }

    #[test]
    fn record_carries_the_new_fields() {
        let r = record("t1", 1);
        assert_eq!(r.v, 1);
        assert_eq!(r.server.as_deref(), Some("strata"));
        assert_eq!(r.reasoning.as_deref(), Some("high"));
        assert_eq!(r.context_window, Some(8192));
        assert_eq!(r.peak_context, Some(1234));
        assert_eq!(r.completion_tokens, Some(56));
        assert_eq!(r.max_tool_calls, Some(40));
        assert_eq!(r.task_type, Some(TaskType::RefactorFix));
        assert_eq!(r.size, Some(TaskSize::Small));
        assert_eq!(r.files, Some(2));
        assert_eq!(r.lines_added, Some(7));
        assert_eq!(r.lines_removed, Some(3));
        assert_eq!(r.language.as_deref(), Some("rust"));
        assert_eq!(r.gpu.as_deref(), Some("RTX 5060 Ti"));
        assert_eq!(r.vram_gb, Some(16));
        assert_eq!(r.ram_gb, Some(31));
        assert_eq!(r.check_runs, Some(3));
        assert_eq!(r.check_repeats, Some(1));
        assert_eq!(r.verify_repeats, Some(2));
    }

    #[test]
    fn old_record_line_still_loads() {
        let d = tempfile::tempdir().unwrap();
        let path = stats_path(d.path());
        let old = serde_json::json!({
            "v": 1,
            "handdown": "test",
            "id": "old",
            "project": "/p",
            "run": 1,
            "started_at": 0,
            "ended_at": 1,
            "status": "success",
            "failure": null,
            "model": "m",
            "turns": 1,
            "tool_calls": 1,
            "verify_attempts": 1,
            "elapsed_ms": 1000,
            "phases_ms": {
                "model": 0, "tools": 0, "snapshot": 0,
                "check": 0, "verify": 0, "screenshot": 0
            },
            "prompt_tokens": 100,
            "cached_tokens": null
        });
        std::fs::write(&path, old.to_string() + "\n").unwrap();
        let (records, skipped) = load(&path).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(records.len(), 1);
        let r = &records[0];
        assert_eq!(r.server, None);
        assert_eq!(r.reasoning, None);
        assert_eq!(r.context_window, None);
        assert_eq!(r.peak_context, None);
        assert_eq!(r.completion_tokens, None);
        assert_eq!(r.max_tool_calls, None);
        assert_eq!(r.task_type, None);
        assert_eq!(r.size, None);
        assert_eq!(r.files, None);
        assert_eq!(r.lines_added, None);
        assert_eq!(r.lines_removed, None);
        assert_eq!(r.language, None);
        assert_eq!(r.gpu, None);
        assert_eq!(r.vram_gb, None);
        assert_eq!(r.ram_gb, None);
        assert_eq!(r.check_runs, None);
        assert_eq!(r.check_repeats, None);
        assert_eq!(r.verify_repeats, None);
    }

    #[test]
    fn append_then_load_round_trips() {
        let d = tempfile::tempdir().unwrap();
        let path = stats_path(d.path());
        let a = record("t1", 1);
        let b = record("t2", 2);
        append(&path, &a).unwrap();
        append(&path, &b).unwrap();
        let (got, skipped) = load(&path).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(got, vec![a, b]);
    }

    #[test]
    fn a_half_written_line_does_not_eat_the_next_record() {
        let d = tempfile::tempdir().unwrap();
        let path = stats_path(d.path());
        std::fs::write(&path, "{\"v\":1,\"id\":\"ab").unwrap();
        let r = record("t1", 1);
        append(&path, &r).unwrap();
        let (got, skipped) = load(&path).unwrap();
        assert_eq!(got, vec![r]);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn a_line_cut_inside_a_character_is_only_skipped() {
        let d = tempfile::tempdir().unwrap();
        let path = stats_path(d.path());
        // The first two of the three bytes of a Chinese character, as a killed process leaves.
        std::fs::write(&path, b"{\"project\":\"/p/\xe4\xb8").unwrap();
        let r = record("t1", 1);
        append(&path, &r).unwrap();
        let (got, skipped) = load(&path).unwrap();
        assert_eq!(got, vec![r]);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let d = tempfile::tempdir().unwrap();
        let path = stats_path(d.path());
        let mut json = serde_json::to_value(record("t1", 1)).unwrap();
        json["from_the_future"] = serde_json::json!({"x": 1});
        std::fs::write(&path, json.to_string() + "\n\n").unwrap();
        let (got, skipped) = load(&path).unwrap();
        assert_eq!(got, vec![record("t1", 1)]);
        assert_eq!(skipped, 0);
    }

    #[test]
    fn missing_file_is_empty() {
        let d = tempfile::tempdir().unwrap();
        let (got, skipped) = load(&stats_path(d.path())).unwrap();
        assert!(got.is_empty());
        assert_eq!(skipped, 0);
    }

    #[test]
    fn cached_tokens_only_when_every_turn_reported() {
        let mut stats = RunStats {
            model_turns: 2,
            cache_reported_turns: 1,
            cached_tokens: 50,
            ..RunStats::default()
        };
        let state = TaskState {
            id: "t1".into(),
            project_root: "/p".into(),
            task: "x".into(),
            status: TaskStatus::Success,
            report: None,
            pid: 1,
            created_at: 0,
            heartbeat_at: 0,
            progress: None,
            runs: 1,
            task_type: None,
            size: None,
        };
        assert_eq!(
            RunRecord::new(&state, "m", 0, 0, &stats).cached_tokens,
            None
        );
        stats.cache_reported_turns = 2;
        assert_eq!(
            RunRecord::new(&state, "m", 0, 0, &stats).cached_tokens,
            Some(50)
        );
    }
}
