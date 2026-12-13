//! Takes, compares and describes screenshots around a code change.
//!
//! The project's screenshot command writes PNG files into a folder that is passed to it in
//! `LLM_BRIDGE_SHOTS`; `capture` runs it once before and once after the change, `compare` splits
//! the file names into unchanged / changed / missing / added, and `judge_prompt` asks a vision
//! model about the AFTER screenshot.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::verify::run_verify_cancellable;

/// The environment variable the screenshot folder is passed in.
pub const SHOTS_ENV: &str = "LLM_BRIDGE_SHOTS";
/// How many changed screens one check sends to the model at most.
pub const MAX_JUDGED: usize = 20;

/// File name -> file contents.
pub type Shots = BTreeMap<String, Vec<u8>>;

/// Runs the project's screenshot command in `root` with `LLM_BRIDGE_SHOTS` set to a fresh `dir`
/// and returns what it wrote there. `dir` must be absolute. A failed, timed-out or cancelled
/// command returns `Err` with the last lines of its output.
pub async fn capture(
    cmd: &str,
    root: &Path,
    dir: &Path,
    timeout: Duration,
    cancel: &CancellationToken,
    env: &[(String, String)],
) -> Result<Shots, String> {
    let dir = absolute(dir)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("cannot clear {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let mut full: Vec<(String, String)> = env.to_vec();
    full.push((SHOTS_ENV.to_string(), dir.display().to_string()));
    let result = run_verify_cancellable(cmd, root, timeout, cancel, &full).await;
    if !result.passed {
        // The runner is verify's; its own messages must not send anyone looking at verify.
        return Err(match result.tail.strip_prefix("verify command") {
            Some(rest) => format!("screenshot command{rest}"),
            None => result.tail.replacen(
                "failed to start verify command",
                "failed to start screenshot command",
                1,
            ),
        });
    }
    let shots = read_shots(&dir);
    if shots.is_empty() {
        return Err("the screenshot command produced no PNG files".into());
    }
    Ok(shots)
}

/// Without Windows' `\\?\` prefix (which `dunce` drops), so `%VAR%\name.png` works in `cmd`.
fn absolute(dir: &Path) -> Result<PathBuf, String> {
    dunce::canonicalize(dir)
        .or_else(|_| std::path::absolute(dir))
        .map_err(|e| format!("cannot make {} absolute: {e}", dir.display()))
}

/// The `.png` files (any case) in the first level of `dir`, sorted by file name.
pub fn read_shots(dir: &Path) -> Shots {
    let mut shots = Shots::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return shots;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".png") || !entry.path().is_file() {
            continue;
        }
        if let Ok(bytes) = std::fs::read(entry.path()) {
            shots.insert(name, bytes);
        }
    }
    shots
}

/// How the AFTER file names relate to the BEFORE ones, every list sorted by file name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Diff {
    /// In both, byte-identical.
    pub unchanged: Vec<String>,
    /// In both, different bytes.
    pub changed: Vec<String>,
    /// Only in BEFORE.
    pub missing: Vec<String>,
    /// Only in AFTER.
    pub added: Vec<String>,
}

pub fn compare(before: &Shots, after: &Shots) -> Diff {
    let mut diff = Diff::default();
    for (name, b) in before {
        match after.get(name) {
            Some(a) if a == b => diff.unchanged.push(name.clone()),
            Some(_) => diff.changed.push(name.clone()),
            None => diff.missing.push(name.clone()),
        }
    }
    for name in after.keys() {
        if !before.contains_key(name) {
            diff.added.push(name.clone());
        }
    }
    diff
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// What the model says is broken.
    Broken(String),
    /// The first line starts with neither word.
    Unclear,
}

/// Reads the answer: the first non-empty line must start with the whole word BROKEN or OK.
pub fn parse_verdict(answer: &str) -> Verdict {
    let mut lines = answer.lines().map(str::trim).skip_while(|l| l.is_empty());
    let Some(line) = lines.next() else {
        return Verdict::Unclear;
    };
    // Skip markdown decoration such as `**` in front of the word.
    let rest = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    // `get` so that a multi-byte character there cannot panic; the word must also end there,
    // so "okay" is neither OK nor BROKEN.
    let after_word = |word: &str| {
        let head = rest.get(..word.len())?;
        let tail = &rest[word.len()..];
        (head.eq_ignore_ascii_case(word) && !tail.starts_with(|c: char| c.is_ascii_alphanumeric()))
            .then_some(tail)
    };
    if after_word("ok").is_some() {
        return Verdict::Ok;
    }
    if let Some(tail) = after_word("broken") {
        return Verdict::Broken(reason(std::iter::once(tail).chain(lines)));
    }
    Verdict::Unclear
}

