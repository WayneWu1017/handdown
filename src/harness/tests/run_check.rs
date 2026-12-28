use super::*;

/// A check command that passes only when `src/a.txt` contains `bye`.
fn check_wants_bye() -> &'static str {
    if cfg!(windows) {
        r"findstr bye src\a.txt >nul"
    } else {
        "grep -q bye src/a.txt"
    }
}

/// Appends a line to `calls.log` on every run, then exits 0.
fn check_counts_calls() -> &'static str {
    if cfg!(windows) {
        "echo x>> calls.log"
    } else {
        "echo x >> calls.log"
    }
}

fn slow_command() -> &'static str {
    if cfg!(windows) {
        "ping -n 30 127.0.0.1 >nul"
    } else {
        "sleep 30"
    }
}

/// Prints `stuck` on stdout, then `slow_command()`'s hang: the output is there when the
/// kill comes.
fn slow_after_print(stuck: &str) -> &'static str {
    if cfg!(windows) {
        Box::leak(format!("echo {stuck}& {}", slow_command()).into_boxed_str())
    } else {
        Box::leak(format!("echo {stuck}; {}", slow_command()).into_boxed_str())
    }
}

fn edit_call() -> serde_json::Value {
    json!({"path": "src/a.txt", "old_text": "hello", "new_text": "bye"})
}

/// The `edit_call()` edit put back the way it came.
fn edit_revert() -> serde_json::Value {
    json!({"path": "src/a.txt", "old_text": "bye", "new_text": "hello"})
}

/// A verify command that fails once and passes afterwards. The marker is written outside
/// the project, so the verify command leaves no file for the task to be charged with.
fn once_failing_verify(proj: &std::path::Path) -> String {
    let marker = proj.join("verify-once.marker");
    if cfg!(windows) {
        format!(
            "if exist {} (exit 0) else (echo fail& echo.> {}& exit 1)",
            marker.display(),
            marker.display()
        )
    } else {
        format!(
            "test -f '{}' || {{ echo fail; touch '{}'; exit 1; }}",
            marker.display(),
            marker.display()
        )
    }
}

fn with_check(e: &Env, verify: Option<&str>, check: &str) -> TaskInput {
    let mut inp = input(e, verify);
    inp.check = Some(check.into());
    inp
}

/// The same input as a `continue_task` run of it: an empty saved conversation.
fn with_resume(mut inp: TaskInput) -> TaskInput {
    inp.resume = Some(crate::harness::Resume {
        history: Vec::new(),
        instruction: "continue".into(),
        run: 2,
        previous_status: TaskStatus::Success,
    });
    inp
}

#[tokio::test]
async fn check_tool_is_offered_only_with_a_check_command() {
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    run(&e, &b, None, limits()).await;
    assert!(
        b.tool_names
            .lock()
            .unwrap()
            .iter()
            .all(|names| !names.contains(&"run_check".to_string()))
    );
    assert!(!local_tool_defs(false).iter().any(|d| d.name == "run_check"));

    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    run_input(&e, &b, with_check(&e, None, "exit 0"), limits()).await;
    assert!(
        b.tool_names
            .lock()
            .unwrap()
            .iter()
            .all(|names| names.contains(&"run_check".to_string()))
    );
}

#[tokio::test]
async fn prompt_mentions_run_check_only_when_available() {
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    run(&e, &b, None, limits()).await;
    let plain = b.requests()[0][0].content.clone().unwrap();
    assert!(!plain.contains("run_check"));

    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    run_input(&e, &b, with_check(&e, None, "exit 0"), limits()).await;
    let with = b.requests()[0][0].content.clone().unwrap();
    assert!(with.contains("run_check"));
}

#[tokio::test]
async fn run_check_failure_then_pass_then_finish_still_verifies() {
    let e = env();
    let check = if cfg!(windows) {
        "if exist ok.marker (exit 0) else (echo compile error E0308& echo.> ok.marker& exit 1)"
    } else {
        "test -f ok.marker || { echo compile error E0308; touch ok.marker; exit 1; }"
    };
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit_call()),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, Some("exit 0"), check), limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // The checks did not use up a verify attempt; finish ran the real verify once.
    assert!(out.report.contains("1/3 verify attempts"), "{}", out.report);
    assert!(
        out.report.contains("checks: 2 (last: passed)"),
        "{}",
        out.report
    );
    let reqs = b.requests();
    let first = tool_results(&reqs[2]);
    assert!(first.last().unwrap().contains("E0308"), "{first:?}");
    assert!(first.last().unwrap().starts_with("check failed (exit 1)"));
    let second = tool_results(&reqs[3]);
    assert_eq!(second.last().unwrap(), "check passed");
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn run_check_runs_after_edits_in_the_same_batch() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        // run_check is listed first on purpose.
        crate::testing::multi_tool_turn(&[("run_check", json!({})), ("edit_file", edit_call())]),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_wants_bye()), limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(results[0].starts_with("edited src/a.txt"), "{results:?}");
    assert_eq!(results[1], "check passed", "{results:?}");
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn run_check_limit_blocks_the_command() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.max_check_calls = 2;
    let (out, p) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let log = std::fs::read_to_string(e.proj.path().join("calls.log")).unwrap();
    assert_eq!(log.lines().count(), 2, "{log:?}");
    let third = tool_results(&b.requests()[3]);
    assert!(third.last().unwrap().contains("check limit reached"));
    // The refused call still counts as a tool call: 3 checks + finish.
    assert_eq!(p.tool_calls, 4);
    assert!(out.report.contains("checks: 3"), "{}", out.report);
}

