//! The screenshot check around a task: a baseline before the model works, and a comparison
//! with the code as it is when the task succeeds.
//!
//! [`Screens::capture_baseline`] runs the project's screenshot command once before the loop
//! (first run only); [`Screens::check`] runs it again after the change, splits the file names
//! into unchanged / changed / missing / added and asks the model about the changed ones. The
//! verdicts are kept per screen name together with the picture bytes, so a picture that did not
//! change is not asked about twice. Judging requests are not model turns and count no tokens.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use super::TaskInput;
use crate::llm::{ChatBackend, ContentPart, ImageRequest, LlmError};
use crate::progress::{Phase, ProgressSink};
use crate::report::{RunStats, ScreenProblem, ScreenReport, one_line};
use crate::screenshot::{self, Shots, Verdict, compare, judge_prompt, parse_verdict};
use crate::store::TaskStatus;
use crate::tools::truncate_output;

/// Why a screen the model did not judge was left out.
const UNCLEARED: &str = "the model's answer did not start with BROKEN or OK";
/// Why changed screens beyond [`screenshot::MAX_JUDGED`] were left out.
const OVER_LIMIT: &str = "over the limit of 20 screens";
const NO_TIME: &str = "no time left";
/// The screen a failed "after" command is reported under.
const COMMAND_SCREEN: &str = "(screenshot command)";
/// The least time the "after" shots may take.
const MIN_AFTER: Duration = Duration::from_secs(60);

/// What the model sees when broken screens are fed back; at most once per run.
fn feedback(problems: &[ScreenProblem]) -> String {
    let mut text = String::from(
        "Screenshot check: these screens look broken compared with before your change. \
You cannot see the images; the descriptions below are all there is.",
    );
    for p in problems {
        text.push_str(&format!("\n- {}: {}", p.name, p.reason));
    }
    text.push_str(
        "\nFix the code, then call finish again. If a difference is what the task asked \
for, leave it and say so in finish's summary.",
    );
    truncate_output(text)
}

/// True when the "after" command was killed by a timeout that was shortened because the task
/// had little time left.
fn ran_out_of_time(error: &str, timeout: Duration, full: Duration) -> bool {
    timeout < full && error.starts_with("screenshot command timed out")
}

/// The files the task has touched, with what they hold now.
pub type FileState = BTreeMap<PathBuf, Option<Vec<u8>>>;

/// Why `judge` gives no report.
enum Judged {
    /// Cancelled meanwhile: the task ends Cancelled and the report is dropped.
    Cancelled,
    /// The FIRST request was rejected with 4xx, which set `not_checked` and stopped the check.
    Rejected,
    /// The report of this check.
    Done(ScreenReport),
}

/// Why a judging request gave no verdict.
enum LookError {
    /// The server answered 4xx: it cannot read the images.
    Rejected(String),
    /// Any other failure; the text goes into the report.
    Failed(String),
}

/// A verdict kept from an earlier check, with the AFTER bytes it was made about.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Remembered {
    verdict: Verdict,
    after: Vec<u8>,
}

/// Where the shots live (`<task dir>/shots`) and what was learned about them in this run.
#[derive(Debug, Default)]
pub struct Screens {
    /// None when the task has no folder on disk: then no check ever runs.
    dir: Option<PathBuf>,
    /// The BEFORE shots; None when no baseline exists.
    before: Option<Shots>,
    /// The project root: the reported paths are relative to it.
    root: PathBuf,
    /// Why the baseline failed, for the "not checked" text.
    baseline_error: Option<String>,
    /// Why the whole check does not run, once known.
    not_checked: Option<String>,
    /// Ok / Broken verdicts per screen name, with the bytes they were made about.
    remembered: HashMap<String, Remembered>,
    /// Problems were fed back to the model in this run already.
    fed_back: bool,
    /// The report of the last check that ran.
    report: Option<ScreenReport>,
    /// The files as they were when `report` was made.
    checked_files: FileState,
    /// The server has answered an image request in this run, so it can read images.
    answered: bool,
}

impl Screens {
    /// `dir` is the task's shots folder, `root` the project the reported paths are relative to.
    pub fn new(dir: Option<PathBuf>, root: PathBuf) -> Self {
        Screens {
            dir,
            root,
            ..Default::default()
        }
    }

    /// Put the report of the last check into the task's statistics.
    pub fn publish(&self, stats: &mut RunStats) {
        stats.screens = self.report.clone();
    }

    /// Remember what the files held when the check just made was done.
    pub fn checked(&mut self, files: FileState) {
        self.checked_files = files;
    }

