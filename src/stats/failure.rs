//! Which kind of failure a task that did not succeed has, and what to do next.
//!
//! Only facts handdown knows for sure are used: the final status, why the model was stopped,
//! and how the verify command ended (exit code, timeout, or the message that says the command
//! does not exist). No other output is parsed.

use serde::{Deserialize, Serialize};

use crate::harness::StopReason;
use crate::store::TaskStatus;
use crate::verify::VerifyResult;

/// The fixed set of reasons a task did not succeed; `success` and `needs_input` have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    VerifyFailed,
    VerifyTimeout,
    VerifyCommandNotFound,
    ToolLimit,
    TimeLimit,
    RepeatedCall,
    ContextFull,
    ModelServer,
    Cancelled,
    Other,
}

impl FailureKind {
    /// The name used in the report and in the record.
    pub fn as_str(self) -> &'static str {
        match self {
            FailureKind::VerifyFailed => "verify_failed",
            FailureKind::VerifyTimeout => "verify_timeout",
            FailureKind::VerifyCommandNotFound => "verify_command_not_found",
            FailureKind::ToolLimit => "tool_limit",
            FailureKind::TimeLimit => "time_limit",
            FailureKind::RepeatedCall => "repeated_call",
            FailureKind::ContextFull => "context_full",
            FailureKind::ModelServer => "model_server",
            FailureKind::Cancelled => "cancelled",
            FailureKind::Other => "other",
        }
    }

    /// What to do next, said right after the kind on the report's `failure:` line.
    pub fn next_step(self) -> &'static str {
        match self {
            FailureKind::VerifyFailed => {
                "read the error below; if the change heads the right way, call continue_task"
            }
            FailureKind::VerifyTimeout => {
                "the verify command ran out of time: make it faster or raise verify_timeout_secs, then call continue_task"
            }
            FailureKind::VerifyCommandNotFound => {
                "the verify command did not start: fix `verify` in .handdown.toml or pass a working one; the code may be fine"
            }
            FailureKind::ToolLimit => "call continue_task with extra_tool_calls, or split the task",
            FailureKind::TimeLimit => "call continue_task to go on, or split the task",
            FailureKind::RepeatedCall => {
                "call continue_task with an instruction that unblocks it, or fix it yourself"
            }
            FailureKind::ContextFull => {
                "delegate the remaining work as a new task; do not continue_task"
            }
            FailureKind::ModelServer => {
                "check the model server with handdown_status, then call continue_task"
            }
            FailureKind::Cancelled => "call continue_task to resume, or revert_task to undo",
            FailureKind::Other => "read the note below",
        }
    }
}

/// The report's `failure:` line: `failure: <kind> — <next step>`.
pub fn failure_line(kind: FailureKind) -> String {
    format!("failure: {} — {}", kind.as_str(), kind.next_step())
}

/// Why the task did not succeed; None when it did, or when that is not a failure (`needs_input`).
/// Why it stopped comes before how the verify ended.
pub(crate) fn classify(
    status: TaskStatus,
    stop: Option<StopReason>,
    verify: Option<&VerifyResult>,
) -> Option<FailureKind> {
    match status {
        TaskStatus::Success | TaskStatus::NeedsInput | TaskStatus::Queued | TaskStatus::Running => {
            None
        }
        TaskStatus::Cancelled => Some(FailureKind::Cancelled),
        _ => match stop {
            Some(StopReason::ToolLimit) => Some(FailureKind::ToolLimit),
            Some(StopReason::TimeLimit) => Some(FailureKind::TimeLimit),
            Some(StopReason::Repeat) => Some(FailureKind::RepeatedCall),
            Some(StopReason::ContextFull) => Some(FailureKind::ContextFull),
            None if status == TaskStatus::Error => Some(FailureKind::ModelServer),
            None if status == TaskStatus::VerifyFailed => Some(match verify {
                None => FailureKind::Other,
                Some(v) if v.timed_out => FailureKind::VerifyTimeout,
                Some(v)
                    if command_not_found(cfg!(windows), v.exit_code, &v.detail)
                        || command_not_found(cfg!(windows), v.exit_code, &v.tail) =>
                {
                    FailureKind::VerifyCommandNotFound
                }
                Some(_) => FailureKind::VerifyFailed,
            }),
            None => Some(FailureKind::Other),
        },
    }
}

/// True when the verify command never started because it does not exist, on any platform.
fn command_not_found(windows: bool, exit: Option<i32>, output: &str) -> bool {
    match exit {
        // A shell that ran the command reports its own exit code for it.
        Some(127) if !windows => true,
        // cmd.exe exits with 9009 when the command is not recognised.
        Some(9009) if windows => true,
        // `cmd /C` exits with 1, so only the message is left.
        Some(1) if windows => {
            output.contains("is not recognized as an internal or external command")
                || output.contains(NOT_RECOGNIZED_ZH)
                || output.contains(&*String::from_utf8_lossy(NOT_RECOGNIZED_ZH_CP950))
        }
        _ => false,
    }
}

