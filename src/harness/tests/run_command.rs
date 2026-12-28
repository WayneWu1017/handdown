use super::*;
use crate::commands;
use crate::config::{CommandEntry, CommandsConfig};
use std::collections::BTreeMap;

/// A `[commands]` table of plain `run` entries.
fn table(pairs: &[(&str, &str)]) -> CommandsConfig {
    let mut map = BTreeMap::new();
    for (name, run) in pairs {
        map.insert((*name).to_string(), CommandEntry::Run((*run).to_string()));
    }
    CommandsConfig::Table(map)
}

fn with_commands(e: &Env, cfg: CommandsConfig) -> TaskInput {
    let mut inp = input(e, None);
    inp.commands = cfg;
    inp
}

/// `echo made > made.txt`, then exit 0 (`&` joins two commands for cmd, `&&` for sh).
fn makes_made() -> &'static str {
    if cfg!(windows) {
        "echo made> made.txt"
    } else {
        "echo made > made.txt"
    }
}

/// `echo made > made.txt && echo x >> CLAUDE.md`, then exit 0.
fn makes_made_and_touches_protected() -> &'static str {
    if cfg!(windows) {
        "echo made> made.txt& echo x>> CLAUDE.md"
    } else {
        "echo made > made.txt && echo x >> CLAUDE.md"
    }
}

/// `echo made > made.txt && ping -n 30 127.0.0.1 >nul` (sh: `sleep 30`), then exit 0.
fn slow_makes_made() -> &'static str {
    if cfg!(windows) {
        "echo made> made.txt& ping -n 30 127.0.0.1 >nul"
    } else {
        "echo made > made.txt && sleep 30"
    }
}

/// Appends a line to `calls.log` in the working directory, then exits 0.
fn counts_calls() -> &'static str {
    if cfg!(windows) {
        "echo x>> calls.log"
    } else {
        "echo x >> calls.log"
    }
}

/// Appends a line to both `src/a.txt` and `src/b.txt` (as a formatter would rewrite
/// both), then exits 0.
fn formats_both() -> &'static str {
    if cfg!(windows) {
        "echo x>> src/a.txt& echo x>> src/b.txt"
    } else {
        "echo x >> src/a.txt && echo x >> src/b.txt"
    }
}

/// A `test` command whose filter version runs `sh -c 'echo "$1" > filter.txt' _ {filter}`.
fn echo_filter() -> CommandEntry {
    CommandEntry::Full(crate::config::CommandEntryFull {
        run: "exit 0".into(),
        // `sh -c '...' _ {filter}`: `$1` is the filter, so nothing else is expanded.
        filter: Some("sh -c 'echo \"$1\" > filter.txt' _ {filter}".to_string()),
    })
}

/// The edit of `src/a.txt` the other test modules use.
fn edit_call() -> serde_json::Value {
    json!({"path": "src/a.txt", "old_text": "hello", "new_text": "bye"})
}

/// The `run_command` result of a command that made `made.txt`.
fn made_line() -> &'static str {
    "files changed by this command: `made.txt`"
}

fn path(e: &Env, rel: &str) -> std::path::PathBuf {
    e.proj.path().join(rel)
}