    /// The task ends with broken screens, is not a success and files changed after the check:
    /// keep the last report and say that it is older than the final code.
    pub fn mark_stale_if_broken(&mut self, status: TaskStatus, files: &FileState) {
        if status == TaskStatus::Success || *files == self.checked_files {
            return;
        }
        if let Some(r) = self.report.as_mut().filter(|r| !r.broken.is_empty()) {
            r.stale = true;
        }
    }

    /// Run the project's screenshot command before the model starts; first run only.
    /// A failed baseline leaves no `before` folder behind.
    pub async fn capture_baseline(
        &mut self,
        input: &TaskInput,
        root: &Path,
        timeout: Duration,
        cancel: &CancellationToken,
        progress: &ProgressSink,
    ) {
        let (Some(setup), Some(dir)) = (input.screenshot.as_ref(), self.before_dir()) else {
            return;
        };
        if input.resume.is_some() {
            return;
        }
        progress.update(|p| p.phase = Phase::Screenshot);
        let result = screenshot::capture(
            &setup.command,
            root,
            &dir,
            timeout,
            cancel,
            &input.verify_env,
        )
        .await;
        match result {
            Ok(shots) => {
                self.before = Some(shots);
                tracing::info!(task = %input.id, "baseline screenshots taken");
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                self.baseline_error = Some(e);
                tracing::warn!(task = %input.id, "baseline screenshots failed");
            }
        }
    }

    /// One check: the command again, then the model about the changed screens. Returns the
    /// problems found (empty when the check ran and nothing is broken), or None when the task
    /// was cancelled meanwhile.
    #[allow(clippy::too_many_arguments)] // each is a distinct input of one check
    pub async fn check(
        &mut self,
        backend: &dyn ChatBackend,
        input: &TaskInput,
        root: &Path,
        budget: Duration,
        check_timeout_secs: u64,
        started: Instant,
        cancel: &CancellationToken,
        progress: &ProgressSink,
    ) -> Option<Vec<ScreenProblem>> {
        // A task whose shots folder could not be created is never checked.
        if self.dir.is_none() {
            return Some(Vec::new());
        }
        let Some(setup) = input.screenshot.as_ref() else {
            return Some(Vec::new());
        };
        if let Some(reason) = self.cannot_run(input) {
            self.report = Some(ScreenReport {
                not_checked: Some(reason),
                ..Default::default()
            });
            // Nothing ran, so the task never got a report of its own.
            return Some(Vec::new());
        }
        if cancel.is_cancelled() {
            return None;
        }
        // Time left for the shots: at least a minute, at most the project's check timeout.
        let left = budget.saturating_sub(started.elapsed());
        let timeout = left
            .max(MIN_AFTER)
            .min(Duration::from_secs(check_timeout_secs));
        let after_dir = self.after_dir().unwrap();
        progress.update(|p| p.phase = Phase::Screenshot);
        let after = screenshot::capture(
            &setup.command,
            root,
            &after_dir,
            timeout,
            cancel,
            &input.verify_env,
        )
        .await;
        if cancel.is_cancelled() {
            return None;
        }
        let after = match after {
            Ok(shots) => shots,
            // Killed for lack of time, not broken: an earlier finding stays, marked as old.
            Err(e) if ran_out_of_time(&e, timeout, Duration::from_secs(check_timeout_secs)) => {
                match self.report.as_mut().filter(|r| !r.broken.is_empty()) {
                    Some(earlier) => earlier.stale = true,
                    None => {
                        self.report = Some(ScreenReport {
                            not_checked: Some(format!("{NO_TIME} for the screenshot command")),
                            ..Default::default()
                        })
                    }
                }
                return Some(Vec::new());
            }
            // The command failed, but a baseline exists: report it as one broken screen.
            Err(e) => {
                let problem = ScreenProblem {
                    name: COMMAND_SCREEN.to_string(),
                    reason: one_line(&e),
                    before: None,
                    after: None,
                };
                self.report = Some(ScreenReport {
                    total: self.before.as_ref().map_or(0, |b| b.len()),
                    broken: vec![problem.clone()],
                    ..Default::default()
                });
                return Some(vec![problem]);
            }
        };
        let before = self.before.clone().unwrap_or_default();
        let report = match self
            .judge(
                backend, input, &before, &after, budget, started, cancel, progress,
            )
            .await
        {
            // The first request was rejected with 4xx: "not checked" was set, its own report
            // goes out and the whole check stopped.
            Judged::Rejected => {
                self.report = Some(ScreenReport {
                    not_checked: self.not_checked.clone(),
                    ..Default::default()
                });
                return Some(Vec::new());
            }
            // Cancelled meanwhile: the task ends Cancelled and the report is dropped.
            Judged::Cancelled => return None,
            Judged::Done(r) => r,
        };
        let problems = report.broken.clone();
        self.report = Some(report);
        Some(problems)
    }

