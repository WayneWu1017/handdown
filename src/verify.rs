//! Runs the project's verify command (build/test) after the model says it is done.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(windows)]
use process_wrap::tokio::JobObject;
use process_wrap::tokio::KillOnDrop;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use crate::config::ProjectConfig;

mod summary;

#[cfg(not(windows))]
use process_wrap::tokio::ProcessGroup;

/// Lines the model gets when a verify or check fails, error blocks first.
pub const VERIFY_DETAIL_LINES: usize = 120;
/// Lines the report to the cloud carries when verify fails; it stays compact.
pub const VERIFY_REPORT_LINES: usize = 40;
/// Characters each line of an excerpt may take, so the result stays far below
/// `crate::tools::MAX_TOOL_OUTPUT_CHARS`.
const EXCERPT_LINE_CHARS: usize = 300;
/// How long the pipe readers get to finish after the shell exited, before the command counts
/// as leaving a process running (the pipes are held open by whatever is left).
const LEFTOVER_GRACE: Duration = Duration::from_millis(500);
/// How long the pipe readers get to finish after the shell and its leftovers were killed.
const DRAIN_AFTER_KILL: Duration = Duration::from_secs(2);
/// Appended to both excerpts when the command left a process running that handdown stopped.
const LEFTOVER_NOTE: &str = "note: handdown stopped processes the command left running.";
/// What a timeout usually means, named by the model when a command times out.
pub const TIMEOUT_CAUSE: &str = "the code most likely keeps it from exiting (an unresolved \
promise, a timer, a server or connection left open)";
/// First bytes of each stream a verify or check command prints that handdown keeps, so a
/// command that prints hundreds of MB does not make handdown hold all of it in memory.
const VERIFY_HEAD_BYTES: usize = 256 * 1024;
/// Last bytes of each stream handdown keeps (stdout and stderr each have their own buffer).
const VERIFY_TAIL_BYTES: usize = 768 * 1024;

/// Tool parameter first, then `.handdown.toml`; blank means none.
pub fn resolve_verify(param: Option<&str>, project: &ProjectConfig) -> Option<String> {
    param
        .and_then(non_blank)
        .or_else(|| project.verify.as_deref().and_then(non_blank))
}

/// `check` from `.handdown.toml`, else this task's verify command; blank means none.
pub fn resolve_check(project: &ProjectConfig, verify: Option<&str>) -> Option<String> {
    project
        .check
        .as_deref()
        .and_then(non_blank)
        .or_else(|| verify.and_then(non_blank))
}

/// `screenshot` from `.handdown.toml`; blank means none.
pub fn resolve_screenshot(project: &ProjectConfig) -> Option<String> {
    project.screenshot.as_deref().and_then(non_blank)
}

fn non_blank(s: &str) -> Option<String> {
    (!s.trim().is_empty()).then(|| s.trim().to_string())
}

