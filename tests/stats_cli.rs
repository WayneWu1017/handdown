//! `handdown stats` and `handdown models` through the real binary, over records written
//! like handdown writes them.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use handdown::report::RunStats;
use handdown::stats::{
    Correction, Delivery, RunRecord, TaskSize, TaskType, append, append_correction,
    corrections_path, stats_path,
};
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
        task_type: None,
        size: None,
    };
    let stats = RunStats {
        model_turns: 2,
        tool_calls: 3,
        verify_attempts: 1,
        elapsed: std::time::Duration::from_millis(10_000),
        prompt_tokens: 100,
        cached_tokens: 50,
        cache_reported_turns: 2,
        server: "llamacpp",
        ..RunStats::default()
    };
    RunRecord::new(&state, "iq3_s", ended_at - 10, ended_at, &stats)
}

/// A record of a run on the GPU the embedded database knows, with a model it has records for.
fn gpu_record(project: &Path, id: &str) -> RunRecord {
    let mut record = record(project, id, TaskStatus::Success, 1);
    record.server = Some("basalt".into());
    record.gpu = Some("NVIDIA GeForce RTX 5060 Ti".into());
    record.vram_gb = Some(16);
    record.model = "qwen4-nvfp4".into();
    record.task_type = Some(TaskType::CrossFile);
    record.size = Some(TaskSize::Medium);
    record
}

fn format_datetime_for_test(seconds: u64) -> String {
    let days = seconds / 86_400;
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    let within_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        within_day / 3_600,
        (within_day % 3_600) / 60
    )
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

