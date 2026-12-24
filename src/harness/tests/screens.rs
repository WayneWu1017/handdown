use super::*;
use crate::testing::Looked;

/// Copies `src/a.txt` into the screenshot folder as `page.png`, so the screen is "changed"
/// whenever the model edits `hello` to `bye`.
fn shots_cmd() -> &'static str {
    if cfg!(windows) {
        r#"copy src\a.txt "%HANDDOWN_SHOTS%\page.png" >nul"#
    } else {
        r#"cp src/a.txt "$HANDDOWN_SHOTS/page.png""#
    }
}

/// Like [`shots_cmd`], but fails after the edit: `findstr`/`grep` find no `hello` any more.
fn failing_shots_cmd() -> &'static str {
    if cfg!(windows) {
        r#"findstr hello src\a.txt >nul && copy src\a.txt "%HANDDOWN_SHOTS%\page.png" >nul"#
    } else {
        r#"grep -q hello src/a.txt && cp src/a.txt "$HANDDOWN_SHOTS/page.png""#
    }
}

/// Fails every time, so there is no baseline.
fn broken_shots_cmd() -> &'static str {
    "exit 1"
}

fn edit() -> serde_json::Value {
    json!({"path": "src/a.txt", "old_text": "hello", "new_text": "bye"})
}

fn setup(command: &str) -> ScreenshotSetup {
    ScreenshotSetup {
        command: command.into(),
        effort: Some("low".into()),
        thinking_budget: Some(1024),
        instructions: vec!["Keep the header".into()],
    }
}

/// A task with a screenshot command; `verify` is the verify command of the task.
fn shot_task(e: &Env, verify: Option<&str>, command: &str) -> TaskInput {
    let mut i = input(e, verify);
    i.screenshot = Some(setup(command));
    i
}

fn answer(text: &str) -> Result<ChatOutcome, LlmError> {
    text_turn(text)
}

fn rejected() -> Result<ChatOutcome, LlmError> {
    Err(LlmError::Http(400, "images not supported".into()))
}

fn looks(b: &ScriptedBackend) -> Vec<Vec<Looked>> {
    b.looked.lock().unwrap().clone()
}

fn shots_dir(e: &Env) -> PathBuf {
    e.store.shots_dir("t1").expect("the task has a folder")
}

fn before(e: &Env) -> PathBuf {
    shots_dir(e).join("before")
}

/// The report lines about screens, as the cloud agent sees them.
fn screen_lines(report: &str) -> String {
    report
        .lines()
        .filter(|l| l.contains("screens:") || l.contains("WARNING") || l.contains("not judged"))
        .collect::<Vec<_>>()
        .join("\n")
}

async fn run_shots(e: &Env, b: &ScriptedBackend, inp: TaskInput) -> HarnessOutcome {
    run_input(e, b, inp, limits()).await.0
}

/// A screenshot command with two screens, both copies of `src/a.txt`: the edit changes both.
fn changed_pair() -> &'static str {
    if cfg!(windows) {
        r#"copy src\a.txt "%HANDDOWN_SHOTS%\page.png" >nul & copy src\a.txt "%HANDDOWN_SHOTS%\extra.png" >nul"#
    } else {
        r#"cp src/a.txt "$HANDDOWN_SHOTS/page.png" && cp src/a.txt "$HANDDOWN_SHOTS/extra.png""#
    }
}
/// Like [`changed_pair`], but `extra.png` is only written while `src/a.txt` still says
/// `hello`, so it goes missing after the edit.
fn extra_while_hello() -> &'static str {
    if cfg!(windows) {
        r#"copy src\a.txt "%HANDDOWN_SHOTS%\page.png" >nul & findstr hello src\a.txt >nul && copy src\a.txt "%HANDDOWN_SHOTS%\extra.png" >nul & exit 0"#
    } else {
        r#"cp src/a.txt "$HANDDOWN_SHOTS/page.png"; grep -q hello src/a.txt && cp src/a.txt "$HANDDOWN_SHOTS/extra.png" || true"#
    }
}

/// The second edit of a task that edits twice: different bytes, so the second check asks again.
fn edit2() -> serde_json::Value {
    json!({"path": "src/a.txt", "old_text": "bye", "new_text": "goodbye"})
}

