//! The project's quick check and the named commands: running them, settling what they changed,
//! and telling the model about it.

use super::*;
use crate::commands::NamedCommand;

impl Run {
    /// Run the project's quick check for the model; None when cancelled meanwhile.
    /// It is not a verify attempt: `finish` still runs the real verify command.
    pub(super) async fn run_check(
        &mut self,
        input: &TaskInput,
        limits: &Limits,
        started: Instant,
        cancel: &CancellationToken,
    ) -> Option<String> {
        let Some(cmd) = input.check.as_deref() else {
            return Some("Error: no check command is configured".into());
        };
        let key = TimeoutKey("check".to_string());
        // Timed out twice on unchanged files: refused until a file changes. A refusal does
        // not count towards the call limit.
        if self.timeouts_refused(&key) {
            return Some(truncate_output(format!("Error: {}", timeout_refusal())));
        }
        self.stats.check_calls += 1;
        if self.stats.check_calls > limits.max_check_calls {
            return Some(format!(
                "Error: check limit reached ({}); fix what you know and call finish",
                limits.max_check_calls
            ));
        }
        // Taken before the command runs, so a command that rewrites files makes the next
        // check not a repeat.
        let state = self.work_state();
        let cwd = self.sb.root().to_path_buf();
        let timer = Instant::now();
        let snapshot = Snapshot::take(&self.sb, MAX_SNAPSHOT_BYTES)
            .or_else(|| Snapshot::take_protected_tests(&self.sb));
        self.stats.phases.snapshot += timer.elapsed();
        let (result, changes) = self
            .snapshot_run(cmd, cwd, snapshot, limits, started, cancel, input, false)
            .await?;
        // Counted only now: a refused or cancelled check is not a run.
        self.stats.check_runs += 1;
        if self.last_check_state.as_ref() == Some(&state) {
            self.stats.check_repeats += 1;
        }
        self.note_timeout(&key, &result);
        self.last_check_state = Some(state);
        self.stats.last_check_passed = Some(result.passed);
        Some(command_result_text(
            "check",
            &result,
            changes.as_ref(),
            "check",
            "narrow what you changed, or call finish",
        ))
    }

    /// One `run_command` call: find the command, check its scripts and the call limit, then
    /// run it. A refused call (`Error: …`) does not count towards the limit. None when
    /// cancelled meanwhile; the changes it made are settled before that.
    pub(super) async fn run_command(
        &mut self,
        input: &TaskInput,
        limits: &Limits,
        started: Instant,
        cancel: &CancellationToken,
        raw_args: &str,
    ) -> Option<String> {
        let refused = |e: String| Some(truncate_output(format!("Error: {e}")));
        let args = match serde_json::from_str::<serde_json::Value>(raw_args) {
            Ok(v @ serde_json::Value::Object(_)) => v,
            Ok(_) => return refused("arguments must be a JSON object".into()),
            Err(e) => return refused(format!("arguments are not valid JSON ({e})")),
        };
        let Some(name) = arg_str(&args, "name") else {
            return refused("missing required string argument 'name'".into());
        };
        let dir = arg_str(&args, "dir").unwrap_or_else(|| ".".to_string());
        let filter = arg_str(&args, "filter");
        if self.commands.is_empty() {
            return refused(format!(
                "no command {name} in {dir}; no named commands were detected for this project"
            ));
        }
        let cmd = match commands::find(&self.commands, &dir, &name) {
            Ok(c) => c.clone(),
            Err(e) => return refused(e),
        };
        let line = match commands::command_line(&cmd, filter.as_deref()) {
            Ok(line) => line,
            Err(e) => return refused(e),
        };
        // A `package.json` script the task changed since the detection: refused.
        if let Some(detect) = &cmd.package_script
            && let Some(err) = self.script_changed(&cmd, detect)
        {
            return refused(err);
        }
        // The label of the result: `backend: lint`, or `test foo` with a filter.
        let mut label = match cmd.dir.as_str() {
            "." => cmd.name.clone(),
            dir => format!("{dir}: {}", cmd.name),
        };
        if let Some(f) = &filter {
            label = format!("{label} {f}");
        }
        // The count only grows when a command really runs; a refused call does not count.
        if self.stats.commands.len() >= limits.max_command_calls as usize {
            return refused(format!(
                "command limit reached ({}); fix what you know and call finish",
                limits.max_command_calls
            ));
        }
        let cwd = if cmd.dir == "." {
            self.sb.root().to_path_buf()
        } else {
            self.sb.root().join(&cmd.dir)
        };
        // The key of this command: its resolved line in its directory, the filter included.
        let key = TimeoutKey(format!("{cwd:?}\u{0}{line}"));
        // Timed out twice on unchanged files: refused until a file changes. A refusal does
        // not count towards the call limit.
        if self.timeouts_refused(&key) {
            return refused(timeout_refusal());
        }
        // Without a snapshot its changes could not be undone, so nothing runs. A command
        // that runs inside a hidden repository has its changes there tracked too.
        let timer = Instant::now();
        let snapshot = Snapshot::take_in(&self.sb, MAX_SNAPSHOT_BYTES, &cwd);
        self.stats.phases.snapshot += timer.elapsed();
        let Some(snapshot) = snapshot else {
            return refused(
                "the project's files are now over 100 MB, so run_command cannot track what \
a command changes; finish without it"
                    .into(),
            );
        };
        // A command that rewrites files keeps its result for the task's own files only;
        // every other file it changed goes back to what it held before.
        let only_task_files = rewrites_files(&cmd, &line);
        let (result, changes) = self
            .snapshot_run(
                &line,
                cwd,
                Some(snapshot),
                limits,
                started,
                cancel,
                input,
                only_task_files,
            )
            .await?;
        let passed = result.passed;
        self.note_timeout(&key, &result);
        self.stats.commands.push(format!(
            "{label} ({})",
            if passed {
                "passed"
            } else if result.timed_out {
                "timed out"
            } else {
                "failed"
            }
        ));
        Some(command_result_text(
            &label,
            &result,
            changes.as_ref(),
            "command",
            "narrow it with filter, or call finish",
        ))
    }