#[tokio::test]
async fn tool_is_offered_only_with_commands() {
    // No named commands: no tool, and the prompt does not mention run_command.
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    run(&e, &b, None, limits()).await;
    assert!(
        b.tool_names
            .lock()
            .unwrap()
            .iter()
            .all(|names| !names.contains(&"run_command".to_string()))
    );
    let plain = b.requests()[0][0].content.clone().unwrap();
    assert!(!plain.contains("run_command"), "{plain}");

    // `commands = false`: still nothing.
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    let inp = with_commands(&e, CommandsConfig::Enabled(false));
    run_input(&e, &b, inp, limits()).await;
    assert!(
        b.tool_names
            .lock()
            .unwrap()
            .iter()
            .all(|names| !names.contains(&"run_command".to_string()))
    );
    let plain = b.requests()[0][0].content.clone().unwrap();
    assert!(!plain.contains("run_command"), "{plain}");

    // A command is configured: the tool is offered, its description lists it, and the
    // prompt says run_command may be used but no other command.
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    let inp = with_commands(&e, table(&[("gen", makes_made())]));
    run_input(&e, &b, inp, limits()).await;
    assert!(
        b.tool_names
            .lock()
            .unwrap()
            .iter()
            .all(|names| names.contains(&"run_command".to_string()))
    );
    let prompt = b.requests()[0][0].content.clone().unwrap();
    assert!(prompt.contains("run_command"), "{prompt}");
    assert!(
        prompt.contains("You still cannot run any other command"),
        "{prompt}"
    );
    let cfg = table(&[("gen", makes_made())]);
    let listing = commands::listing(&commands::resolve(e.proj.path(), &cfg));
    assert!(listing.contains("gen"), "{listing}");
    let def = command_tool_def(&listing);
    assert_eq!(def.name, "run_command");
    assert!(def.description.contains("gen"), "{}", def.description);
    let required = def.parameters["required"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(required.iter().any(|v| v == "name"), "{required:?}");
    assert!(!required.contains(&json!("dir")));
    assert!(!required.contains(&json!("filter")));
}

/// A `format` command that runs inside an independent git repo the root's `.gitignore`
/// hides (`backend/`) is tracked there: the file the formatter rewrote is one the task never
/// touched, so it is put back and the report says so. (`cargo fmt` is always there: the
/// project's own checks need it.)
#[tokio::test]
async fn a_format_command_inside_a_hidden_repo_is_tracked() {
    let e = env();
    std::fs::write(e.proj.path().join(".gitignore"), "backend/\n").unwrap();
    let backend = e.proj.path().join("backend");
    std::fs::create_dir_all(backend.join(".git")).unwrap();
    std::fs::create_dir_all(backend.join("src")).unwrap();
    std::fs::write(
        backend.join("Cargo.toml"),
        "[package]\nname = \"backend\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let unformatted = "fn main(){println!(\"x\");}\n";
    std::fs::write(backend.join("src/main.rs"), unformatted).unwrap();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "format", "dir": "backend"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, CommandsConfig::Enabled(true));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(
        results[0].starts_with("backend: format passed"),
        "{results:?}"
    );
    assert!(results[0].contains("`backend/src/main.rs`"), "{results:?}");
    assert_eq!(
        std::fs::read_to_string(backend.join("src/main.rs")).unwrap(),
        unformatted
    );
    assert!(
        out.report
            .contains("WARNING: a command that rewrites files changed files"),
        "{}",
        out.report
    );
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn command_runs_after_edits_and_its_changes_can_be_reverted() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        // run_command is listed first on purpose: it runs after the edit.
        crate::testing::multi_tool_turn(&[
            ("run_command", json!({"name": "gen"})),
            ("edit_file", edit_call()),
        ]),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("gen", makes_made())]));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(results[0].starts_with("edited src/a.txt"), "{results:?}");
    assert!(
        results[1].starts_with("gen passed") && results[1].contains(made_line()),
        "{results:?}"
    );
    assert!(path(&e, "made.txt").is_file());
    assert!(
        out.report.contains("commands: gen (passed)"),
        "{}",
        out.report
    );
    assert!(out.report.contains("made.txt (new, +1)"), "{}", out.report);
    // revert_task takes the edit back and leaves what only the command made...
    let report = e.store.revert("t1", false).unwrap();
    assert_eq!(report.kept_command_changes, ["made.txt"], "{report:?}");
    assert!(path(&e, "made.txt").is_file());
    assert_eq!(
        std::fs::read_to_string(path(&e, "src/a.txt")).unwrap(),
        "hello\n"
    );
    // ...until force.
    let report = e.store.revert("t1", true).unwrap();
    assert!(!path(&e, "made.txt").exists(), "{report:?}");
    assert_consistent(&saved(&e));
}