/// Replace each `${NAME}` (NAME = `[A-Za-z_][A-Za-z0-9_]*`) with `lookup(NAME)`, or ""
/// when it is unset. Anything else, including a lone `$` or an unclosed `${`, stays as is.
pub fn expand_env(value: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let name_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..name_len];
        let valid = after[name_len..].starts_with('}')
            && name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if valid {
            out.push_str(&lookup(name).unwrap_or_default());
            rest = &after[name_len + 1..];
        } else {
            out.push_str("${");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The project's `[env]`, expanded against handdown's own environment, sorted by key.
pub fn resolve_env(project: &ProjectConfig) -> Vec<(String, String)> {
    project
        .env
        .iter()
        .map(|(k, v)| (k.clone(), expand_env(v, |n| std::env::var(n).ok())))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyResult {
    pub passed: bool,
    pub exit_code: Option<i32>,
    /// Error excerpt of stdout followed by stderr for the model and `run_check`
    /// ([`VERIFY_DETAIL_LINES`] lines).
    pub detail: String,
    /// Compact excerpt of the same output for the report to the cloud
    /// ([`VERIFY_REPORT_LINES`] lines).
    pub tail: String,
    pub timed_out: bool,
}

/// `cmd /C` on Windows, `sh -c` elsewhere, with `cwd` as working directory.
pub async fn run_verify(
    cmd: &str,
    cwd: &Path,
    timeout: Duration,
    env: &[(String, String)],
) -> VerifyResult {
    run_verify_cancellable(cmd, cwd, timeout, &CancellationToken::new(), env).await
}

/// Like [`run_verify`], but `cancel` stops the command (whole process tree) early.
///
/// The shell runs in its own job (Windows) or process group (Unix). When the shell ends, the
/// job or group is stopped as a whole, so nothing the command left running outlives it and
/// nothing keeps the output pipes open; on a timeout or a cancel the same happens right away.
pub async fn run_verify_cancellable(
    cmd: &str,
    cwd: &Path,
    timeout: Duration,
    cancel: &CancellationToken,
    env: &[(String, String)],
) -> VerifyResult {
    #[cfg(windows)]
    let cmd = &*with_local_wrapper(cmd, cwd);
    let mut command = process_wrap::tokio::CommandWrap::from(shell_command(cmd));
    command
        .command_mut()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    command.wrap(KillOnDrop);
    #[cfg(windows)]
    command.wrap(JobObject);
    #[cfg(not(windows))]
    command.wrap(ProcessGroup::leader());
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return failure(&format!("failed to start verify command: {e}"));
        }
    };
    // Reading a pipe to its end also waits for every process that still holds it, so each
    // stream is read in a task into a shared buffer and only ever waited for within a limit.
    let out = Arc::new(Mutex::new(Capped::new(
        VERIFY_HEAD_BYTES,
        VERIFY_TAIL_BYTES,
    )));
    let err = Arc::new(Mutex::new(Capped::new(
        VERIFY_HEAD_BYTES,
        VERIFY_TAIL_BYTES,
    )));
    let mut readers = JoinSet::new();
    readers.spawn(read_into(child.stdout().take(), out.clone()));
    readers.spawn(read_into(child.stderr().take(), err.clone()));

    // Only the shell is waited for here (`inner_mut`): the job's own `wait` would also wait
    // for everything the shell left running.
    let ended = tokio::select! {
        r = tokio::time::timeout(timeout, child.inner_mut().wait()) => match r {
            Ok(Ok(status)) => Ended::Shell(status),
            Ok(Err(e)) => Ended::Failed(e),
            Err(_) => Ended::Timeout,
        },
        _ = cancel.cancelled() => Ended::Cancelled,
    };

    // The shell is done: the pipes close at once unless something else still holds them.
    let left_over = match ended {
        Ended::Shell(_) => !drain(&mut readers, LEFTOVER_GRACE).await,
        _ => false,
    };
    // Stop the job or group whatever is in it (nothing is the usual case), then collect what
    // the pipes still hold, within a limit; a reader that is still running is given up.
    let _ = child.start_kill();
    // The job's (group's) own `wait` ends when nothing is left in it, so what was stopped is
    // really gone (its files are released) when this returns.
    let _ = tokio::time::timeout(DRAIN_AFTER_KILL, child.wait()).await;
    drain(&mut readers, DRAIN_AFTER_KILL).await;
    readers.abort_all();
    match ended {
        Ended::Shell(status) => {
            let mut all = out.lock().unwrap().text();
            all.push_str(&err.lock().unwrap().text());
            let mut result = VerifyResult {
                passed: status.success(),
                exit_code: status.code(),
                detail: excerpt(&all, VERIFY_DETAIL_LINES),
                tail: excerpt(&all, VERIFY_REPORT_LINES),
                timed_out: false,
            };
            if left_over {
                for text in [&mut result.detail, &mut result.tail] {
                    text.push('\n');
                    text.push_str(LEFTOVER_NOTE);
                }
            }
            result
        }
        Ended::Failed(e) => failure(&format!("verify command failed: {e}")),
        Ended::Timeout => {
            // What the command printed before it was stopped still shows where it hung;
            // it follows the timeout line.
            let mut all = format!("verify command timed out after {}s\n", timeout.as_secs());
            all.push_str(&out.lock().unwrap().text());
            all.push_str(&err.lock().unwrap().text());
            VerifyResult {
                passed: false,
                exit_code: None,
                detail: excerpt(&all, VERIFY_DETAIL_LINES),
                tail: excerpt(&all, VERIFY_REPORT_LINES),
                timed_out: true,
            }
        }
        Ended::Cancelled => failure("verify command cancelled"),
    }
}

/// A failed verify without command output; the text goes into both excerpts.
fn failure(text: &str) -> VerifyResult {
    VerifyResult {
        passed: false,
        exit_code: None,
        detail: text.to_string(),
        tail: text.to_string(),
        timed_out: false,
    }
}

/// How the command ended.
enum Ended {
    Shell(std::process::ExitStatus),
    Failed(std::io::Error),
    Timeout,
    Cancelled,
}

/// Reads a pipe to its end (or its first error) into `buf`, so what was read survives a
/// reader that is given up on.
///
/// [`Capped`] only keeps the head and the tail, but the pipe is read to the end even once the
/// cap is reached (the middle is dropped), so the command never blocks on a full pipe.
async fn read_into(pipe: Option<impl tokio::io::AsyncRead + Unpin>, buf: Arc<Mutex<Capped>>) {
    use tokio::io::AsyncReadExt;
    let Some(mut pipe) = pipe else { return };
    let mut chunk = [0u8; 8192];
    while let Ok(n) = pipe.read(&mut chunk).await {
        if n == 0 {
            break;
        }
        buf.lock().unwrap().push(&chunk[..n]);
    }
}

/// The head and the tail of one output stream, with the number of bytes dropped in between.
///
/// A verify or check command can print hundreds of MB, so only the first `head` and the last
/// `tail` bytes are kept and the rest is counted; [`Capped::text`] builds the output text,
/// with an omission marker when bytes were dropped.
struct Capped {
    head_cap: usize,
    head: Vec<u8>,
    tail_cap: usize,
    tail: VecDeque<u8>,
    /// Bytes dropped in between the two, so far.
    dropped: usize,
}

impl Capped {
    /// Keeps the first `head` and the last `tail` bytes.
    fn new(head: usize, tail: usize) -> Self {
        Capped {
            head_cap: head,
            head: Vec::with_capacity(head),
            tail_cap: tail,
            tail: VecDeque::with_capacity(tail),
            dropped: 0,
        }
    }

    /// Keeps `bytes`, dropping the middle once head + tail are full.
    fn push(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while !rest.is_empty() && self.head.len() < self.head_cap {
            let take = (self.head_cap - self.head.len()).min(rest.len());
            self.head.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
        }
        // The newest bytes push the oldest out of the tail; what leaves it is dropped.
        self.tail.extend(rest.iter().copied());
        let overflow = self.tail.len().saturating_sub(self.tail_cap);
        self.dropped += overflow;
        self.tail.drain(..overflow);
    }