#[tokio::test]
async fn check_twice_on_unchanged_files_counts_one_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 1);
    assert_eq!(out.stats.verify_repeats, 0);
    assert_eq!(out.stats.verify_attempts, 0);
}

#[tokio::test]
async fn a_check_after_an_edit_is_not_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        // The edit is listed before the checks on purpose: they run after it.
        crate::testing::multi_tool_turn(&[("edit_file", edit_call())]),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 1);
}

#[tokio::test]
async fn an_edit_between_two_checks_makes_the_second_not_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("edit_file", edit_call()),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 0);
}

#[tokio::test]
async fn a_second_edit_of_the_same_file_is_not_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit_call()),
        tool_turn("run_check", json!({})),
        tool_turn(
            "create_file",
            json!({"path": "src/b.txt", "content": "one\n"}),
        ),
        tool_turn("run_check", json!({})),
        tool_turn(
            "edit_file",
            json!({"path": "src/b.txt", "old_text": "one", "new_text": "two"}),
        ),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 3, "{}", out.report);
    assert_eq!(out.stats.check_repeats, 0);
}

#[tokio::test]
async fn an_edit_reverted_between_the_checks_is_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("edit_file", edit_call()),
        tool_turn("edit_file", edit_revert()),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 1);
}

#[tokio::test]
async fn a_file_edited_and_put_back_between_the_checks_is_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn(
            "create_file",
            json!({"path": "src/b.txt", "content": "new\n"}),
        ),
        tool_turn("delete_file", json!({"path": "src/b.txt"})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 1);
}

#[tokio::test]
async fn a_refused_check_over_the_limit_is_not_counted() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.max_check_calls = 2;
    let (out, p) = run_input(&e, &b, with_check(&e, None, check_counts_calls()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // The refused call still counts as a tool call: 3 checks + finish.
    assert_eq!(p.tool_calls, 4);
    // Only the two checks that ran are counted, and neither is a repeat of the other.
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 1);
}

#[tokio::test]
async fn a_check_followed_by_finish_is_not_a_verify_repeat() {
    let e = env();
    // The check and the verify command are the same string; they are tracked separately.
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(
        &e,
        &b,
        with_check(&e, Some(check_counts_calls()), check_counts_calls()),
        limits(),
    )
    .await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(out.stats.check_runs, 1);
    assert_eq!(out.stats.check_repeats, 0);
    assert_eq!(out.stats.verify_attempts, 1);
    assert_eq!(out.stats.verify_repeats, 0);
}

#[tokio::test]
async fn a_verify_again_on_unchanged_files_counts_one_repeat() {
    let e = env();
    // The first verify fails; the second finish is refused ("nothing changed") and runs no
    // verify; the third finish runs verify again although no file changed, so one of the
    // two attempts is a repeat.
    let b = ScriptedBackend::new(vec![
        tool_turn("finish", json!({"summary": "first try"})),
        tool_turn("finish", json!({"summary": "same again"})),
        tool_turn("finish", json!({"summary": "third try"})),
    ]);
    let verify = once_failing_verify(e.proj.path());
    let (out, p) = run_input(&e, &b, input(&e, Some(&verify)), limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(p.verify_attempts, 2);
    assert_eq!(out.stats.verify_repeats, 1);
    // The check side stayed untouched by any of it.
    assert_eq!(out.stats.check_runs, 0);
    assert_eq!(out.stats.check_repeats, 0);
}

#[tokio::test]
async fn a_verify_after_an_edit_is_not_a_repeat() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("finish", json!({"summary": "first try"})),
        tool_turn("edit_file", edit_call()),
        tool_turn("finish", json!({"summary": "fixed"})),
    ]);
    let verify = once_failing_verify(e.proj.path());
    let (out, p) = run_input(&e, &b, input(&e, Some(&verify)), limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // Verify ran before and after the edit: different work, no repeat.
    assert_eq!(p.verify_attempts, 2);
    assert_eq!(out.stats.verify_repeats, 0);
}

#[tokio::test]
async fn a_cancelled_check_counts_nothing() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(800)).await;
        c2.cancel();
    });
    let out = run_task(
        &b,
        with_check(&e, None, slow_command()),
        &limits(),
        None,
        &e.store,
        &e.log,
        cancel,
        ProgressSink::new(Progress::default()).0,
    )
    .await;
    assert_eq!(out.status, TaskStatus::Cancelled, "{}", out.report);
    // A cancelled check is not a run, and the second one never started.
    assert_eq!(out.stats.check_runs, 0);
    assert_eq!(out.stats.check_repeats, 0);
}