/// The `format` command keeps its change only for the task's own file: `src/b.txt`,
/// which only the command touched, goes back to what it held before.
#[tokio::test]
async fn the_format_command_keeps_only_the_tasks_own_files() {
    let e = env();
    std::fs::write(path(&e, "src/b.txt"), "hi\n").unwrap();
    let b = ScriptedBackend::new(vec![
        crate::testing::multi_tool_turn(&[
            ("run_command", json!({"name": "format"})),
            ("edit_file", edit_call()),
        ]),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("format", formats_both())]));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(results[1].contains("put back"), "{results:?}");
    // b.txt is back to its original; a.txt keeps the edit plus the command's change.
    assert_eq!(
        std::fs::read_to_string(path(&e, "src/b.txt")).unwrap(),
        "hi\n"
    );
    let a = std::fs::read_to_string(path(&e, "src/a.txt")).unwrap();
    assert_eq!(a.lines().collect::<Vec<_>>(), ["bye", "x"], "in {a:?}");
    assert!(
        out.report
            .contains("WARNING: a command that rewrites files changed files"),
        "{}",
        out.report
    );
    assert_consistent(&saved(&e));
}

/// Any command that runs with `--fix` or `--write` settles like `format`, whatever its name.
#[tokio::test]
async fn a_command_with_fix_or_write_keeps_only_the_tasks_own_files() {
    for flag in ["--fix", "--write"] {
        let e = env();
        std::fs::write(path(&e, "src/b.txt"), "hi\n").unwrap();
        let comment = if cfg!(windows) { "& rem" } else { "#" };
        let run = format!("{} {comment} {flag}", formats_both());
        let b = ScriptedBackend::new(vec![
            crate::testing::multi_tool_turn(&[
                ("run_command", json!({"name": "lint"})),
                ("edit_file", edit_call()),
            ]),
            tool_turn("finish", json!({"summary": "done"})),
        ]);
        let inp = with_commands(&e, table(&[("lint", &run)]));
        let (out, _) = run_input(&e, &b, inp, limits()).await;
        assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
        assert_eq!(
            std::fs::read_to_string(path(&e, "src/b.txt")).unwrap(),
            "hi\n",
            "{flag}"
        );
        assert!(
            out.report
                .contains("WARNING: a command that rewrites files changed files"),
            "{}",
            out.report
        );
        assert_consistent(&saved(&e));
    }
}