/// The rest of the first line plus the following lines, without leading `*`, `:` and `-`.
fn reason<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let text = lines
        .map(|l| {
            l.trim_start_matches(|c: char| matches!(c, '*' | ':' | '-') || c.is_whitespace())
                .trim_end()
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        "no reason given".into()
    } else {
        text
    }
}

/// Width and height from the PNG signature + IHDR (bytes 16..24, big endian).
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 24 || png[..8] != *SIGNATURE || &png[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(png[20..24].try_into().ok()?);
    Some((width, height))
}

/// The question for the vision model about one AFTER screenshot. The whole ` at {size}` part is
/// left out when the size cannot be read from the PNG header.
pub fn judge_prompt(task: &str, instructions: &[String], after_png: &[u8]) -> String {
    const TEMPLATE: &str = "These are two screenshots of the same app page at {size}: the first is BEFORE a code change, the second is AFTER it. The code change was made for the task below. The task may also describe things that cannot be seen on this page.\n<task>\n{task}\n</task>\nApart from changes that task calls for, did anything on the page get visibly broken, for example content that disappeared or moved out of view, overlapping elements, cut-off text or lost styling? Differences that the task explains are fine, including other content shifting to make room for them. Answer with BROKEN or OK alone on the first line, then one or two sentences saying what is broken and where.";
    let size = png_size(after_png)
        .map(|(w, h)| format!(" at {w}x{h}"))
        .unwrap_or_default();
    let mut task_block = task.to_string();
    if !instructions.is_empty() {
        task_block.push_str("\nLater instructions:\n");
        for instruction in instructions {
            task_block.push_str(instruction);
            task_block.push('\n');
        }
    }
    TEMPLATE
        .replace(" at {size}", &size)
        .replace("{task}", task_block.trim_end_matches('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shots(entries: &[(&str, &[u8])]) -> Shots {
        entries
            .iter()
            .map(|(name, bytes)| (name.to_string(), bytes.to_vec()))
            .collect()
    }

    #[test]
    fn read_shots_takes_top_level_pngs_only() {
        let d = tempfile::tempdir().unwrap();
        for name in ["a.png", "B.PNG", "中文 頁.png", "c.jpg", "old.txt"] {
            std::fs::write(d.path().join(name), b"x").unwrap();
        }
        std::fs::create_dir(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join("sub/d.png"), b"y").unwrap();
        let s = read_shots(d.path());
        assert_eq!(
            s.keys().collect::<Vec<_>>(),
            vec!["B.PNG", "a.png", "中文 頁.png"]
        );
        assert_eq!(s["a.png"], b"x");
        assert_eq!(read_shots(&d.path().join("missing")), Shots::new());
    }

    #[test]
    fn compare_sorts_screens_into_four_groups() {
        let before = shots(&[
            ("d.png", b"d"),
            ("b.png", b"b"),
            ("a.png", b"a1"),
            ("c.png", b"c"),
        ]);
        let after = shots(&[
            ("a.png", b"a2"),
            ("b.png", b"b"),
            ("e.png", b"e"),
            ("f.png", b"f"),
        ]);
        let diff = compare(&before, &after);
        assert_eq!(
            diff,
            Diff {
                unchanged: vec!["b.png".into()],
                changed: vec!["a.png".into()],
                missing: vec!["c.png".into(), "d.png".into()],
                added: vec!["e.png".into(), "f.png".into()],
            }
        );
        let same = shots(&[("z.png", b"z"), ("a.png", b"a")]);
        assert_eq!(
            compare(&same, &same),
            Diff {
                unchanged: vec!["a.png".into(), "z.png".into()],
                ..Default::default()
            }
        );
    }

    #[test]
    fn parse_verdict_cases() {
        assert_eq!(parse_verdict("BROKEN\nx"), Verdict::Broken("x".into()));
        assert_eq!(parse_verdict("**BROKEN** x"), Verdict::Broken("x".into()));
        assert_eq!(parse_verdict("BROKEN: x"), Verdict::Broken("x".into()));
        assert_eq!(parse_verdict("OK, but small"), Verdict::Ok);
        assert_eq!(parse_verdict("ok"), Verdict::Ok);
        assert_eq!(parse_verdict("Looks fine"), Verdict::Unclear);
        assert_eq!(parse_verdict(""), Verdict::Unclear);
        assert_eq!(parse_verdict("not broken at all"), Verdict::Unclear);
        // Only punctuation is skipped: words in another language are words.
        assert_eq!(parse_verdict("畫面 OK"), Verdict::Unclear);
        // A multi-byte character right after the first letter must not panic.
        assert_eq!(parse_verdict("O中"), Verdict::Unclear);
        assert_eq!(parse_verdict("BROKE中"), Verdict::Unclear);
        assert_eq!(
            parse_verdict("\n\nBROKEN x\ny"),
            Verdict::Broken("x y".into())
        );
        assert_eq!(
            parse_verdict(
                "\n\n# BROKEN: header is cut off\n* overlapping buttons\n-  lost styling"
            ),
            Verdict::Broken("header is cut off overlapping buttons lost styling".into())
        );
        assert_eq!(
            parse_verdict("BROKEN"),
            Verdict::Broken("no reason given".into())
        );
        assert_eq!(
            parse_verdict("BROKEN:\n  "),
            Verdict::Broken("no reason given".into())
        );
    }

    /// A PNG header of 24 bytes: signature, IHDR, width 1200, height 900.
    fn fake_png_header(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v
    }

    #[test]
    fn prompt_has_task_instructions_and_size() {
        let p = judge_prompt("Add a header", &[], &fake_png_header(1200, 900));
        assert!(p.contains("at 1200x900"), "{p}");
        assert!(p.contains("<task>\nAdd a header\n</task>"), "{p}");
        assert!(!p.contains("Later instructions"), "{p}");

        let p = judge_prompt(
            "Add a header",
            &["Keep it blue".to_string(), "No footer".to_string()],
            &[],
        );
        assert!(!p.contains(" at "), "{p}");
        assert!(
            p.contains(
                "<task>\nAdd a header\nLater instructions:\nKeep it blue\nNo footer\n</task>"
            ),
            "{p}"
        );

        assert!(png_size(&fake_png_header(1200, 900)) == Some((1200, 900)));
        assert_eq!(png_size(b""), None);
        assert_eq!(png_size(b"\x89PNG\r\n\x1a\nnotihdr0000000000"), None);
    }

    #[tokio::test]
    async fn capture_empties_the_folder_and_passes_it_in_the_env() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("shots");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("old.png"), b"old").unwrap();
        // Relative to `root`, and only when the project's env arrived.
        std::fs::write(d.path().join("from.txt"), b"new").unwrap();
        let cmd = if cfg!(windows) {
            r#"if "%LB_TEST%"=="ok" copy from.txt "%LLM_BRIDGE_SHOTS%\new.png" >nul"#
        } else {
            r#"test "$LB_TEST" = ok && cp from.txt "$LLM_BRIDGE_SHOTS/new.png""#
        };
        let env = vec![("LB_TEST".to_string(), "ok".to_string())];
        let shots = capture(
            cmd,
            d.path(),
            &dir,
            Duration::from_secs(30),
            &CancellationToken::new(),
            &env,
        )
        .await
        .unwrap();
        assert_eq!(shots.keys().collect::<Vec<_>>(), vec!["new.png"]);
        assert_eq!(shots["new.png"], b"new");
        assert!(!dir.join("old.png").exists(), "the old file survived");
    }

    #[tokio::test]
    async fn capture_reports_failure_and_no_output() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("shots");
        let (bad, quiet) = if cfg!(windows) {
            (r#"echo boom & exit 1"#, r#"echo done"#)
        } else {
            ("echo boom; exit 1", "echo done")
        };
        let cancel = CancellationToken::new();
        let timeout = Duration::from_secs(30);
        let e = capture(bad, d.path(), &dir, timeout, &cancel, &[])
            .await
            .unwrap_err();
        assert!(e.contains("boom"), "{e}");
        let e = capture(quiet, d.path(), &dir, timeout, &cancel, &[])
            .await
            .unwrap_err();
        assert_eq!(e, "the screenshot command produced no PNG files");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let hang = if cfg!(windows) {
            "ping -n 10 127.0.0.1 >nul"
        } else {
            "sleep 10"
        };
        let e = capture(hang, d.path(), &dir, timeout, &cancel, &[])
            .await
            .unwrap_err();
        assert!(e.contains("cancelled"), "{e}");
    }

    #[tokio::test]
    async fn capture_timeout_kills_the_tree() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("shots");
        // A nested shell: killing only the outer shell would leave this one running.
        let cmd = if cfg!(windows) {
            r#"cmd /C "ping -n 3 127.0.0.1 >nul & echo x > after.txt""#
        } else {
            "sh -c 'sleep 2; echo x > after.txt'"
        };
        let e = capture(
            cmd,
            d.path(),
            &dir,
            Duration::from_millis(300),
            &CancellationToken::new(),
            &[],
        )
        .await
        .unwrap_err();
        // The model reads this: it must not be sent looking at the verify command.
        assert!(e.contains("screenshot command timed out"), "{e}");
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert!(
            !d.path().join("after.txt").exists(),
            "grandchild survived the timeout"
        );
    }
}
