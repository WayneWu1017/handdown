//! Someone else (the cloud agent, another agent, the user) edits the project while a command
//! of the task is running. Those edits are not the task's.

use super::*;
use std::path::Path;

/// Says it is running by writing `running.txt`, then takes about 3 seconds: long enough for
/// the other edit to land inside the command, however slow the machine.
fn slow_command() -> &'static str {
    if cfg!(windows) {
        "echo x>running.txt & ping -n 4 127.0.0.1 >nul"
    } else {
        "echo x>running.txt; sleep 3"
    }
}

/// Run a task whose only work is a slow `run_check`, and call `other` in the middle of it.
/// The check command itself only writes its marker.
async fn run_with_concurrent_edit(e: &Env, other: fn(&Path)) -> String {
    let mut inp = input(e, Some("exit 0"));
    inp.check = Some(slow_command().into());
    let backend = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let root = e.proj.path().to_path_buf();
    let someone_else = tokio::spawn(async move {
        let start = Instant::now();
        while !root.join("running.txt").exists() {
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "the check never ran"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        other(&root);
    });
    let (out, _) = run_input(e, &backend, inp, limits()).await;
    someone_else.await.unwrap();
    out.report
}

fn read(e: &Env, rel: &str) -> Option<String> {
    std::fs::read_to_string(e.proj.path().join(rel)).ok()
}

#[tokio::test]
async fn another_agents_edits_are_not_reported_as_the_tasks() {
    let e = env();
    std::fs::create_dir(e.proj.path().join("docs")).unwrap();
    std::fs::write(e.proj.path().join("docs/notes.md"), "before\n").unwrap();

    let report = run_with_concurrent_edit(&e, |root| {
        std::fs::write(root.join("docs/notes.md"), "their edit\n").unwrap();
        std::fs::write(root.join("docs/new.md"), "their new file\n").unwrap();
    })
    .await;

    assert!(report.contains("\nchanged: (none)\n"), "{report}");
    let line = report
        .lines()
        .find(|l| l.starts_with("changed while commands ran: "))
        .expect(&report);
    assert!(
        line.contains("docs/new.md (new, +1)") && line.contains("docs/notes.md (+1 -1)"),
        "{report}"
    );
}

#[tokio::test]
async fn reverting_the_task_keeps_another_agents_edits() {
    let e = env();
    std::fs::create_dir(e.proj.path().join("docs")).unwrap();
    std::fs::write(e.proj.path().join("docs/notes.md"), "before\n").unwrap();

    run_with_concurrent_edit(&e, |root| {
        std::fs::write(root.join("docs/notes.md"), "their edit\n").unwrap();
        std::fs::write(root.join("docs/new.md"), "their new file\n").unwrap();
    })
    .await;
    e.store.revert("t1", false).unwrap();

    assert_eq!(read(&e, "docs/notes.md").as_deref(), Some("their edit\n"));
    assert_eq!(read(&e, "docs/new.md").as_deref(), Some("their new file\n"));
}

/// Protected files are still put back, so a command cannot plant instructions, but what
/// was there is kept and the report says so.
#[tokio::test]
async fn another_agents_edits_to_protected_files_are_saved_and_reported() {
    let e = env();
    std::fs::write(e.proj.path().join("CLAUDE.md"), "before\n").unwrap();
    std::fs::create_dir(e.proj.path().join(".claude")).unwrap();

    let report = run_with_concurrent_edit(&e, |root| {
        std::fs::write(root.join("CLAUDE.md"), "their edit\n").unwrap();
        std::fs::write(root.join(".claude/notes.md"), "their new file\n").unwrap();
    })
    .await;

    assert_eq!(read(&e, "CLAUDE.md").as_deref(), Some("before\n"));
    assert_eq!(read(&e, ".claude/notes.md"), None);
    let line = report
        .lines()
        .find(|l| l.starts_with("WARNING: protected files changed"))
        .expect(&report);
    for (name, content) in [
        ("CLAUDE.md", "their edit\n"),
        ("notes.md", "their new file\n"),
    ] {
        let saved = line
            .split("the replaced version is in ")
            .skip(1)
            .map(|rest| rest.split(')').next().unwrap())
            .find(|path| path.ends_with(&format!("-{name}.bak")))
            .expect(line);
        assert_eq!(read(&e, saved).as_deref(), Some(content), "{saved}");
    }
}

/// A file a command changed first and an editing tool wrote afterwards: a revert takes the
/// edit back and keeps what the command did; `force` takes both back.
#[tokio::test]
async fn an_edit_after_a_command_change_reverts_to_what_the_command_left() {
    let e = env();
    std::fs::write(e.proj.path().join("notes.txt"), "before\n").unwrap();
    let mut inp = input(&e, Some("exit 0"));
    inp.check = Some("echo generated>notes.txt".into());
    let backend = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn(
            "create_file",
            json!({"path": "extra.txt", "content": "x\n"}),
        ),
        tool_turn("read_file", json!({"path": "notes.txt"})),
        tool_turn(
            "edit_file",
            json!({"path": "notes.txt", "old_text": "generated", "new_text": "edited"}),
        ),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &backend, inp, limits()).await;
    // Written by an editing tool too, so it is listed as the task's change.
    let changed = out
        .report
        .lines()
        .find(|l| l.starts_with("changed: "))
        .expect(&out.report);
    assert!(changed.contains("notes.txt"), "{}", out.report);

    let reverted = e.store.revert("t1", false).unwrap();
    assert!(reverted.kept_command_changes.is_empty(), "{reverted:?}");
    assert_eq!(read(&e, "notes.txt").unwrap().trim(), "generated");
    assert_eq!(read(&e, "extra.txt"), None);

    e.store.revert("t1", true).unwrap();
    assert_eq!(read(&e, "notes.txt").as_deref(), Some("before\n"));
}