    /// What to tell the model about the problems of the last check: Some once per run, when
    /// it found any; None lets the task end.
    pub fn take_feedback(&mut self) -> Option<String> {
        if self.fed_back {
            return None;
        }
        let report = self.report.as_ref().filter(|r| !r.broken.is_empty())?;
        let text = feedback(&report.broken);
        self.fed_back = true;
        Some(text)
    }

    /// Why the check cannot run; None = a baseline exists and the check may run.
    fn cannot_run(&mut self, input: &TaskInput) -> Option<String> {
        if self.not_checked.is_some() {
            return self.not_checked.clone();
        }
        let before = self.before_dir()?;
        let shots = screenshot::read_shots(&before);
        if !shots.is_empty() {
            // A continued run reads the baseline of the first run from disk.
            self.before = Some(shots);
            return None;
        }
        self.not_checked = Some(if input.resume.is_some() {
            "no screenshots from before the first run".into()
        } else {
            format!(
                "the screenshot command failed before the change: {}",
                self.baseline_error.as_deref().unwrap_or_default()
            )
        });
        self.not_checked.clone()
    }

    /// Compare with the baseline and ask the model about the changed screens.
    #[allow(clippy::too_many_arguments)] // each is a distinct input of one check
    async fn judge(
        &mut self,
        backend: &dyn ChatBackend,
        input: &TaskInput,
        before: &Shots,
        after: &Shots,
        budget: Duration,
        started: Instant,
        cancel: &CancellationToken,
        progress: &ProgressSink,
    ) -> Judged {
        let diff = compare(before, after);
        let total = before
            .keys()
            .chain(after.keys())
            .cloned()
            .collect::<BTreeSet<_>>()
            .len();
        let mut report = ScreenReport {
            total,
            unchanged: diff.unchanged.len(),
            ..Default::default()
        };
        for name in &diff.missing {
            report.broken.push(ScreenProblem {
                name: name.clone(),
                reason: "the screenshot command no longer produces this screen".into(),
                before: Some(self.path_of(&self.before_dir().unwrap().join(name))),
                after: None,
            });
        }
        report.added = diff
            .added
            .iter()
            .map(|n| (n.clone(), self.path_of(&self.after_dir().unwrap().join(n))))
            .collect();
        if cancel.is_cancelled() {
            return Judged::Cancelled;
        }
        let mut unjudged: Vec<(String, String)> = Vec::new();
        let mut judged = 0usize;
        for name in &diff.changed {
            let new = after.get(name).cloned().unwrap_or_default();
            // The same picture as a screen judged before: reuse the verdict, ask nothing.
            if let Some(r) = self.remembered.get(name).filter(|r| r.after == new) {
                match &r.verdict {
                    Verdict::Ok => report.fine.push(name.clone()),
                    Verdict::Broken(reason) => report.broken.push(self.problem(name, reason)),
                    Verdict::Unclear => unjudged.push((name.clone(), UNCLEARED.into())),
                }
                continue;
            }
            if judged >= screenshot::MAX_JUDGED {
                unjudged.push((name.clone(), OVER_LIMIT.into()));
                continue;
            }
            let left = budget.saturating_sub(started.elapsed());
            if cancel.is_cancelled() || left.is_zero() {
                unjudged.push((name.clone(), NO_TIME.into()));
                continue;
            }
            judged += 1;
            progress.update(|p| p.phase = Phase::JudgingScreen(name.clone()));
            let answer = self
                .ask(backend, input, before, name, &new, left, cancel)
                .await;
            self.answered |= matches!(answer, Some(Ok(_)));
            match answer {
                // Cancelled: stop at once, the task ends Cancelled and the report is dropped.
                None => return Judged::Cancelled,
                Some(Ok(Verdict::Ok)) => {
                    report.fine.push(name.clone());
                    self.remember(name, Verdict::Ok, new);
                }
                Some(Ok(Verdict::Broken(reason))) => {
                    report.broken.push(self.problem(name, &reason));
                    self.remember(name, Verdict::Broken(reason), new);
                }
                Some(Ok(Verdict::Unclear)) => unjudged.push((name.clone(), UNCLEARED.into())),
                Some(Err(e)) => match e {
                    // The first request rejected with 4xx: the server cannot read images at
                    // all, so the whole check is skipped from now on.
                    LookError::Rejected(reason) if judged == 1 && !self.answered => {
                        self.not_checked =
                            Some(format!("the model server rejected the images: {reason}"));
                        return Judged::Rejected;
                    }
                    // A later one skips only that screen.
                    LookError::Rejected(reason) | LookError::Failed(reason) => {
                        unjudged.push((name.clone(), reason))
                    }
                },
            }
        }
        report.unjudged = unjudged;
        Judged::Done(report)
    }