#[tokio::test]
async fn a_continued_run_counts_repeats_against_the_run_before() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    run_input(&e, &b, with_check(&e, None, check_counts_calls()), limits()).await;
    // A fresh script for the second run: a continued run sends the saved conversation.
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(
        &e,
        &b,
        with_resume(with_check(&e, None, check_counts_calls())),
        limits(),
    )
    .await;
    // The files did not change since the last check of the first run, so the first check
    // of this run is a repeat too.
    assert_eq!(out.stats.check_runs, 2);
    assert_eq!(out.stats.check_repeats, 2);
}

#[tokio::test]
async fn run_check_timeout_is_reported() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.check_timeout_secs = 1;
    let (out, _) = run_input(&e, &b, with_check(&e, None, slow_command()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(results[0].contains("timed out"), "{results:?}");
    // Nothing was printed before the kill, so the result says so.
    assert!(
        results[0].contains("nothing was printed before it was stopped"),
        "{results:?}"
    );
    // The first timeout names what usually keeps a command from exiting.
    assert!(results[0].contains("unresolved promise"), "{results:?}");
    assert!(
        out.report.contains("checks: 1 (last: failed)"),
        "{}",
        out.report
    );
}

/// A timed-out check shows the last lines the command printed before the kill.
#[tokio::test]
async fn a_check_timeout_shows_its_last_output() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.check_timeout_secs = 1;
    let (out, _) = run_input(
        &e,
        &b,
        with_check(&e, None, slow_after_print("hanging-here")),
        l,
    )
    .await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let results = tool_results(&b.requests()[1]);
    assert!(results[0].contains("timed out"), "{results:?}");
    assert!(results[0].contains("hanging-here"), "{results:?}");
}

/// The same check must not run a third time on unchanged files: after its second timeout
/// the next call is refused without running the check, and the refusal counts as no check
/// call. A change to a file through the tools lifts the refusal; the call after the edit
/// times out again, so the next call is refused until the next change.
#[tokio::test]
async fn a_check_that_times_out_twice_is_refused_until_a_file_changes() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("edit_file", edit_call()),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.check_timeout_secs = 1;
    // The check writes no file of its own, so nothing changes between its runs.
    let (out, _) = run_input(&e, &b, with_check(&e, None, slow_command()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // The first two calls timed out; the third was refused without running the check.
    let refused = tool_results(&b.requests()[3]);
    let last_result = refused.last().unwrap();
    assert!(last_result.starts_with("Error:"), "{refused:?}");
    assert!(last_result.contains("timed out twice"), "{refused:?}");
    assert!(last_result.contains("unresolved promise"), "{refused:?}");
    // The edit lifted the refusal: the check ran again (turn 5) and timed out, and the
    // call after it (turn 6) is refused again.
    let after = tool_results(&b.requests()[5]);
    let last_result = after.last().unwrap();
    assert!(
        last_result.contains("timed out") && !last_result.starts_with("Error:"),
        "{after:?}"
    );
    let again = tool_results(&b.requests()[6]);
    let last_result = again.last().unwrap();
    assert!(last_result.starts_with("Error:"), "{again:?}");
    assert!(last_result.contains("timed out twice"), "{again:?}");
    // Refused calls are neither check calls nor runs.
    assert_eq!(out.stats.check_calls, 3);
    assert_eq!(out.stats.check_runs, 3);
    assert_consistent(&saved(&e));
}

/// A check that finishes (passes or fails, not times out) resets the count: the next
/// timeout alone does not refuse the command.
#[tokio::test]
async fn a_finished_check_run_resets_the_timeout_count() {
    // Passes on the first call and hangs on every later one. It writes a file, so the
    // state that counts is the one a run leaves behind.
    let check = if cfg!(windows) {
        "if exist ok.marker (ping -n 30 127.0.0.1 >nul) else (echo.> ok.marker)"
    } else {
        "if [ -f ok.marker ]; then sleep 30; else touch ok.marker; fi"
    };
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let mut l = limits();
    l.check_timeout_secs = 1;
    let (out, _) = run_input(&e, &b, with_check(&e, None, check), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    // The first check passed; the second timed out and the call after it (request 3) still
    // ran: the finished first run reset the count, so one timeout alone does not refuse.
    let second = tool_results(&b.requests()[3]);
    let last_result = second.last().unwrap();
    assert!(
        last_result.contains("timed out") && !last_result.starts_with("Error:"),
        "{second:?}"
    );
    // This is the second timeout: the call after it (request 4) is refused.
    let refused = tool_results(&b.requests()[4]);
    let last_result = refused.last().unwrap();
    assert!(last_result.starts_with("Error:"), "{refused:?}");
    assert!(last_result.contains("timed out twice"), "{refused:?}");
    assert_eq!(out.stats.check_calls, 3);
    assert_eq!(out.stats.check_runs, 3);
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn cancel_interrupts_run_check() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        c2.cancel();
    });
    let start = Instant::now();
    let out = run_task(
        &b,
        with_check(&e, None, slow_command()),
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
    assert_consistent(&saved(&e));
}