/// The start of a Traditional Chinese cmd.exe's "not recognized" message.
const NOT_RECOGNIZED_ZH: &str = "不是內部或外部命令";
/// The same words as that cmd.exe writes them (CP950). Read as UTF-8 they are garbled, but
/// always in the same way, so the garbled form is matched too.
const NOT_RECOGNIZED_ZH_CP950: &[u8] = &[
    0xa4, 0xa3, 0xac, 0x4f, 0xa4, 0xba, 0xb3, 0xa1, 0xa9, 0xce, 0xa5, 0x7e, 0xb3, 0xa1, 0xa9, 0x52,
    0xa5, 0x4f,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::run_verify;
    use std::time::Duration;

    fn v(exit: Option<i32>, timed_out: bool, detail: &str) -> VerifyResult {
        VerifyResult {
            passed: false,
            exit_code: exit,
            detail: detail.into(),
            tail: String::new(),
            timed_out,
        }
    }

    #[test]
    fn classify_follows_the_facts() {
        assert_eq!(
            classify(TaskStatus::Success, Some(StopReason::ToolLimit), None),
            None
        );
        assert_eq!(classify(TaskStatus::NeedsInput, None, None), None);
        assert_eq!(
            classify(TaskStatus::Cancelled, Some(StopReason::ToolLimit), None),
            Some(FailureKind::Cancelled)
        );
        assert_eq!(
            classify(
                TaskStatus::GaveUp,
                Some(StopReason::ToolLimit),
                Some(&v(Some(1), false, ""))
            ),
            Some(FailureKind::ToolLimit)
        );
        assert_eq!(
            classify(TaskStatus::GaveUp, Some(StopReason::TimeLimit), None),
            Some(FailureKind::TimeLimit)
        );
        assert_eq!(
            classify(TaskStatus::GaveUp, Some(StopReason::Repeat), None),
            Some(FailureKind::RepeatedCall)
        );
        assert_eq!(
            classify(TaskStatus::GaveUp, Some(StopReason::ContextFull), None),
            Some(FailureKind::ContextFull)
        );
        assert_eq!(
            classify(TaskStatus::Error, None, None),
            Some(FailureKind::ModelServer)
        );
        assert_eq!(
            classify(
                TaskStatus::VerifyFailed,
                None,
                Some(&v(Some(1), false, "test failed"))
            ),
            Some(FailureKind::VerifyFailed)
        );
        assert_eq!(
            classify(TaskStatus::VerifyFailed, None, Some(&v(None, true, ""))),
            Some(FailureKind::VerifyTimeout)
        );
        assert_eq!(
            classify(TaskStatus::Interrupted, None, None),
            Some(FailureKind::Other)
        );
        assert_eq!(
            classify(TaskStatus::GaveUp, None, None),
            Some(FailureKind::Other)
        );
    }

    #[test]
    fn command_not_found_by_platform() {
        assert!(command_not_found(false, Some(127), ""));
        assert!(!command_not_found(false, Some(1), "x: not found"));
        let en = "'x' is not recognized as an internal or external command,";
        assert!(command_not_found(true, Some(1), en));
        // What a Traditional Chinese cmd.exe (CP950) looks like after from_utf8_lossy.
        let cp950: &[u8] = &[
            0xa4, 0xa3, 0xac, 0x4f, 0xa4, 0xba, 0xb3, 0xa1, 0xa9, 0xce, 0xa5, 0x7e, 0xb3, 0xa1,
            0xa9, 0x52, 0xa5, 0x4f,
        ];
        assert!(command_not_found(
            true,
            Some(1),
            &String::from_utf8_lossy(cp950)
        ));
        assert!(command_not_found(true, Some(1), "不是內部或外部命令"));
        assert!(command_not_found(true, Some(9009), ""));
        assert!(!command_not_found(true, Some(1), "assertion failed"));
        // Any other CP950 text is garbled too, and is an ordinary failure.
        let other: &[u8] = &[0xbf, 0xf9, 0xbb, 0x7e, 0xa1, 0x47, 0xb4, 0xfa, 0xb8, 0xd5];
        assert!(!command_not_found(
            true,
            Some(1),
            &String::from_utf8_lossy(other)
        ));
        assert!(!command_not_found(true, Some(0), en));
    }

    #[tokio::test]
    async fn a_real_missing_command_is_recognised() {
        let d = tempfile::tempdir().unwrap();
        let v = run_verify(
            "handdown_no_such_command_zz",
            d.path(),
            Duration::from_secs(30),
            &[],
        )
        .await;
        assert_eq!(
            classify(TaskStatus::VerifyFailed, None, Some(&v)),
            Some(FailureKind::VerifyCommandNotFound)
        );
    }
}