    /// Keep an Ok / Broken verdict with the AFTER bytes it was made about.
    fn remember(&mut self, name: &str, verdict: Verdict, after: Vec<u8>) {
        self.remembered
            .insert(name.to_string(), Remembered { verdict, after });
    }

    /// One screen to the model. None = cancelled; `Err` = the request failed; `Ok(_)` = the
    /// verdict. Bounded by the time left and by `cancel`: a request still running when either
    /// comes first is dropped.
    #[allow(clippy::too_many_arguments)] // each is a distinct input of one request
    async fn ask(
        &mut self,
        backend: &dyn ChatBackend,
        input: &TaskInput,
        before: &Shots,
        name: &str,
        new: &[u8],
        left: Duration,
        cancel: &CancellationToken,
    ) -> Option<Result<Verdict, LookError>> {
        let setup = input.screenshot.as_ref().unwrap();
        let prompt = judge_prompt(&input.task, &setup.instructions, new);
        let parts = [
            ContentPart::Text(prompt.as_str()),
            ContentPart::Text("BEFORE:"),
            ContentPart::Png(before.get(name).map(Vec::as_slice).unwrap_or(&[])),
            ContentPart::Text("AFTER:"),
            ContentPart::Png(new),
        ];
        let request = ImageRequest {
            model: &input.model,
            parts: &parts,
            reasoning_effort: setup.effort.as_deref(),
            thinking_budget: setup.thinking_budget,
        };
        let answer = tokio::select! {
            _ = cancel.cancelled() => return None,
            r = tokio::time::timeout(left, backend.look(request)) => match r {
                Ok(r) => r,
                // A request that does not answer in time counts as failed.
                Err(_) => Err(LlmError::Timeout),
            },
        };
        Some(match answer {
            Ok(outcome) => Ok(parse_verdict(&outcome.message.content.unwrap_or_default())),
            // A 4xx is the server refusing the images themselves.
            Err(e @ LlmError::Http(400..=499, _)) => {
                Err(LookError::Rejected(one_line(&e.to_string())))
            }
            Err(e) => Err(LookError::Failed(one_line(&e.to_string()))),
        })
    }

    /// A broken screen as the report lists it, with where its pictures are.
    fn problem(&self, name: &str, reason: &str) -> ScreenProblem {
        ScreenProblem {
            name: name.to_string(),
            reason: reason.to_string(),
            before: Some(self.path_of(&self.before_dir().unwrap().join(name))),
            after: Some(self.path_of(&self.after_dir().unwrap().join(name))),
        }
    }

    /// A shot path for the report: relative to the project root with `/` when inside it,
    /// else absolute.
    fn path_of(&self, p: &Path) -> String {
        // Compare the real locations: the two may spell the same folder differently.
        let real = |x: &Path| dunce::canonicalize(x).unwrap_or_else(|_| x.to_path_buf());
        if let Ok(rest) = real(p).strip_prefix(real(&self.root)) {
            return rest
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
        }
        p.to_string_lossy().replace('\\', "/")
    }

    fn before_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("before"))
    }

    fn after_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("after"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command killed only because the task had little time left says nothing about the
    /// screens.
    #[test]
    fn only_a_shortened_timeout_is_running_out_of_time() {
        let (short, full) = (Duration::from_secs(60), Duration::from_secs(300));
        let timed_out = "screenshot command timed out after 60s";
        assert!(ran_out_of_time(timed_out, short, full));
        assert!(!ran_out_of_time(timed_out, full, full));
        assert!(!ran_out_of_time("error: build failed", short, full));
    }

    /// The task folder and the project root can name the same place differently (a Windows
    /// short name, a junction, a symlink); the report still gives a path in the project.
    #[test]
    fn paths_are_relative_when_the_root_is_spelled_differently() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        let file = d.path().join("shot.png");
        std::fs::write(&file, b"x").unwrap();
        let screens = Screens::new(None, d.path().join("sub").join(".."));
        assert_eq!(screens.path_of(&file), "shot.png");
    }
}