    /// Run `cmd` in `cwd` and settle the snapshot taken just before; None when cancelled meanwhile.
    /// The settle always happens, cancelled or timed out, before the cancellation is looked at.
    /// The changes are None when no snapshot was taken (the project is over the limit).
    #[allow(clippy::too_many_arguments)] // each is a distinct input of one command run
    async fn snapshot_run(
        &mut self,
        cmd: &str,
        cwd: PathBuf,
        snapshot: Option<Snapshot>,
        limits: &Limits,
        started: Instant,
        cancel: &CancellationToken,
        input: &TaskInput,
        only_task_files: bool,
    ) -> Option<(VerifyResult, Option<CommandChanges>)> {
        let remaining = Duration::from_secs(input.timeout_secs)
            .saturating_sub(started.elapsed())
            .max(Duration::from_secs(10));
        let timeout = remaining.min(Duration::from_secs(limits.check_timeout_secs));
        self.rec.check_outside();
        let timer = Instant::now();
        let result = run_verify_cancellable(cmd, &cwd, timeout, cancel, &input.verify_env).await;
        self.stats.phases.check += timer.elapsed();
        let timer = Instant::now();
        let changes = snapshot.map(|s| {
            if only_task_files {
                s.settle_task_files_only(&self.sb, &self.rec)
            } else {
                s.settle(&self.sb, &self.rec)
            }
        });
        self.stats.phases.snapshot += timer.elapsed();
        if let Some(c) = &changes {
            self.stats.protected.extend(c.protected.iter().cloned());
            self.stats.unrelated.extend(c.unrelated.iter().cloned());
        }
        self.rec.mark_seen();
        if changes.as_ref().is_some_and(|c| !c.changed.is_empty()) {
            self.unchanged_since_failure = false;
        }
        if cancel.is_cancelled() {
            return None;
        }
        Some((result, changes))
    }

    /// True when the command `key` timed out twice and the project's files still hold what
    /// they held then, so it may not run again until one of them changes.
    fn timeouts_refused(&self, key: &TimeoutKey) -> bool {
        self.timeouts
            .get(key)
            .is_some_and(|(count, state)| *count >= 2 && self.work_state() == *state)
    }

    /// Count one run of the command `key`, with the files as it left them: every timeout
    /// adds one, so after the second the command is refused on unchanged files (and again
    /// after each later timeout); a run that ends without a timeout clears the count.
    /// A cancelled run never gets here.
    fn note_timeout(&mut self, key: &TimeoutKey, result: &VerifyResult) {
        if !result.timed_out {
            self.timeouts.remove(key);
            return;
        }
        let state = self.work_state();
        let (count, last) = self
            .timeouts
            .entry(key.clone())
            .or_insert_with(|| (0, WorkState::new()));
        *count += 1;
        *last = state;
    }