#[tokio::test]
async fn unchanged_screens_are_not_judged() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("read_file", json!({"path": "src/a.txt"})),
        tool_turn("finish", json!({"summary": "nothing to change"})),
    ]);
    let out = run_shots(&e, &b, shot_task(&e, None, shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(looks(&b).is_empty(), "{:?}", looks(&b));
    assert!(
        screen_lines(&out.report).contains("1 unchanged"),
        "{}",
        out.report
    );
    assert!(!out.report.contains("WARNING"), "{}", out.report);
    assert!(before(&e).is_dir(), "the baseline was not taken");
    assert!(shots_dir(&e).join("after/page.png").is_file());
}

#[tokio::test]
async fn broken_screen_is_fed_back_once_then_warns() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("edit_file", edit2()),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![
        answer("BROKEN: the header is gone"),
        answer("BROKEN: the header is gone"),
    ]);
    let out = run_shots(&e, &b, shot_task(&e, None, shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(out.report.contains("WARNING"), "{}", out.report);
    assert_eq!(looks(&b).len(), 2, "{:?}", looks(&b));
    // edit, the feedback, the second edit, and the second finish that ends the task.
    let results = tool_results(&saved(&e));
    assert!(results[1].starts_with("Screenshot check:"), "{results:?}");
    assert!(
        results[1].contains("- page.png: the header is gone"),
        "{results:?}"
    );
    assert_eq!(results.last().unwrap(), "finished", "{results:?}");
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn fixed_screen_passes() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("edit_file", edit2()),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![answer("BROKEN: text overlaps"), answer("OK")]);
    let out = run_shots(&e, &b, shot_task(&e, None, shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(!out.report.contains("WARNING"), "{}", out.report);
    assert_eq!(looks(&b).len(), 2, "{:?}", looks(&b));
    assert!(
        screen_lines(&out.report).contains("1 changed and look fine (page.png)"),
        "{}",
        out.report
    );
}

#[tokio::test]
async fn same_shot_reuses_the_verdict() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("list_dir", json!({"path": "src"})),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![answer("BROKEN: the header is gone")]);
    let out = run_shots(&e, &b, shot_task(&e, None, shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 1, "{:?}", looks(&b));
    assert!(out.report.contains("WARNING"), "{}", out.report);
    let results = tool_results(&saved(&e));
    assert_eq!(results.last().unwrap(), "finished", "{results:?}");
}

#[tokio::test]
async fn failing_after_command_is_fed_back() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let out = run_shots(&e, &b, shot_task(&e, None, failing_shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(looks(&b).is_empty(), "{:?}", looks(&b));
    let results = tool_results(&saved(&e));
    assert!(results[1].starts_with("Screenshot check:"), "{results:?}");
    assert!(
        results[1].contains("- (screenshot command):"),
        "{results:?}"
    );
    assert!(out.report.contains("WARNING"), "{}", out.report);
}

#[tokio::test]
async fn failing_baseline_is_not_checked() {
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    let out = run_shots(&e, &b, shot_task(&e, None, broken_shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(looks(&b).is_empty(), "{:?}", looks(&b));
    let text = screen_lines(&out.report);
    assert!(
        text.contains("screens: not checked (the screenshot command failed before the change:"),
        "{text}"
    );
    assert!(
        !before(&e).exists(),
        "the failed baseline folder was left behind"
    );
    assert!(!out.report.contains("WARNING"), "{}", out.report);
}

#[tokio::test]
async fn missing_screen_is_a_problem() {
    let e = env();
    // Two screens before the change; after it only one is produced, so `extra.png` is missing.
    let inp = shot_task(&e, None, extra_while_hello());
    // The edit changes `page.png`, which the model judges fine.
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        // The model leaves it as it is and finishes again.
        tool_turn("finish", json!({"summary": "extra.png is gone on purpose"})),
    ])
    .with_looks(vec![answer("OK")]);
    let out = run_shots(&e, &b, inp).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 1, "{:?}", looks(&b));
    let results = tool_results(&saved(&e));
    assert!(
        results[1].contains("- extra.png: the screenshot command no longer produces this screen"),
        "{results:?}"
    );
    assert_eq!(results.last().unwrap(), "finished", "{results:?}");
    assert!(out.report.contains("WARNING"), "{}", out.report);
    assert!(
        out.report
            .contains("before: .handdown/tasks/t1/shots/before/extra.png"),
        "{}",
        out.report
    );
    assert!(
        !out.report.contains("after:"),
        "a missing screen must have no after path: {}",
        out.report
    );
}

#[tokio::test]
async fn rejected_first_image_request_stops_the_check() {
    let e = env();
    // Two screens, both changed by the edit: only the first request is made.
    let inp = shot_task(&e, None, changed_pair());
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![rejected()]);
    let out = run_shots(&e, &b, inp).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 1, "{:?}", looks(&b));
    let text = screen_lines(&out.report);
    assert!(
        text.contains("screens: not checked (the model server rejected the images:"),
        "{text}"
    );
    assert!(!out.report.contains("WARNING"), "{}", out.report);
}

