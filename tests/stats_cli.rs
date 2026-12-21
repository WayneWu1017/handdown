//! `handdown stats` through the real binary, over records written like handdown writes them.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use handdown::report::RunStats;
use handdown::stats::{RunRecord, append, stats_path};
use handdown::store::{TaskState, TaskStatus};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// One record of a finished run, built the way the manager builds it.
fn record(project: &Path, id: &str, status: TaskStatus, run: u32) -> RunRecord {
    let ended_at = now();
    let state = TaskState {
        id: id.into(),
        project_root: project.to_path_buf(),
        task: "do it".into(),
        status,
        report: None,
        pid: 1,
        created_at: ended_at - 60,
        heartbeat_at: ended_at,
        progress: None,
        runs: run,
    };
    let stats = RunStats {
        model_turns: 2,
        tool_calls: 3,
        verify_attempts: 1,
        elapsed: std::time::Duration::from_millis(10_000),
        prompt_tokens: 100,
        cached_tokens: 50,
        cache_reported_turns: 2,
        ..RunStats::default()
    };
    RunRecord::new(&state, "iq3_s", ended_at - 10, ended_at, &stats)
}

fn stats_cmd(data: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_handdown"));
    c.arg("stats")
        .args(args)
        .env("HANDDOWN_DATA_DIR", data)
        .current_dir(data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

#[test]
fn stats_without_records_says_where_it_looks() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &[]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("No runs recorded yet"), "{stdout}");
    assert!(stdout.contains("stats.jsonl"), "{stdout}");
}

#[test]
fn stats_prints_a_summary() {
    let d = tempfile::tempdir().unwrap();
    let path = stats_path(d.path());
    append(&path, &record(d.path(), "t1", TaskStatus::Success, 1)).unwrap();
    append(&path, &record(d.path(), "t2", TaskStatus::GaveUp, 1)).unwrap();
    let out = stats_cmd(d.path(), &[]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.starts_with("handdown stats: 2 tasks, 2 runs\n"),
        "{stdout}"
    );
}

#[test]
fn stats_json_is_parseable() {
    let d = tempfile::tempdir().unwrap();
    let path = stats_path(d.path());
    append(&path, &record(d.path(), "t1", TaskStatus::Success, 1)).unwrap();
    append(&path, &record(d.path(), "t2", TaskStatus::GaveUp, 1)).unwrap();
    let out = stats_cmd(d.path(), &["--json"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["tasks"], 2);
}

/// The project folder is gone; the path as written in the record still matches.
#[test]
fn stats_finds_a_deleted_project() {
    let d = tempfile::tempdir().unwrap();
    let missing: PathBuf = d.path().join("gone").join("no-such-project").to_path_buf();
    let path = stats_path(d.path());
    append(&path, &record(&missing, "t1", TaskStatus::Success, 1)).unwrap();
    let out = stats_cmd(d.path(), &["--project", &missing.display().to_string()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.starts_with("handdown stats: 1 task, 1 run\n"),
        "{stdout}"
    );
}

#[test]
fn stats_says_when_nothing_matches() {
    let d = tempfile::tempdir().unwrap();
    let path = stats_path(d.path());
    append(&path, &record(d.path(), "t1", TaskStatus::Success, 1)).unwrap();
    let other = d.path().join("another");
    let out = stats_cmd(d.path(), &["--project", &other.display().to_string()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("No runs match"), "{stdout}");
}

#[test]
fn stats_accepts_a_huge_window() {
    let d = tempfile::tempdir().unwrap();
    let path = stats_path(d.path());
    append(&path, &record(d.path(), "t1", TaskStatus::Success, 1)).unwrap();
    let out = stats_cmd(d.path(), &["--last", "999999999d"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("handdown stats: 1 task"), "{stdout}");
}

#[test]
fn stats_rejects_a_bad_window() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &["--last", "soon"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("30d") && stderr.contains("12h"), "{stderr}");
}