/// `handdown models` with a config and a data dir of the caller's choice.
fn models_cmd(config: &Path, data: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_handdown"));
    c.arg("models")
        .args(args)
        .env("HANDDOWN_CONFIG", config)
        .env("HANDDOWN_DATA_DIR", data)
        .current_dir(data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

/// A config for `models_cmd`. With `gpu` set, the config names that GPU; with `None`, the
/// base URL is remote so the machine's own GPU is never detected and the GPU stays unknown.
fn models_config(dir: &Path, gpu: Option<(&str, u32)>) -> PathBuf {
    let config = dir.join("models-config.toml");
    let base_url = if gpu.is_some() {
        "http://127.0.0.1:1/v1"
    } else {
        "http://10.255.255.1:1/v1"
    };
    let mut text = format!("[llm]\nbase_url = \"{base_url}\"\n");
    if let Some((name, vram_gb)) = gpu {
        text.push_str(&format!(
            "\n[hardware]\ngpu = \"{name}\"\nvram_gb = {vram_gb}\n"
        ));
    }
    std::fs::write(&config, text).unwrap();
    config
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
fn mark_needs_at_least_one_field() {
    let d = tempfile::tempdir().unwrap();
    append(
        &stats_path(d.path()),
        &record(d.path(), "t1", TaskStatus::Success, 1),
    )
    .unwrap();
    let out = stats_cmd(d.path(), &["mark", "t1"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("delivery") && stderr.contains("--type") && stderr.contains("--size"),
        "{stderr}"
    );
}

#[test]
fn mark_unknown_id_fails() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &["mark", "unknown", "--delivery", "failed"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("no record") && stderr.contains("stats.jsonl"),
        "{stderr}"
    );
}

#[test]
fn mark_running_task_fails() {
    let d = tempfile::tempdir().unwrap();
    append(
        &stats_path(d.path()),
        &record(d.path(), "t1", TaskStatus::Success, 1),
    )
    .unwrap();
    let state = TaskState {
        id: "t1".into(),
        project_root: d.path().into(),
        task: "do it".into(),
        status: TaskStatus::Running,
        report: None,
        pid: 1,
        created_at: 0,
        heartbeat_at: now(),
        progress: None,
        runs: 1,
        task_type: None,
        size: None,
    };
    handdown::store::TaskStore::new(d.path())
        .unwrap()
        .save(&state)
        .unwrap();
    let out = stats_cmd(d.path(), &["mark", "t1", "--delivery", "failed"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("still running"));
}

#[test]
fn mark_works_after_the_project_is_deleted() {
    let d = tempfile::tempdir().unwrap();
    let project = d.path().join("project");
    std::fs::create_dir(&project).unwrap();
    append(
        &stats_path(d.path()),
        &record(&project, "t1", TaskStatus::Success, 1),
    )
    .unwrap();
    std::fs::remove_dir(&project).unwrap();
    let out = stats_cmd(
        d.path(),
        &[
            "mark",
            "t1",
            "--delivery",
            "independent",
            "--type",
            "tests",
            "--size",
            "large",
        ],
    )
    .output()
    .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let (corrections, _) = handdown::stats::load_corrections(&corrections_path(d.path())).unwrap();
    assert_eq!(corrections.len(), 1);
    assert_eq!(corrections[0].delivery, Some(Delivery::Independent));
    assert_eq!(corrections[0].task_type, Some(TaskType::Tests));
    assert_eq!(corrections[0].size, Some(TaskSize::Large));
}

#[test]
fn tasks_are_newest_first_and_show_delivery() {
    let d = tempfile::tempdir().unwrap();
    let mut old = record(d.path(), "old", TaskStatus::Success, 1);
    old.ended_at = now() - 100;
    let mut new = record(d.path(), "new", TaskStatus::GaveUp, 1);
    new.ended_at = now();
    append(&stats_path(d.path()), &old).unwrap();
    append(&stats_path(d.path()), &new).unwrap();
    append_correction(
        &corrections_path(d.path()),
        &Correction {
            id: "old".into(),
            at: old.ended_at + 1,
            delivery: Some(Delivery::Assisted),
            task_type: None,
            size: None,
            shortfall_cause: None,
            delegate_again: None,
        },
    )
    .unwrap();
    let out = stats_cmd(d.path(), &["--tasks"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    assert_eq!(lines[0], "id  date  status  delivery  project");
    assert!(lines[1].starts_with("new  "), "{stdout}");
    assert!(lines[1].contains("  gave_up  unconfirmed  "), "{stdout}");
    assert!(
        lines[1].contains(&format_datetime_for_test(new.ended_at)),
        "{stdout}"
    );
    assert!(
        lines[1].ends_with(&d.path().display().to_string()),
        "{stdout}"
    );
    assert!(lines[2].starts_with("old  "), "{stdout}");
    assert!(lines[2].contains("  success  assisted     "), "{stdout}");
}

#[test]
fn tasks_with_no_records_says_so() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &["--tasks"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "No tasks to show.\n");
}

#[test]
fn stats_rejects_a_bad_window() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &["--last", "soon"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("30d") && stderr.contains("12h"), "{stderr}");
}

#[test]
fn export_writes_the_default_file_and_prints_the_table() {
    let d = tempfile::tempdir().unwrap();
    append(
        &stats_path(d.path()),
        &record(d.path(), "t1", TaskStatus::Success, 1),
    )
    .unwrap();
    let export_path = d.path().join("handdown-export.json");
    std::fs::write(&export_path, "old contents").unwrap();
    let out = stats_cmd(d.path(), &["--export"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut table = stdout.lines();
    let (header, row) = (table.next().unwrap(), table.next().unwrap());
    assert_eq!(
        header.split_whitespace().collect::<Vec<_>>().join(" "),
        "server gpu vram_gb ram_gb model reasoning context_window task_type size language tasks \
         continued verify delivery"
    );
    assert!(row.starts_with("llamacpp"), "{stdout}");
    // Columns line up: a value starts where its column name does.
    assert_eq!(
        header.find("delivery"),
        row.find("independent:"),
        "{stdout}"
    );
    assert!(!stdout.contains('%'), "{stdout}");
    assert!(stdout.contains("skipped 0 tasks"), "{stdout}");
    assert!(stdout.contains("handdown-export.json"), "{stdout}");
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&export_path).unwrap()).unwrap();
    assert_eq!(json["format"], 2);
    assert_eq!(json["groups"][0]["tasks"], 1);
    assert!(json["groups"][0].get("skipped").is_none());
    assert!(json.get("skipped").is_none());
}

#[test]
fn export_rejects_conflicting_output_flags() {
    let d = tempfile::tempdir().unwrap();
    for args in [vec!["--export", "--json"], vec!["--export", "--tasks"]] {
        let out = stats_cmd(d.path(), &args).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("cannot be used with"), "{stderr}");
    }
}

#[test]
fn export_with_nothing_to_export_writes_no_file() {
    let d = tempfile::tempdir().unwrap();
    let out = stats_cmd(d.path(), &["--export"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("Nothing to export"));
    assert!(!d.path().join("handdown-export.json").exists());
}

#[test]
fn models_without_a_stats_file_works() {
    let d = tempfile::tempdir().unwrap();
    let config = models_config(d.path(), None);
    let out = models_cmd(&config, d.path(), &[]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    // No GPU configured: every GPU of the database is listed.
    assert!(
        stdout.contains("handdown config --gpu ... --vram-gb ..."),
        "{stdout}"
    );
    assert!(
        stdout.contains("NVIDIA GeForce RTX 5060 Ti 16 GB"),
        "{stdout}"
    );
    assert!(stdout.contains("Qwen4-35B-A3B-NVFP4"), "{stdout}");
}

#[test]
fn models_lists_the_configured_gpus_records() {
    let d = tempfile::tempdir().unwrap();
    let config = models_config(d.path(), Some(("NVIDIA GeForce RTX 5060 Ti", 16)));
    append(&stats_path(d.path()), &gpu_record(d.path(), "t1")).unwrap();
    let out = models_cmd(&config, d.path(), &[]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.starts_with("NVIDIA GeForce RTX 5060 Ti 16 GB\n"),
        "{stdout}"
    );
    // The record's model code is shown under the database name.
    assert!(stdout.contains("Qwen4-35B-A3B-NVFP4\n"), "{stdout}");
    // The local line is there, next to the public one.
    assert!(stdout.contains("  local   1 task:"), "{stdout}");
    // The other GPUs of the database are not listed.
    assert!(!stdout.contains("RTX 5090"), "{stdout}");
}

#[test]
fn models_skips_records_without_a_gpu() {
    let d = tempfile::tempdir().unwrap();
    let config = models_config(d.path(), Some(("NVIDIA GeForce RTX 5060 Ti", 16)));
    // A record with no GPU is never listed; it is counted in the last line.
    append(
        &stats_path(d.path()),
        &record(d.path(), "t1", TaskStatus::Success, 1),
    )
    .unwrap();
    let out = models_cmd(&config, d.path(), &[]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.ends_with("1 local tasks skipped: no GPU recorded.\n"),
        "{stdout}"
    );
}