    /// The output text: everything when nothing was dropped, otherwise head, then a
    /// `… (N bytes omitted)` line, then the tail. Bytes cut mid-character become U+FFFD.
    fn text(&self) -> String {
        if self.dropped == 0 {
            let mut all = Vec::with_capacity(self.head.len() + self.tail.len());
            all.extend_from_slice(&self.head);
            all.extend(self.tail.iter().copied());
            return String::from_utf8_lossy(&all).into_owned();
        }
        let mut text = String::from_utf8_lossy(&self.head).into_owned();
        text.push_str(&format!("\n… ({} bytes omitted)\n", self.dropped));
        let tail: Vec<u8> = self.tail.iter().copied().collect();
        text.push_str(&String::from_utf8_lossy(&tail));
        text
    }
}

/// Waits at most `limit` for every reader to finish; true when they all did.
async fn drain(readers: &mut JoinSet<()>, limit: Duration) -> bool {
    tokio::time::timeout(limit, async {
        while readers.join_next().await.is_some() {}
    })
    .await
    .is_ok()
}

/// `cmd` with `.\` put before a leading `gradlew` / `mvnw` that `cwd` has a script for.
/// With `NoDefaultCurrentDirectoryInExePath` set (Claude Code sets it), cmd.exe does not
/// look in the current directory, so the bare name is not found. Only these two names are
/// touched: the search itself stays off, so no other file in the project can be picked up.
#[cfg(windows)]
fn with_local_wrapper<'a>(cmd: &'a str, cwd: &Path) -> std::borrow::Cow<'a, str> {
    let line = cmd.trim_start();
    let end = line
        .find(|c: char| c.is_whitespace() || "&|<>".contains(c))
        .unwrap_or(line.len());
    let name = line[..end].to_ascii_lowercase();
    let scripts: &[&str] = match name.as_str() {
        "gradlew" | "gradlew.bat" => &["gradlew.bat"],
        "mvnw" => &["mvnw.cmd", "mvnw.bat"],
        "mvnw.cmd" => &["mvnw.cmd"],
        "mvnw.bat" => &["mvnw.bat"],
        _ => return cmd.into(),
    };
    if scripts.iter().any(|script| cwd.join(script).is_file()) {
        format!(".\\{line}").into()
    } else {
        cmd.into()
    }
}

#[cfg(windows)]
fn shell_command(cmd: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("cmd");
    // raw_arg: hand the command line to cmd.exe untouched (no extra quoting).
    // /S makes cmd remove exactly the outer pair added here, so the command's own quotes stay.
    c.args(["/S", "/C"]).raw_arg(format!("\"{cmd}\""));
    c
}

#[cfg(not(windows))]
fn shell_command(cmd: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(cmd);
    c
}

/// True when the line (after stripping ANSI) looks like a failure.
fn is_failure_marker(line: &str) -> bool {
    let t = line.trim_start();
    [
        "--- FAIL",
        "FAIL",
        "error:",
        "error[",
        "Diff in ",
        "✕",
        "✗",
        "×",
        "●",
        "Traceback",
    ]
    .iter()
    .any(|p| t.starts_with(p))
        || [
            "panicked at",
            "error TS",
            "error •",
            ": error",
            "AssertionError",
            "FAILED",
            "Error:",
        ]
        .iter()
        .any(|p| line.contains(p))
        || has_compiler_location(line)
        || summary::is_collapse_note(line)
}

/// A `file.ext:LINE:COL:` location, how Go and others report errors without saying "error".
fn has_compiler_location(line: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = line.split(':').collect();
    parts
        .windows(4)
        .any(|w| w[0].contains('.') && number(w[1]) && number(w[2]))
}

/// Removes ANSI escape sequences (colour codes and the like), keeping other text.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: parameters, then one final byte `@`..=`~`.
            Some('[') => {
                chars.find(|c| matches!(c, '@'..='~'));
            }
            // OSC: ends at BEL or at ESC \.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' || (c == '\u{1b}' && chars.next().is_some()) {
                        break;
                    }
                }
            }
            // Charset selection, e.g. ESC ( B.
            Some('(' | ')') => {
                chars.next();
            }
            _ => {}
        }
    }
    out
}

/// Cuts one line at [`EXCERPT_LINE_CHARS`] characters.
fn clip(line: &str) -> &str {
    line.char_indices()
        .nth(EXCERPT_LINE_CHARS)
        .map_or(line, |(cut, _)| &line[..cut])
}

