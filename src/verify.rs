//! Runs the project's verify command (build/test) after the model says it is done.

use std::path::Path;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::config::ProjectConfig;

/// Lines the model gets when a verify or check fails, error blocks first.
pub const VERIFY_DETAIL_LINES: usize = 120;
/// Lines the report to the cloud carries when verify fails; it stays compact.
pub const VERIFY_REPORT_LINES: usize = 40;
/// Characters each line of an excerpt may take, so the result stays far below
/// `crate::tools::MAX_TOOL_OUTPUT_CHARS`.
const EXCERPT_LINE_CHARS: usize = 300;

/// Tool parameter first, then `.llm-bridge.toml`; blank means none.
pub fn resolve_verify(param: Option<&str>, project: &ProjectConfig) -> Option<String> {
    param
        .and_then(non_blank)
        .or_else(|| project.verify.as_deref().and_then(non_blank))
}

/// `check` from `.llm-bridge.toml`, else this task's verify command; blank means none.
pub fn resolve_check(project: &ProjectConfig, verify: Option<&str>) -> Option<String> {
    project
        .check
        .as_deref()
        .and_then(non_blank)
        .or_else(|| verify.and_then(non_blank))
}

/// `screenshot` from `.llm-bridge.toml`; blank means none.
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

/// The project's `[env]`, expanded against llm-bridge's own environment, sorted by key.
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
pub async fn run_verify_cancellable(
    cmd: &str,
    cwd: &Path,
    timeout: Duration,
    cancel: &CancellationToken,
    env: &[(String, String)],
) -> VerifyResult {
    let mut command = shell_command(cmd);
    command.envs(env.iter().map(|(k, v)| (k, v)));
    command
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return failure(&format!("failed to start verify command: {e}"));
        }
    };
    let pid = child.id();
    let wait = child.wait_with_output();
    tokio::pin!(wait);
    let outcome = tokio::select! {
        r = tokio::time::timeout(timeout, &mut wait) => Some(r),
        _ = cancel.cancelled() => None,
    };
    if !matches!(outcome, Some(Ok(_))) {
        // Kill the whole tree while the shell is still alive, so its children are found.
        if let Some(pid) = pid {
            kill_tree(pid).await;
        }
    }
    let Some(outcome) = outcome else {
        return failure("verify command cancelled");
    };
    match outcome {
        Ok(Ok(out)) => {
            let mut all = String::from_utf8_lossy(&out.stdout).into_owned();
            all.push_str(&String::from_utf8_lossy(&out.stderr));
            VerifyResult {
                passed: out.status.success(),
                exit_code: out.status.code(),
                detail: excerpt(&all, VERIFY_DETAIL_LINES),
                tail: excerpt(&all, VERIFY_REPORT_LINES),
                timed_out: false,
            }
        }
        Ok(Err(e)) => failure(&format!("verify command failed: {e}")),
        Err(_) => VerifyResult {
            timed_out: true,
            ..failure(&format!(
                "verify command timed out after {}s",
                timeout.as_secs()
            ))
        },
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
    // Own process group, so a timeout can kill everything the shell started.
    c.arg("-c").arg(cmd).process_group(0);
    c
}

#[cfg(windows)]
async fn kill_tree(pid: u32) {
    let _ = tokio::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
}

#[cfg(not(windows))]
async fn kill_tree(pid: u32) {
    let _ = tokio::process::Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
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
/// in full. Otherwise a quarter of `max_lines` is the end of the output, and the rest goes
/// to failure blocks (a marker line with 8 lines before and after it), earliest first.
/// Each gap becomes a `… (N lines omitted)` line, which does not count towards
/// `max_lines`. Without any marker the last `max_lines` lines are returned.
pub fn excerpt(output: &str, max_lines: usize) -> String {
    let stripped = strip_ansi(output);
    let lines: Vec<&str> = stripped.lines().collect();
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
    use super::*;

    fn project(verify: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            verify: verify.map(String::from),
            ..Default::default()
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
