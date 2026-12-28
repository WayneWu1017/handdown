use super::*;

fn hangs() -> &'static str {
    if cfg!(windows) {
        "ping -n 30 127.0.0.1 >nul"
    } else {
        "sleep 30"
    }
}

/// A verify command that never ends must not hold the task until the whole task budget runs out:
/// it gets its own timeout, and the model is told what a timeout usually means.
#[tokio::test]
async fn a_hanging_final_verify_times_out_on_its_own_and_says_what_that_usually_means() {
    let e = env();
    let mut turns = edit_then_finish();
    // The second finish is refused (nothing changed); the third runs verify again and ends the task.
    turns.push(tool_turn("finish", json!({"summary": "again"})));
    turns.push(tool_turn("finish", json!({"summary": "again"})));
    let b = ScriptedBackend::new(turns);
    let mut l = limits();
    l.verify_timeout_secs = 1;
    l.max_verify_attempts = 2;
    l.task_timeout_secs = 60;
    let t0 = Instant::now();
    let out = run(&e, &b, Some(hangs()), l).await;
    assert!(t0.elapsed() < Duration::from_secs(20), "{:?}", t0.elapsed());
    assert_eq!(out.status, TaskStatus::VerifyFailed, "{}", out.report);
    let first_feedback = tool_results(&b.requests()[3]).pop().unwrap();
    // The timeout line opens the feedback (the command printed nothing before the kill).
    assert!(
        first_feedback.contains("verify command timed out after 1s"),
        "{first_feedback}"
    );
    let lower = first_feedback.to_lowercase();
    assert!(
        lower.contains("hung") && lower.contains("deadlock"),
        "{first_feedback}"
    );
}

#[tokio::test]
async fn a_verify_that_finishes_in_time_is_unaffected_by_the_timeout() {
    let e = env();
    let b = ScriptedBackend::new(edit_then_finish());
    let mut l = limits();
    l.verify_timeout_secs = 20;
    let out = run(&e, &b, Some("exit 0"), l).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
}