#[tokio::test]
async fn later_rejection_only_skips_that_screen() {
    let e = env();
    // Two screens, both changed by the edit: the first request is rejected, the second
    // answers, so only that one screen is skipped.
    let inp = shot_task(&e, None, changed_pair());
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![answer("OK"), rejected()]);
    let out = run_shots(&e, &b, inp).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 2, "{:?}", looks(&b));
    let lines = screen_lines(&out.report);
    assert!(lines.contains("not judged: page.png"), "{lines}");
    assert!(
        lines.contains("the local model returned HTTP 400"),
        "{lines}"
    );
    assert!(
        lines.contains("1 changed and look fine (extra.png)"),
        "{lines}"
    );
    assert!(!lines.contains("WARNING"), "{lines}");
    assert_consistent(&saved(&e));
}

#[tokio::test]
async fn continued_run_keeps_the_first_baseline() {
    let e = env();
    let first = ScriptedBackend::new(vec![tool_turn("edit_file", edit())]);
    let out = run_shots(&e, &first, shot_task(&e, None, shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::Error, "{}", out.report);
    assert!(before(&e).is_dir(), "the first run left no baseline");
    let history = e.store.load_messages("t1").unwrap().unwrap();
    // The continued run changes nothing more. Against the first run's baseline the screen is
    // still changed; a baseline taken again now would call it unchanged.
    let second = ScriptedBackend::new(vec![tool_turn("finish", json!({"summary": "done"}))])
        .with_looks(vec![answer("OK")]);
    let mut inp = shot_task(&e, None, shots_cmd());
    inp.resume = Some(Resume {
        history,
        instruction: "keep going".into(),
        run: 2,
        previous_status: TaskStatus::Error,
    });
    let out = run_shots(&e, &second, inp).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let looked = looks(&second);
    assert_eq!(looked.len(), 1, "{looked:?}");
    assert_eq!(looked[0][2], Looked::Png(b"hello\n".to_vec()), "{looked:?}");
    assert_eq!(looked[0][4], Looked::Png(b"bye\n".to_vec()), "{looked:?}");
    assert!(out.report.contains("run: 2 (continued"), "{}", out.report);
}

#[tokio::test]
async fn tool_limit_checks_without_feedback() {
    let e = env();
    let mut l = limits();
    l.max_tool_calls = 1;
    let b = ScriptedBackend::new(vec![tool_turn("edit_file", edit())])
        .with_looks(vec![answer("BROKEN: the header is gone")]);
    let (out, _) = run_input(&e, &b, shot_task(&e, Some("exit 0"), shots_cmd()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 1, "{:?}", looks(&b));
    assert!(out.report.contains("WARNING"), "{}", out.report);
    // Never fed back: no `Screenshot check:` tool result in the saved conversation.
    let text = saved(&e)
        .iter()
        .filter_map(|m| m.content.as_deref())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!text.contains("Screenshot check:"), "{text}");
    assert!(
        out.report.contains("(run after the tool-call limit)"),
        "{}",
        out.report
    );
}

#[tokio::test]
async fn failed_verify_skips_the_screen_check() {
    let e = env();
    // Five finish turns: each failed verify refuses the next unchanged one, so three of
    // them run verify, the attempts (3) run out and the task ends VerifyFailed.
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![answer("BROKEN: the header is gone")]);
    let out = run_shots(&e, &b, shot_task(&e, Some("exit 1"), shots_cmd())).await;
    assert_eq!(out.status, TaskStatus::VerifyFailed, "{}", out.report);
    assert!(looks(&b).is_empty(), "{:?}", looks(&b));
    // The check never ran: the report has no screens line at all.
    assert!(!out.report.contains("screens:"), "{}", out.report);
    assert!(
        out.report.contains("verify: `exit 1` FAILED"),
        "{}",
        out.report
    );
}