/// A readable excerpt of a command's output: the failure blocks, then the end.
///
/// ANSI sequences are stripped first. With at most `max_lines` lines the output is returned
/// in full. Otherwise failing tests that share one cause are folded first
/// ([`summary::collapse`]), then a quarter of `max_lines` is the end of the output, and the rest goes
/// to failure blocks (a marker line with 8 lines before and after it), earliest first.
/// Each gap becomes a `… (N lines omitted)` line, which does not count towards
/// `max_lines`. Without any marker the last `max_lines` lines are returned.
pub fn excerpt(output: &str, max_lines: usize) -> String {
    let stripped = strip_ansi(output);
    let mut lines: Vec<&str> = stripped.lines().collect();
    let collapsed = (lines.len() > max_lines)
        .then(|| summary::collapse(&lines))
        .flatten();
    if let Some(collapsed) = &collapsed {
        lines = collapsed.iter().map(String::as_str).collect();
    }
    let n = lines.len();
    let mut keep = vec![n <= max_lines; n];
    if n > max_lines {
        let markers: Vec<usize> = (0..n).filter(|&i| is_failure_marker(lines[i])).collect();
        let tail = if markers.is_empty() {
            max_lines
        } else {
            max_lines / 4
        };
        keep[n - tail..].fill(true);
        let mut budget = max_lines - tail;
        'blocks: for i in markers {
            for k in &mut keep[i.saturating_sub(8)..(i + 9).min(n)] {
                if *k {
                    continue;
                }
                if budget == 0 {
                    break 'blocks;
                }
                *k = true;
                budget -= 1;
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut omitted = 0usize;
    for (line, keep) in lines.iter().zip(keep) {
        if !keep {
            omitted += 1;
            continue;
        }
        if omitted > 0 {
            out.push(format!("… ({omitted} lines omitted)"));
            omitted = 0;
        }
        out.push(clip(line).to_string());
    }
    if omitted > 0 {
        out.push(format!("… ({omitted} lines omitted)"));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn project(verify: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            verify: verify.map(String::from),
            ..Default::default()
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn bare_wrapper_runs_without_current_directory_search() {
        let d = tempfile::tempdir().unwrap();
        for name in ["gradlew.bat", "mvnw.cmd"] {
            std::fs::write(d.path().join(name), "@echo wrapper-ran %*\r\n").unwrap();
        }
        let env = [("NoDefaultCurrentDirectoryInExePath".into(), "1".into())];
        for cmd in [
            "gradlew test",
            "GradleW.bat test",
            "  mvnw test",
            "gradlew&echo done",
        ] {
            let r = run_verify(cmd, d.path(), Duration::from_secs(30), &env).await;
            assert_eq!(r.exit_code, Some(0), "{cmd}: {}", r.tail);
            assert!(r.tail.contains("wrapper-ran"), "{cmd}: {}", r.tail);
        }
    }

    #[cfg(windows)]
    #[test]
    fn only_a_wrapper_that_is_there_gets_the_prefix() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(with_local_wrapper("gradlew test", d.path()), "gradlew test");
        std::fs::write(d.path().join("gradlew.bat"), "").unwrap();
        assert_eq!(
            with_local_wrapper("gradlew test", d.path()),
            ".\\gradlew test"
        );
        for cmd in [
            ".\\gradlew test",
            "gradlew-x test",
            "echo gradlew",
            "mvnw test",
        ] {
            assert_eq!(with_local_wrapper(cmd, d.path()), cmd);
        }
    }

    #[test]
    fn resolve_prefers_param() {
        assert_eq!(
            resolve_verify(Some("a"), &project(Some("b"))).as_deref(),
            Some("a")
        );
    }

    #[test]
    fn resolve_falls_back_to_project() {
        assert_eq!(
            resolve_verify(None, &project(Some("b"))).as_deref(),
            Some("b")
        );
    }

    fn project_with_check(check: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            check: check.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn resolve_check_prefers_check_then_verify() {
        assert_eq!(
            resolve_check(&project_with_check(Some("cargo check")), Some("cargo test")).as_deref(),
            Some("cargo check")
        );
        assert_eq!(
            resolve_check(&project_with_check(None), Some("cargo test")).as_deref(),
            Some("cargo test")
        );
    }

    #[test]
    fn resolve_check_none_when_nothing_or_blank() {
        assert_eq!(resolve_check(&project_with_check(None), None), None);
        assert_eq!(resolve_check(&project_with_check(Some("  ")), None), None);
        assert_eq!(
            resolve_check(&project_with_check(Some("  ")), Some("x")).as_deref(),
            Some("x")
        );
        assert_eq!(resolve_check(&project_with_check(None), Some("  ")), None);
    }

    #[test]
    fn resolve_screenshot_ignores_blank() {
        assert_eq!(resolve_screenshot(&project(None)), None);
        assert_eq!(resolve_screenshot(&project_with_screenshot(None)), None);
        assert_eq!(
            resolve_screenshot(&project_with_screenshot(Some("  "))),
            None
        );
        assert_eq!(
            resolve_screenshot(&project_with_screenshot(Some(" snap.sh "))).as_deref(),
            Some("snap.sh")
        );
    }

    fn project_with_screenshot(screenshot: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            screenshot: screenshot.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn resolve_empty_is_none() {
        assert_eq!(resolve_verify(Some("  "), &project(None)), None);
        assert_eq!(resolve_verify(None, &project(Some(""))), None);
        assert_eq!(
            resolve_verify(Some(""), &project(Some("b"))).as_deref(),
            Some("b")
        );
    }

    #[tokio::test]
    async fn passing_command() {
        let d = tempfile::tempdir().unwrap();
        let r = run_verify("exit 0", d.path(), Duration::from_secs(30), &[]).await;
        assert!(r.passed);
        assert_eq!(r.exit_code, Some(0));
        assert!(!r.timed_out);
    }

    #[tokio::test]
    async fn failing_command_excerpts() {
        let d = tempfile::tempdir().unwrap();
        let cmd = if cfg!(windows) {
            "(for /L %i in (1,1,200) do @echo line %i) & exit 1"
        } else {
            "for i in $(seq 1 200); do echo line $i; done; exit 1"
        };
        let r = run_verify(cmd, d.path(), Duration::from_secs(30), &[]).await;
        assert!(!r.passed);
        assert_eq!(r.exit_code, Some(1));
        // No marker at all: the last detail lines with one omission line on top.
        let lines: Vec<&str> = r.detail.lines().collect();
        assert_eq!(lines.len(), VERIFY_DETAIL_LINES + 1, "{}", r.detail);
        assert_eq!(lines[0], "… (80 lines omitted)", "{}", r.detail);
        assert_eq!(lines[1].trim(), "line 81");
        assert_eq!(lines.last().unwrap().trim(), "line 200");
        // The report excerpt is the compact one: 40 lines plus the omission line.
        assert_eq!(
            r.tail.lines().count(),
            VERIFY_REPORT_LINES + 1,
            "{}",
            r.tail
        );
        assert_eq!(r.tail.lines().last().unwrap().trim(), "line 200");
    }

    fn capped(head: usize, tail: usize, chunks: &[&[u8]]) -> Capped {
        let mut c = Capped::new(head, tail);
        for chunk in chunks {
            c.push(chunk);
        }
        c
    }

    #[test]
    fn capped_under_the_cap_is_unchanged() {
        let c = capped(8, 8, &[b"abc", b"def"]);
        assert_eq!(c.text(), "abcdef");
        assert_eq!(c.text(), c.text());
    }

    #[test]
    fn capped_exactly_at_the_cap_is_unchanged() {
        assert_eq!(capped(8, 8, &[b"abcdefg", b"h"]).text(), "abcdefgh");
        assert_eq!(
            capped(8, 8, &[b"abcdefghijklmnop"]).text(),
            "abcdefghijklmnop"
        );
    }

    #[test]
    fn capped_over_the_cap_keeps_head_and_tail_in_order() {
        // 14 bytes, 8 kept: 6 dropped.
        let c = capped(4, 4, &[b"0123456789abcd"]);
        assert_eq!(c.text(), "0123\n… (6 bytes omitted)\nabcd");
        // 26 bytes over two pushes, 8 kept: 18 dropped.
        let c = capped(4, 4, &[&[b'x'; 20], b"tail!!"]);
        assert_eq!(c.text(), "xxxx\n… (18 bytes omitted)\nil!!");
    }

    #[test]
    fn capped_many_small_pushes_match_one_big_push() {
        let bytes: Vec<u8> = (0..30u8).collect();
        let one = capped(4, 4, &[bytes.as_slice()]);
        let many: Vec<&[u8]> = bytes.chunks(3).collect();
        let small = capped(4, 4, &many);
        assert_eq!(one.text(), small.text());
        assert_eq!(one.dropped, small.dropped);
        assert_eq!(
            one.text(),
            format!("\u{0}\u{1}\u{2}\u{3}\n… ({} bytes omitted)\n", 22)
                + "\u{1a}\u{1b}\u{1c}\u{1d}"
        );
    }

    #[test]
    fn capped_survives_a_char_cut_at_the_boundaries() {
        // The 2-byte é sits on both boundaries: the head ends on its first byte and the
        // tail starts on its second. 8 bytes, 4 kept: 4 dropped.
        let c = capped(2, 2, &[b"a\xc3\xa9bb\xc3\xa9c"]);
        assert_eq!(c.dropped, 4);
        assert_eq!(c.text(), "a\u{fffd}\n… (4 bytes omitted)\n\u{fffd}c");
    }

    #[test]
    fn capped_handles_one_huge_line_without_a_newline() {
        let bytes = vec![b'x'; 1000];
        let c = capped(10, 10, &[bytes.as_slice()]);
        assert_eq!(c.text(), "xxxxxxxxxx\n… (980 bytes omitted)\nxxxxxxxxxx");
    }

    fn numbered(n: usize) -> String {
        (1..=n)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The measured failure: a failing test, then pages of SKIP, then `FAIL`.
    fn go_test_like_output() -> String {
        let mut out = String::from("    x_test.go:42: got 1, want 2\n--- FAIL: TestX (0.00s)\n");
        for i in 0..200 {
            out.push_str(&format!("--- SKIP: TestSkip{i:03}\n"));
        }
        out.push_str("FAIL\n");
        out
    }

    fn content_lines(r: &str) -> usize {
        r.lines().filter(|l| !l.contains("lines omitted")).count()
    }

    #[test]
    fn excerpt_short_output_untouched() {
        let out = "a\nb\nc";
        assert_eq!(excerpt(out, 10), "a\nb\nc");
        assert_eq!(excerpt(out, 3), "a\nb\nc");
        assert_eq!(excerpt("", 10), "");
    }

    #[test]
    fn excerpt_keeps_a_failure_far_above_the_end() {
        for max in [VERIFY_DETAIL_LINES, VERIFY_REPORT_LINES] {
            let r = excerpt(&go_test_like_output(), max);
            assert!(r.contains("x_test.go:42: got 1, want 2"), "{r}");
            assert!(r.contains("--- FAIL: TestX"), "{r}");
            assert!(r.ends_with("--- SKIP: TestSkip199\nFAIL"), "{r}");
            assert!(r.contains("lines omitted"), "{r}");
            assert!(content_lines(&r) <= max, "{r}");
        }
    }

    #[test]
    fn excerpt_caps_many_failures_earliest_first() {
        let out = (0..500)
            .map(|i| format!("error: number {i:03}"))
            .collect::<Vec<_>>()
            .join("\n");
        let r = excerpt(&out, 40);
        assert_eq!(content_lines(&r), 40, "{r}");
        assert!(r.starts_with("error: number 000\n"), "{r}");
        assert!(r.ends_with("error: number 499"), "{r}");
        assert!(r.contains("… (460 lines omitted)"), "{r}");
    }

    #[test]
    fn excerpt_strips_ansi() {
        let out = "\u{1b}[31msrc/lib.rs: error[E0308]: mismatched types\u{1b}[0m\nnote: expected\n";
        assert_eq!(
            excerpt(out, 10),
            "src/lib.rs: error[E0308]: mismatched types\nnote: expected"
        );
        assert_eq!(
            strip_ansi("\u{1b}[41m\u{1b}[1m FAIL \u{1b}[22m\u{1b}[49m x"),
            " FAIL  x"
        );
    }

    #[test]
    fn excerpt_knows_compiler_locations() {
        assert!(is_failure_marker("internal/api/h.go:12:3: undefined: Foo"));
        assert!(is_failure_marker("./h.go:12:3: too many arguments"));
        assert!(!is_failure_marker("2026-12-14 12:30:45: started"));
        assert!(!is_failure_marker(
            "    db_test.go:90: set TEST_DATABASE_URL"
        ));
        assert!(!is_failure_marker("--- SKIP: TestX (0.00s)"));
        assert!(!is_failure_marker("test result: ok. 3 passed; 0 failed"));
    }

    #[test]
    fn excerpt_respects_max_lines_and_cuts_long_lines() {
        let r = excerpt(&numbered(500), 20);
        let content: Vec<&str> = r.lines().filter(|l| !l.contains("lines omitted")).collect();
        assert_eq!(content.len(), 20, "{r}");
        assert_eq!(content.first().unwrap().trim(), "line 481", "{r}");
        assert_eq!(content.last().unwrap().trim(), "line 500", "{r}");
        assert!(r.starts_with("… (480 lines omitted)"), "{r}");
        let long = "x".repeat(400);
        let r = excerpt(&long, 10);
        assert_eq!(r.chars().count(), 300, "{r}");
    }

    #[test]
    fn excerpt_without_marker_has_one_omission_on_top() {
        let r = excerpt(&numbered(500), 20);
        assert!(r.starts_with("… (480 lines omitted)\nline 481\n"), "{r}");
        assert_eq!(
            r.lines().filter(|l| l.contains("lines omitted")).count(),
            1,
            "{r}"
        );
    }

    #[test]
    fn excerpt_shows_separate_failures_in_order() {
        let noise = "noise\n".repeat(100);
        let out =
            format!("{noise}--- FAIL: TestA\n{noise}Traceback (most recent call last):\n{noise}");
        let r = excerpt(&out, 60);
        let fail = r.find("--- FAIL: TestA").unwrap();
        let trace = r.find("Traceback").unwrap();
        assert!(fail < trace, "{r}");
        assert!(r.contains("… (92 lines omitted)"), "{r}");
        assert!(content_lines(&r) <= 60, "{r}");
    }

    #[test]
    fn excerpt_folds_repeated_failures_to_show_the_distinct_one() {
        let mut out = String::from("running 311 tests\n");
        for i in 0..311 {
            out.push_str(&format!("test t{i} ... FAILED\n"));
        }
        out.push_str("\nfailures:\n\n");
        for i in 0..311 {
            let value = if i < 310 { 42 } else { 7 };
            out.push_str(&format!(
                "---- t{i} stdout ----\nthread 't{i}' (12) panicked at src/lib.rs:10:5:\nassertion failed\n  left: {value}\n\n"
            ));
        }
        out.push_str("\nfailures:\n");
        for i in 0..311 {
            out.push_str(&format!("    t{i}\n"));
        }
        out.push_str("\ntest result: FAILED. 0 passed; 311 failed\n");
        for max in [VERIFY_DETAIL_LINES, VERIFY_REPORT_LINES] {
            let r = excerpt(&out, max);
            assert!(r.contains("… (310 failures with the same cause, shown once below; also: t1, t2, t3, …)\n---- t0 stdout ----"), "{r}");
            assert!(r.contains("left: 42"), "{r}");
            assert!(r.contains("---- t310 stdout ----"), "{r}");
            assert!(r.contains("left: 7"), "{r}");
            assert!(!r.contains("t1 stdout"), "{r}");
            assert!(
                r.ends_with("test result: FAILED. 0 passed; 311 failed"),
                "{r}"
            );
            assert!(content_lines(&r) <= max, "{r}");
        }
        // Output that fits is returned in full, repeats and all.
        let all = excerpt(&out, out.lines().count());
        assert_eq!(all, out.lines().collect::<Vec<_>>().join("\n"));
    }

    /// `cmd /C` alone drops the first and last quote of a line that starts with one and has
    /// more than two, which breaks a quoted program path.
    #[cfg(windows)]
    #[tokio::test]
    async fn quoted_commands_keep_their_quotes() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("with space");
        std::fs::create_dir(&dir).unwrap();
        let bat = dir.join("env.bat");
        std::fs::write(&bat, "@echo env-loaded").unwrap();
        let bat = bat.display();
        for cmd in [format!("\"{bat}\""), format!("\"{bat}\" && echo \"done\"")] {
            let r = run_verify(&cmd, d.path(), Duration::from_secs(30), &[]).await;
            assert!(r.passed, "{cmd}: {r:?}");
            assert!(r.tail.contains("env-loaded"), "{cmd}: {r:?}");
        }
    }

    #[tokio::test]
    async fn runs_in_cwd() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("marker.txt"), "x").unwrap();
        let cmd = if cfg!(windows) {
            "if exist marker.txt (exit 0) else (exit 3)"
        } else {
            "test -f marker.txt"
        };
        assert!(
            run_verify(cmd, d.path(), Duration::from_secs(30), &[])
                .await
                .passed
        );
    }

    #[tokio::test]
    async fn timeout_kills() {
        let d = tempfile::tempdir().unwrap();
        let cmd = if cfg!(windows) {
            "ping -n 10 127.0.0.1 >nul"
        } else {
            "sleep 10"
        };
        let start = std::time::Instant::now();
        let r = run_verify(cmd, d.path(), Duration::from_millis(300), &[]).await;
        assert!(r.timed_out);
        assert!(!r.passed);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// Output printed before the kill survives the timeout: the model sees the last lines
    /// the command wrote, on stdout and on stderr.
    #[tokio::test]
    async fn timeout_keeps_the_output_before_the_kill() {
        let d = tempfile::tempdir().unwrap();
        let (cmd, printed) = if cfg!(windows) {
            (
                "echo stdout-line& echo stderr-line 1>&2& ping -n 10 127.0.0.1 >nul",
                "stdout-line",
            )
        } else {
            (
                "echo stdout-line; echo stderr-line 1>&2; sleep 10",
                "stdout-line",
            )
        };
        // Generous for a loaded machine: the echoes must have run before the kill.
        let start = Instant::now();
        let r = run_verify(cmd, d.path(), Duration::from_secs(3), &[]).await;
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert!(r.timed_out);
        assert!(!r.passed);
        assert!(r.detail.contains(printed), "{r:?}");
        assert!(r.detail.contains("stderr-line"), "{r:?}");
        assert!(r.tail.contains(printed), "{r:?}");
        // Nothing was printed: only the runner's own line is left.
        let quiet = if cfg!(windows) {
            "ping -n 10 127.0.0.1 >nul"
        } else {
            "sleep 10"
        };
        let r = run_verify(quiet, d.path(), Duration::from_millis(500), &[]).await;
        assert!(r.timed_out);
        assert_eq!(
            r.detail.trim(),
            "verify command timed out after 0s",
            "{r:?}"
        );
    }

    #[tokio::test]
    async fn timeout_kills_grandchildren() {
        let d = tempfile::tempdir().unwrap();
        // A nested shell: killing only the outer shell would leave this one running.
        let cmd = if cfg!(windows) {
            r#"cmd /C "ping -n 3 127.0.0.1 >nul & echo x > after.txt""#
        } else {
            "sh -c 'sleep 2; echo x > after.txt'"
        };
        let r = run_verify(cmd, d.path(), Duration::from_millis(300), &[]).await;
        assert!(r.timed_out);
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "grandchild survived the timeout"
        );
    }

    #[test]
    fn expand_env_cases() {
        let lookup = |k: &str| (k == "A").then(|| "1".to_string());
        assert_eq!(expand_env("x${A}y", lookup), "x1y");
        assert_eq!(expand_env("${MISSING}", lookup), "");
        assert_eq!(expand_env("$A ${ bad} ${A", lookup), "$A ${ bad} ${A");
        assert_eq!(expand_env("${A}${A}", lookup), "11");
    }

    #[tokio::test]
    async fn verify_sees_env() {
        let d = tempfile::tempdir().unwrap();
        let cmd = if cfg!(windows) {
            r#"if "%LB_TEST%"=="ok" (exit 0) else (exit 1)"#
        } else {
            r#"test "$LB_TEST" = ok"#
        };
        let env = vec![("LB_TEST".to_string(), "ok".to_string())];
        let r = run_verify(cmd, d.path(), Duration::from_secs(30), &env).await;
        assert!(r.passed, "{r:?}");
    }

    /// A leftover child of the command: it writes `after.txt` into the project after a delay.
    /// `tail` is what the command itself runs after starting the child.
    fn leftover_cmd(delay: u32, tail: &str) -> String {
        if cfg!(windows) {
            format!(
                r#"start /b cmd /C "ping -n {delay} 127.0.0.1 >nul & echo x > after.txt" & {tail}"#
            )
        } else {
            format!("sh -c 'sleep {delay}; echo x > after.txt' & {tail}")
        }
    }

    /// The measured bug: a command that starts a background child and exits must not wait for
    /// it (the pipes stay open), and the child must be stopped, not left running.
    #[tokio::test]
    async fn a_leftover_child_is_stopped_when_the_command_ends() {
        let d = tempfile::tempdir().unwrap();
        let start = Instant::now();
        let r = run_verify_cancellable(
            &leftover_cmd(4, if cfg!(windows) { "exit /b 0" } else { "exit 0" }),
            d.path(),
            Duration::from_secs(30),
            &CancellationToken::new(),
            &[],
        )
        .await;
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        assert!(r.passed, "{r:?}");
        assert!(!r.timed_out);
        assert!(r.detail.ends_with(LEFTOVER_NOTE), "{r:?}");
        assert!(r.tail.ends_with(LEFTOVER_NOTE), "{r:?}");
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "the leftover child survived"
        );
    }

    #[tokio::test]
    async fn a_failing_command_with_a_leftover_is_stopped_too() {
        let d = tempfile::tempdir().unwrap();
        let cmd = leftover_cmd(4, if cfg!(windows) { "exit /b 3" } else { "exit 3" });
        let start = Instant::now();
        let r = run_verify_cancellable(
            &cmd,
            d.path(),
            Duration::from_secs(30),
            &CancellationToken::new(),
            &[],
        )
        .await;
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        assert!(!r.passed);
        assert!(!r.timed_out);
        assert_eq!(r.exit_code, Some(3), "{r:?}");
        assert!(r.detail.ends_with(LEFTOVER_NOTE), "{r:?}");
        assert!(r.tail.ends_with(LEFTOVER_NOTE), "{r:?}");
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "the leftover child survived"
        );
    }

    /// A command that ends with no leftovers keeps its output exactly: no note, no extra wait.
    #[tokio::test]
    async fn a_command_without_leftovers_is_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let start = Instant::now();
        let r = run_verify_cancellable(
            "echo hello",
            d.path(),
            Duration::from_secs(30),
            &CancellationToken::new(),
            &[],
        )
        .await;
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
        assert!(r.passed);
        assert_eq!(r.exit_code, Some(0));
        assert!(r.detail.contains("hello"), "{r:?}");
        assert!(r.tail.contains("hello"), "{r:?}");
        assert!(!r.detail.contains("note:"), "{r:?}");
        assert!(!r.tail.contains("note:"), "{r:?}");
    }

    #[tokio::test]
    async fn a_large_output_is_read_completely() {
        let d = tempfile::tempdir().unwrap();
        let cmd = if cfg!(windows) {
            "for /L %i in (1,1,20000) do @echo line %i"
        } else {
            "seq 1 20000 | sed 's/^/line /'"
        };
        let r = run_verify_cancellable(
            cmd,
            d.path(),
            Duration::from_secs(30),
            &CancellationToken::new(),
            &[],
        )
        .await;
        assert!(r.passed, "{r:?}");
        let last = r.tail.lines().last().unwrap().trim_end();
        assert_eq!(last, "line 20000", "{r:?}");
        assert!(!r.tail.contains("note:"), "{r:?}");
    }

    /// More output than the head + tail cap must not stop the pipe from being read: the
    /// command ends, and the end of its output is kept.
    #[tokio::test]
    async fn a_huge_output_is_capped_but_still_drained() {
        let d = tempfile::tempdir().unwrap();
        // ~1.2 MB of output (6000 numbered lines of ~200 bytes), past the head + tail cap.
        // A loop of short lines is far too slow on Windows (cmd's `echo` alone takes
        // seconds), so each line is long. The whole thing ends in `exit 1`, so the shell's
        // status is that of `exit`.
        let long = "abcdefghij".repeat(20);
        let cmd: String = if cfg!(windows) {
            format!("(for /L %i in (1,1,6000) do @echo line %i {long}) & exit 1")
        } else {
            format!("seq 1 6000 | sed 's/^/line /; s/$/ {long}/' && exit 1")
        };
        let r = run_verify(&cmd, d.path(), Duration::from_secs(10), &[]).await;
        // A reader that stopped at the cap would leave the command blocked on a full pipe
        // until the timeout.
        assert!(!r.timed_out, "{r:?}");
        assert!(!r.passed, "{r:?}");
        assert_eq!(r.exit_code, Some(1), "{r:?}");
        // The omission marker sits mid-output, so the excerpt may drop it (the buffer's own
        // tests cover it); the end of the output is what must be visible: the last numbered
        // line is the one the command printed last.
        let last_line = r.detail.lines().last().unwrap();
        let number: usize = last_line
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(number, 6000, "{r:?}");
    }

    #[tokio::test]
    async fn a_timeout_stops_a_leftover() {
        let d = tempfile::tempdir().unwrap();
        // The command itself keeps running, so the timeout hits, with a leftover beside it.
        let tail = if cfg!(windows) {
            "ping -n 30 127.0.0.1 >nul"
        } else {
            "sleep 30"
        };
        let cmd = leftover_cmd(2, tail);
        let cancel = CancellationToken::new();
        let start = Instant::now();
        let r =
            run_verify_cancellable(&cmd, d.path(), Duration::from_millis(300), &cancel, &[]).await;
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        assert!(r.timed_out);
        assert!(
            r.tail.starts_with("verify command timed out after"),
            "{r:?}"
        );
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "the leftover child survived the timeout"
        );
    }

    #[tokio::test]
    async fn a_cancel_stops_a_leftover() {
        let d = tempfile::tempdir().unwrap();
        let tail = if cfg!(windows) {
            "ping -n 30 127.0.0.1 >nul"
        } else {
            "sleep 30"
        };
        let cmd = leftover_cmd(2, tail);
        let cancel = CancellationToken::new();
        let cancel2 = cancel.clone();
        let stopper = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            cancel2.cancel();
        });
        let start = Instant::now();
        let r = run_verify_cancellable(&cmd, d.path(), Duration::from_secs(30), &cancel, &[]).await;
        stopper.await.unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        assert!(r.tail.starts_with("verify command cancelled"), "{r:?}");
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "the leftover child survived the cancellation"
        );
    }

    /// The measured lock: a leftover child still running must not hold an .exe of the project.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_leftover_does_not_keep_an_exe_locked() {
        let d = tempfile::tempdir().unwrap();
        let ping = std::env::var_os("SystemRoot")
            .map(|root| Path::new(&root).join("System32").join("ping.exe"))
            .expect("%SystemRoot%");
        let held = d.path().join("held.exe");
        std::fs::copy(&ping, &held).unwrap();
        let cmd = format!(
            r#"start /b "" "{}" -n 30 127.0.0.1 >nul 2>&1 & exit 0"#,
            held.display()
        );
        let start = Instant::now();
        let r = run_verify_cancellable(
            &cmd,
            d.path(),
            Duration::from_secs(30),
            &CancellationToken::new(),
            &[],
        )
        .await;
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        assert!(r.passed, "{r:?}");
        // The leftover is still within its 30 seconds; the copy must be deletable anyway. Windows
        // lets go of a killed program's file a moment later (about 0.1 s), so it is retried.
        let began = Instant::now();
        let mut removed = std::fs::remove_file(&held);
        while removed.is_err() && began.elapsed() < Duration::from_secs(8) {
            tokio::time::sleep(Duration::from_millis(100)).await;
            removed = std::fs::remove_file(&held);
        }
        removed.expect("the leftover child still locks held.exe");
    }

    #[test]
    fn resolve_env_expands_from_process_env() {
        let mut p = project(None);
        p.env.insert("B".into(), "pre;${PATH}".into());
        let env = resolve_env(&p);
        assert_eq!(env.len(), 1);
        assert_eq!(env[0].0, "B");
        assert_eq!(env[0].1, format!("pre;{}", std::env::var("PATH").unwrap()));
    }
}