/// The same command under another name, without `--fix` or `--write`, keeps both files.
#[tokio::test]
async fn another_name_keeps_every_file_a_command_changed() {
    let e = env();
    std::fs::write(path(&e, "src/b.txt"), "hi\n").unwrap();
    let b = ScriptedBackend::new(vec![
        crate::testing::multi_tool_turn(&[
            ("run_command", json!({"name": "gen"})),
            ("edit_file", edit_call()),
        ]),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("gen", formats_both())]));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // Both files keep the command's change.
    assert_eq!(
        std::fs::read_to_string(path(&e, "src/b.txt"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["hi", "x"]
    );
    let a = std::fs::read_to_string(path(&e, "src/a.txt")).unwrap();
    assert_eq!(a.lines().collect::<Vec<_>>(), ["bye", "x"], "in {a:?}");
    assert!(
        !out.report
            .contains("WARNING: a command that rewrites files"),
        "{}",
        out.report
    );
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn protected_file_written_by_a_command_is_restored() {
    let e = env();
    std::fs::write(path(&e, "CLAUDE.md"), "rules\n").unwrap();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("gen", makes_made_and_touches_protected())]));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(
        results[0].contains("protected files restored: `CLAUDE.md`"),
        "{results:?}"
    );
    assert_eq!(
        std::fs::read_to_string(path(&e, "CLAUDE.md")).unwrap(),
        "rules\n"
    );
    assert!(path(&e, "made.txt").is_file());
    // The recorder does not hold the protected file.
    assert!(!out.report.contains("changed: CLAUDE.md"), "{}", out.report);
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn cancelled_command_still_records_changes() {
    let e = env();
    let b = ScriptedBackend::new(vec![tool_turn("run_command", json!({"name": "gen"}))]);
    let inp = with_commands(&e, table(&[("gen", slow_makes_made())]));
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        c2.cancel();
    });
    let start = Instant::now();
    let out = run_task(
        &b,
        inp,
        &limits(),
        None,
        &e.store,
        &e.log,
        cancel,
        ProgressSink::new(Progress::default()).0,
    )
    .await;
    assert_eq!(out.status, TaskStatus::Cancelled, "{}", out.report);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
    // The command had created the file before it was cancelled; revert with force removes it.
    assert!(path(&e, "made.txt").is_file());
    let report = e.store.revert("t1", true).unwrap();
    assert!(report.deleted.iter().any(|r| r == "made.txt"), "{report:?}");
    assert!(!path(&e, "made.txt").exists());
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn command_limit_counts_only_runs() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "nope"})),
        tool_turn("run_command", json!({"name": "gen"})),
        // Same call, same result as the first one: the guard must not count a command
        // that ran.
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.max_command_calls = 2;
    let inp = with_commands(&e, table(&[("gen", makes_made())]));
    let (out, _) = run_input(&e, &b, inp, l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // The unknown name is refused and does not count: both `gen` calls run (the third call
    // is identical to the second, which proves the guard ignores it) and the limit is 2.
    let first = tool_results(&b.requests()[1]);
    assert!(first[0].starts_with("Error: no command nope"), "{first:?}");
    let second = tool_results(&b.requests()[2]);
    assert!(second[1].starts_with("gen passed"), "{second:?}");
    let third = tool_results(&b.requests()[3]);
    assert!(third[2].starts_with("gen passed"), "{third:?}");
    assert!(
        out.report.contains("commands: gen (passed), gen (passed)"),
        "{}",
        out.report
    );
    // The refused call never ran: gen is the only thing that made a file.
    assert!(path(&e, "made.txt").is_file());
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn bad_filter_runs_nothing() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "test", "filter": "a b"})),
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut inp = input(&e, None);
    let mut map = BTreeMap::new();
    map.insert(
        "gen".to_string(),
        CommandEntry::Run(counts_calls().to_string()),
    );
    map.insert("test".to_string(), echo_filter());
    inp.commands = CommandsConfig::Table(map);
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let first = tool_results(&b.requests()[1]);
    assert!(first[0].starts_with("Error: invalid filter"), "{first:?}");
    // Nothing ran: no filter.txt.
    assert!(!path(&e, "filter.txt").exists());
    let second = tool_results(&b.requests()[2]);
    assert!(second[1].starts_with("gen passed"), "{second:?}");
    assert!(path(&e, "calls.log").is_file());
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn changed_package_script_is_refused() {
    let e = env();
    std::fs::write(
        path(&e, "package.json"),
        r#"{"name": "app", "version": "1.0.0", "scripts": {"test": "echo testing"}}"#,
    )
    .unwrap();
    let b = ScriptedBackend::new(vec![
        tool_turn(
            "edit_file",
            json!({"path": "package.json", "old_text": "\"test\":", "new_text": "\"pretest\": \"echo pre\", \"test\":"}),
        ),
        tool_turn("run_command", json!({"name": "test"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, CommandsConfig::Enabled(true));
    let cmds = commands::resolve(e.proj.path(), &inp.commands);
    let test = commands::find(&cmds, ".", "test").expect("test command");
    assert_eq!(test.run, "npm run test");
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[2]);
    assert!(results[1].starts_with("Error:"), "{results:?}");
    // The `pretest` script was added after the detection, so the scripts differ.
    assert!(
        results[1].contains("scripts of package.json changed during this task"),
        "{results:?}"
    );
    // Nothing ran.
    assert!(!out.report.contains("commands:"), "{}", out.report);
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn run_check_changes_are_recorded() {
    let e = env();
    let check = if cfg!(windows) {
        "echo made> made.txt"
    } else {
        "echo made > made.txt"
    };
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut inp = with_commands(&e, table(&[("gen", makes_made())]));
    inp.check = Some(check.into());
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(
        results[0].starts_with("check passed")
            && results[0].contains("files changed by this check: `made.txt`"),
        "{results:?}"
    );
    assert!(path(&e, "made.txt").is_file());
    assert!(out.report.contains("checks: 1"), "{}", out.report);
    assert!(
        out.report
            .contains("changed while commands ran: made.txt (new, +1)"),
        "{}",
        out.report
    );
    let report = e.store.revert("t1", true).unwrap();
    assert!(!path(&e, "made.txt").exists(), "{report:?}");
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn a_deleted_package_json_refuses_the_script() {
    let e = env();
    std::fs::write(
        path(&e, "package.json"),
        r#"{"scripts": {"test": "echo testing"}}"#,
    )
    .unwrap();
    let b = ScriptedBackend::new(vec![
        tool_turn("delete_file", json!({"path": "package.json"})),
        tool_turn("run_command", json!({"name": "test"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, CommandsConfig::Enabled(true));
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    let results = tool_results(&b.requests()[2]);
    assert!(results[1].starts_with("Error:"), "{results:?}");
    assert!(!out.report.contains("commands:"), "{}", out.report);
}

#[tokio::test]
async fn a_long_list_of_changed_files_says_how_many_more() {
    let e = env();
    let many = if cfg!(windows) {
        "for /L %i in (10,1,34) do @echo x> f%i.txt"
    } else {
        "for i in $(seq 10 34); do echo x > f$i.txt; done"
    };
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("gen", many)]));
    run_input(&e, &b, inp, limits()).await;
    let results = tool_results(&b.requests()[1]);
    assert!(results[0].ends_with("… and 5 more"), "{results:?}");
}

/// A command that rewrites files counts as an edit: the next `finish` runs verify again.
#[tokio::test]
async fn a_command_that_changes_files_allows_the_next_verify() {
    let e = env();
    let verify = if cfg!(windows) {
        "if exist made.txt (exit 0) else (exit 1)"
    } else {
        "test -f made.txt"
    };
    let b = ScriptedBackend::new(vec![
        tool_turn("finish", json!({"summary": "first"})),
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "second"})),
    ]);
    let mut inp = input(&e, Some(verify));
    inp.commands = table(&[("gen", makes_made())]);
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(out.report.contains("2/3 verify attempts"), "{}", out.report);
}

#[tokio::test]
async fn a_project_that_grew_over_the_limit_runs_no_more_commands() {
    let e = env();
    let grow = if cfg!(windows) {
        "echo x>> calls.log & fsutil file createnew big.bin 105000000 >nul"
    } else {
        "echo x >> calls.log; dd if=/dev/zero of=big.bin bs=1 count=0 seek=105000000 2>/dev/null"
    };
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("run_command", json!({"name": "gen"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let inp = with_commands(&e, table(&[("gen", grow)]));
    run_input(&e, &b, inp, limits()).await;
    let results = tool_results(&b.requests()[2]);
    assert!(results[1].starts_with("Error:"), "{results:?}");
    assert!(results[1].contains("over 100 MB"), "{results:?}");
    let log = std::fs::read_to_string(path(&e, "calls.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "{log:?}");
}

#[tokio::test]
async fn a_protected_test_written_by_a_command_is_restored() {
    let e = env();
    std::fs::create_dir(path(&e, "tests")).unwrap();
    std::fs::write(path(&e, "tests/api.rs"), "original\n").unwrap();
    let write = if cfg!(windows) {
        "echo changed> tests\\api.rs"
    } else {
        "echo changed > tests/api.rs"
    };
    let mut inp = input(&e, None);
    inp.commands = table(&[("touch", write)]);
    inp.protected_tests = vec!["tests/".into()];
    let b = ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "touch"})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let out = run_input(&e, &b, inp, limits()).await.0;
    assert_eq!(
        std::fs::read_to_string(path(&e, "tests/api.rs")).unwrap(),
        "original\n"
    );
    assert!(
        out.report.contains("WARNING: protected files changed"),
        "{}",
        out.report
    );
    assert!(!out.stats.verify_changed_tests);
}