/// The "after" shots get at least a minute, but never more than the configured timeout,
/// which may itself be shorter than a minute.
#[tokio::test]
async fn short_check_timeout_still_checks() {
    let e = env();
    let mut l = limits();
    l.check_timeout_secs = 20;
    let b = ScriptedBackend::new(vec![tool_turn("finish", json!({"summary": "done"}))]);
    let (out, _) = run_input(&e, &b, shot_task(&e, None, shots_cmd()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(
        screen_lines(&out.report).contains("1 unchanged"),
        "{}",
        out.report
    );
}

/// "The server cannot read images" is only concluded while it has never answered one: a
/// later rejection skips that screen and must not hide what is known to be broken.
#[tokio::test]
async fn rejection_in_a_later_check_keeps_checking() {
    let e = env();
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("edit_file", edit2()),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![
        answer("BROKEN: extra is blank"),
        answer("OK"),
        rejected(),
        answer("BROKEN: the header is gone"),
    ]);
    let out = run_shots(&e, &b, shot_task(&e, None, changed_pair())).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert_eq!(looks(&b).len(), 4, "{:?}", looks(&b));
    let lines = screen_lines(&out.report);
    assert!(lines.contains("not judged: extra.png"), "{}", out.report);
    assert!(lines.contains("WARNING"), "{}", out.report);
    assert!(!lines.contains("not checked"), "{}", out.report);
}

/// With the task's time nearly gone another round cannot finish: the task succeeded, so it
/// ends as a success with the warning instead of running into the time limit.
#[tokio::test]
async fn no_feedback_when_time_is_nearly_up() {
    let e = env();
    let mut l = limits();
    // Less than a fix round needs, with room to spare on a slow computer.
    l.task_timeout_secs = 25;
    let b = ScriptedBackend::new(vec![
        tool_turn("edit_file", edit()),
        tool_turn("finish", json!({"summary": "done"})),
        tool_turn("finish", json!({"summary": "done"})),
    ])
    .with_looks(vec![answer("BROKEN: the header is gone")]);
    let (out, _) = run_input(&e, &b, shot_task(&e, None, shots_cmd()), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    assert!(
        out.report
            .contains("WARNING: screenshot check still reports broken screens"),
        "{}",
        out.report
    );
    // The broken screen was not sent back: no turn after the first finish.
    assert_eq!(b.requests().len(), 2);
}

#[tokio::test]
async fn cancel_during_the_check_after_a_limit_is_cancelled() {
    let e = env();
    let b = ScriptedBackend::new(vec![tool_turn("edit_file", edit())]);
    let cancel = CancellationToken::new();
    *b.cancel_on_look.lock().unwrap() = Some(cancel.clone());
    let mut inp = shot_task(&e, Some("exit 0"), shots_cmd());
    inp.max_tool_calls = 1;
    let (sink, _rx) = ProgressSink::new(Progress::default());
    let out = run_task(&b, inp, &limits(), None, &e.store, &e.log, cancel, sink).await;
    assert_eq!(out.status, TaskStatus::Cancelled, "{}", out.report);
}

/// A warning is "before the latest edits" only when files really changed after the check.
#[tokio::test]
async fn report_is_stale_only_after_more_edits() {
    for (more_edits, stale) in [(false, false), (true, true)] {
        let e = env();
        let mut script = vec![
            tool_turn("edit_file", edit()),
            tool_turn("finish", json!({"summary": "done"})),
        ];
        if more_edits {
            script.push(tool_turn("edit_file", edit2()));
        }
        let mut l = limits();
        l.max_tool_calls = script.len() as u32;
        let b = ScriptedBackend::new(script).with_looks(vec![answer("BROKEN: gone")]);
        let (out, _) = run_input(&e, &b, shot_task(&e, None, shots_cmd()), l).await;
        assert_eq!(out.status, TaskStatus::GaveUp, "{}", out.report);
        assert!(out.report.contains("WARNING"), "{}", out.report);
        assert_eq!(
            out.report.contains("before the latest edits"),
            stale,
            "{}",
            out.report
        );
    }
}