    /// Why the `package.json` scripts behind `cmd` are not the ones it was detected with,
    /// or None when they still are. The baseline is the content the recorder kept when the
    /// task first changed the file, else the content at detection time.
    fn script_changed(&self, cmd: &NamedCommand, detect: &[Option<String>; 3]) -> Option<String> {
        let rel = if cmd.dir == "." {
            "package.json".to_string()
        } else {
            format!("{}/package.json", cmd.dir)
        };
        let abs = self.sb.root().join(&rel);
        // The recorder's original content when the task already changed the file (a file
        // the task created has no scripts to trust), else the detected ones.
        let baseline = self
            .rec
            .touched()
            .into_iter()
            .find(|(p, _, _)| p == &abs)
            .map(|(_, _, original)| {
                original.map_or_else(Default::default, |b| {
                    commands::script_of(&String::from_utf8_lossy(&b), &cmd.name)
                })
            })
            .unwrap_or_else(|| detect.clone());
        // Unreadable or gone: the package manager might take a file further up instead.
        let now = std::fs::read_to_string(&abs).ok();
        if now.is_some_and(|now| baseline == commands::script_of(&now, &cmd.name)) {
            return None;
        }
        Some(format!(
            "the {} scripts of {rel} changed during this task, so run_command refuses them: \
revert the change, or edit the files instead",
            cmd.name
        ))
    }
}

/// The refusal of a command that timed out twice without a file changing in between.
fn timeout_refusal() -> String {
    "the command timed out twice without a change to the project's files, so it does not run \
again. The code most likely keeps it from exiting (an unresolved promise, a timer, a server \
or connection left open). Change the code before running it again."
        .to_string()
}

/// `format`, or a command whose line or `package.json` script passes `--fix` or `--write`:
/// those rewrite whole directories, not just what the task works on.
fn rewrites_files(cmd: &NamedCommand, line: &str) -> bool {
    let scripts = cmd.package_script.iter().flatten().flatten();
    cmd.name == "format"
        || std::iter::once(line)
            .chain(scripts.map(String::as_str))
            .any(|text| {
                text.split(|c: char| c.is_whitespace() || "\"';&|()".contains(c))
                    .any(|word| word == "--fix" || word == "--write")
            })
}

/// What the model sees after `run_check` or one named command ran: the outcome line and,
/// when the command touched files, one line per kind of change (at most 20 paths each).
/// `name` is `check` or, for a command, its label; `changed_word` is `command` or `check`.
fn command_result_text(
    name: &str,
    r: &VerifyResult,
    changes: Option<&CommandChanges>,
    changed_word: &str,
    timeout_advice: &str,
) -> String {
    let mut text = if r.passed {
        format!("{name} passed")
    } else if r.timed_out {
        // The last lines before the kill show where the command hung; nothing was printed
        // when the excerpt holds only the runner's own line.
        let timed_out_line = "verify command timed out after";
        let (first, rest) = match r.detail.split_once('\n') {
            Some((first, rest)) => (first, rest),
            None => (r.detail.as_str(), ""),
        };
        let output = if first.trim_start().starts_with(timed_out_line) {
            rest.to_string()
        } else {
            r.detail.clone()
        };
        let last = if output.trim().is_empty() {
            "nothing was printed before it was stopped".to_string()
        } else {
            format!("last output before it was stopped:\n{}", output.trim())
        };
        format!(
            "{name} timed out; {timeout_advice}. The code most likely keeps it from exiting \
(an unresolved promise, a timer, a server or connection left open).\n{last}"
        )
    } else {
        let why = match r.exit_code {
            Some(code) => format!("exit {code}"),
            None => "no exit code".to_string(),
        };
        format!("{name} failed ({why}):\n{}", r.detail)
    };
    let Some(c) = changes else {
        return truncate_output(text);
    };
    let list = |paths: &[String]| {
        let mut paths = paths.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>();
        if let Some(more) = paths.len().checked_sub(20).filter(|n| *n > 0) {
            paths.truncate(20);
            paths.push(format!("… and {more} more"));
        }
        paths.join(", ")
    };
    if !c.changed.is_empty() {
        text.push_str(&format!(
            "\nfiles changed by this {changed_word}: {}",
            list(&c.changed)
        ));
    }
    if !c.restored.is_empty() {
        text.push_str(&format!(
            "\nprotected files restored: {}",
            list(&c.restored)
        ));
    }
    let put_back: Vec<String> = c
        .unrelated
        .iter()
        .filter(|u| u.put_back)
        .map(|u| u.rel.clone())
        .collect();
    if !put_back.is_empty() {
        text.push_str(&format!(
            "\nfiles this task did not touch were put back (this command keeps only the files you \
             changed): {}",
            list(&put_back)
        ));
    }
    if !c.unrecorded.is_empty() {
        text.push_str(&format!(
            "\nnot recorded (ignore rules changed; revert_task will leave them): {}",
            list(&c.unrecorded)
        ));
    }
    if !c.failed.is_empty() {
        text.push_str(&format!(
            "\ncould not restore or record: {}",
            list(&c.failed)
        ));
    }
    truncate_output(text)
}
