//! Where a run's time went: the phase times in the run's statistics.

use super::*;
use crate::report::PhaseTimes;

/// About 1 second, however the shell spells it.
fn one_second() -> &'static str {
    if cfg!(windows) {
        "ping -n 2 127.0.0.1 >nul"
    } else {
        "sleep 1"
    }
}

fn sum(p: &PhaseTimes) -> Duration {
    p.model + p.tools + p.snapshot + p.check + p.verify + p.screenshot
}

#[tokio::test]
async fn slow_verify_counts_in_the_verify_phase() {
    let e = env();
    let b = ScriptedBackend::new(vec![tool_turn("finish", json!({"summary": "done"}))]);
    let (out, _) = run_input(&e, &b, input(&e, Some(one_second())), limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let phases = &out.stats.phases;
    assert!(phases.verify >= Duration::from_millis(900), "{phases:?}");
    // The phases never overlap, so they never add up to more than the whole run.
    assert!(
        sum(phases) <= out.stats.elapsed,
        "{:?} of {:?}",
        sum(phases),
        out.stats.elapsed
    );
}

#[tokio::test]
async fn slow_check_counts_only_in_the_check_phase() {
    let e = env();
    let mut inp = input(&e, Some("exit 0"));
    inp.check = Some(one_second().into());
    let b = ScriptedBackend::new(vec![
        tool_turn("run_check", json!({})),
        tool_turn("finish", json!({"summary": "done"})),
    ]);
    let (out, _) = run_input(&e, &b, inp, limits()).await;
    assert_eq!(out.status, TaskStatus::Success, "{}", out.report);
    let phases = &out.stats.phases;
    assert!(phases.check >= Duration::from_millis(900), "{phases:?}");
    // The check's command is not counted as the final verify.
    // Compared with the check, not a fixed limit: starting a process can be slow on CI.
    assert!(phases.verify < phases.check, "{phases:?}");
    assert!(sum(phases) <= out.stats.elapsed, "{phases:?}");
}
