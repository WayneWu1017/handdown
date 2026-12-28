//! The delegation guidance section in CLAUDE.md / AGENTS.md, fenced by markers.

pub const START: &str = "<!-- handdown:start -->";
pub const END: &str = "<!-- handdown:end -->";

const INCOMPLETE: &str =
    "found an incomplete handdown section; fix or remove the handdown markers by hand";

/// Instructions that make the cloud agent delegate on its own.
pub fn guidance() -> String {
    [
        "## Local model delegation (handdown)",
        "",
        "This project has the `handdown` MCP server. It hands coding work to a local model so the cloud quota is spent on thinking, not typing.",
        "",
        "- **Delegate proactively** with `delegate_task` whenever you can say what \"done\" looks like and a command can check it. Tests that exercise the behaviour count; a build, type check or lint is enough only when compiling is the whole point. Touching many files or layers is not a reason to keep a task. Do not wait to be asked.",
        "- **Choose by the work, not only its size.** Best: decided behaviour and interfaces, plus much code you have not read or much to write (300+ lines, repetitive tests). Keep what you have already read and can finish in a few steps, or about 40 lines or less: the round trip costs more.",
        "- **One task, not two.** Do not split test from implementation (red, then green) unless you must see the failing state. A large front end can go in layers (data, components, pages), each checked.",
        "- **Works best from a plan.** When an agreed plan or spec exists, delegate by pointing at it: give its path, the verify command and anything it leaves open. Do not reread the files it names before delegating, and do not restate it in the task. Without a plan, a task you still have to explore may cost more to delegate than to do yourself.",
        "- Not sure whether a task is worth delegating? Check the records in `handdown_status`, or `handdown models` for details.",
        "- **Keep for yourself** what no command can judge: finding out what the user wants, design decisions, how a screen compares with a mockup, behaviour across systems that no test here exercises, and the final review.",
        "- **Screens:** when `.handdown.toml` sets `screenshot`, handdown compares screenshots from before and after the task and sends broken layouts back to the local model, so front-end changes are good tasks too. Read any `WARNING` in the report before accepting.",
        "- **Files the local model cannot change:** `.handdown.toml`, `.mcp.json` and `.vscode/` in the project root; `.claude/`, `.codex/`, `.agents/`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md`, `AGENTS.override.md` and `GEMINI.md` in any folder. Edit these yourself and leave them out of the task.",
        "- **Git worktrees:** in a project set up with `init --local`, run `handdown init --from-main` inside every new worktree you create (a git hook has usually done it; running it again is harmless) before you delegate or start a session there, and pass that worktree as `project_root`.",
        "- **Write the task so it needs no questions:** goal, done criteria (with non-ASCII input for text handling), decisions made (errors, names, interfaces, stopgaps for ones a later task changes), what not to touch; known files in `files`. `verify` (required without a default) must check what changes, scripts too; no shell logic in it, use a project script.",
        "- Size each task: pass `reasoning: \"low\"` for small, fully specified changes; keep the default (`medium`) otherwise; use `high` only for tricky logic. Avoid `none`. Leave `max_tool_calls` unset for anything that touches several files: the limit is 160 by default and a task that gets stuck is stopped early. Set 30 for a change in a single file.",
        "- If the result says `status: running`, wait without polling: run `handdown wait <task_id>` as a background command, from the project directory. It prints the final report when the task ends. Delegated several independent tasks? Start them all first, then wait for all of them with one command: `handdown wait <id1> <id2> ...`.",
        "  - Claude Code: Bash tool with `run_in_background: true`; you are notified when it exits.",
        "  - Antigravity: `run_command` with `WaitMsBeforeAsync: 500`, run from the project directory, then end your turn; you are woken when it exits.",
        "  - Codex: `exec_command`, then `write_stdin` with empty `chars` and `yield_time_ms: 300000`; repeat until it exits.",
        "  - Anything else: call `await_task` with the task id.",
        "- A `diff:` section in the report is the whole change of every file except the ones named on the `not in the diff:` line (binary or too large: check those with `git diff --stat` or open them); it is attached when the whole diff is 600 lines and 48000 bytes or less: read it instead of running `git diff`, and do not reopen a file just to see changes already shown there. A `diff omitted:` line, or no section at all, means spot-check the listed files with `git diff` instead of re-reading everything. A passing verify says nothing about what it does not cover, so when the local model also wrote the tests, read them.",
        "- **Review what a passing verify cannot see.** Before you report success, read the parts of the diff that write, delete or query data. Check them against each requirement and against how the existing code does the same thing: transactions, soft-deleted rows, shared write paths, queries the real database can run. The local model rarely finds these on its own.",
        "- **Send fixes back.** When a defect takes more than about 10 lines, or needs reading other files, do not edit it yourself: call `continue_task` with one instruction per defect, naming the file and the behaviour you expect. Fix smaller ones yourself.",
        "- On `gave_up` or `verify_failed`, read the report. If the diff heads the right way, call `continue_task` with the task id (add an `instruction` if it needs steering) instead of starting over: it keeps the files already changed and what the local model already read. It also works for a small follow-up after `success`.",
        "- On `needs_input` the local model has paused with a `question`. Answer with `continue_task`, putting the answer in `instruction`. Answer it yourself when the answer follows from what the user asked, the code or decisions already made; otherwise ask the user first.",
        "- If the change is wrong, call `revert_task`, then fix it yourself or delegate again with a sharper task.",
        "- After reviewing a delegated task, call `report_outcome` with its delivery: independent = passed the needed verification and neither the cloud agent nor the user changed the code; assisted = the local work survived into the final result but was fixed, completed or integrated by someone else; partial = usable code, but still unfinished or not passing; failed = reverted, abandoned or rewritten. Pass `delegate_again` too (would you delegate a similar task again: yes / split = split it smaller first / no) and, unless it was done right the first time, `shortfall_cause` (unclear_task / model_limit / task_too_large / verify_or_env / other).",
    ]
    .join("\n")
}

/// The whole content of `.agents/rules/handdown.md`: an Antigravity rule that is always on.
pub fn antigravity_rule() -> String {
    format!(
        "---
trigger: always_on
description: handdown delegation guidance
---

{}
",
        guidance()
    )
}

/// The file's line ending: CRLF if it has any, else LF.
fn eol_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn section(eol: &str) -> String {
    format!("{START}{eol}{}{eol}{END}", guidance().replace('\n', eol))
}

/// Byte range of the one complete section, `None` when there are no markers.
fn find_section(text: &str) -> Result<Option<(usize, usize)>, String> {
    let starts = text.matches(START).count();
    let ends = text.matches(END).count();
    match (starts, ends) {
        (0, 0) => Ok(None),
        (1, 1) => {
            let s = text.find(START).expect("counted");
            let e = text.find(END).expect("counted");
            if e < s {
                return Err(INCOMPLETE.into());
            }
            Ok(Some((s, e + END.len())))
        }
        _ => Err(INCOMPLETE.into()),
    }
}

/// Insert or refresh the section. Text outside the markers is never changed.
///
/// Appending records whether the file ended with a newline: if it did, the section
/// is `eol + section + eol`; if not, `eol + eol + section` with no trailing newline.
/// `remove_section` reads that back to restore the original bytes.
pub fn upsert_section(existing: Option<&str>) -> Result<String, String> {
    let Some(text) = existing.filter(|t| !t.is_empty()) else {
        return Ok(format!("{}\n", section("\n")));
    };
    let eol = eol_of(text);
    match find_section(text)? {
        Some((s, e)) => Ok(format!("{}{}{}", &text[..s], section(eol), &text[e..])),
        None if text.ends_with('\n') => Ok(format!("{text}{eol}{}{eol}", section(eol))),
        None => Ok(format!("{text}{eol}{eol}{}", section(eol))),
    }
}

/// Remove the section and the separator `upsert_section` added.
/// `None` means nothing is left: delete the file.
pub fn remove_section(existing: &str) -> Result<Option<String>, String> {
    let Some((s, e)) = find_section(existing)? else {
        return Ok(Some(existing.to_string()));
    };
    let eol = eol_of(existing);
    let (before, after) = (&existing[..s], &existing[e..]);
    let result = if after.is_empty() {
        // Appended to a file without a final newline: drop both separators.
        before
            .strip_suffix(&format!("{eol}{eol}"))
            .unwrap_or(before)
            .to_string()
    } else {
        // Drop the newline after the section and the blank line before it.
        let after = after.strip_prefix(eol).unwrap_or(after);
        let before = before.strip_suffix(eol).unwrap_or(before);
        format!("{before}{after}")
    };
    Ok((!result.trim().is_empty()).then_some(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guidance_names_every_file_the_local_model_cannot_change() {
        let text = guidance();
        for name in crate::sandbox::protected_names() {
            assert!(text.contains(name), "{name}");
        }
    }

    #[test]
    fn upsert_creates_new() {
        let out = upsert_section(None).unwrap();
        assert!(out.starts_with(START));
        assert!(out.ends_with(&format!("{END}\n")));
        assert!(out.contains(&guidance()));
    }

    #[test]
    fn upsert_appends_after_existing_text() {
        let out = upsert_section(Some("# Proj\nhello")).unwrap();
        assert!(
            out.starts_with(&format!("# Proj\nhello\n\n{START}")),
            "{out}"
        );
    }

    #[test]
    fn upsert_replaces_existing_section_only() {
        let text = format!("before\n\n{START}\nedited by hand\n{END}\nafter\n");
        let out = upsert_section(Some(&text)).unwrap();
        assert!(out.starts_with(&format!("before\n\n{START}\n")));
        assert!(out.ends_with(&format!("{END}\nafter\n")));
        assert!(!out.contains("edited by hand"));
        assert!(out.contains(&guidance()));
    }

    #[test]
    fn upsert_is_idempotent() {
        for orig in [None, Some("# Proj\nhello\n"), Some("x")] {
            let once = upsert_section(orig).unwrap();
            assert_eq!(upsert_section(Some(&once)).unwrap(), once);
        }
    }

    #[test]
    fn upsert_crlf_file_stays_crlf() {
        let out = upsert_section(Some("# Proj\r\nhello\r\n")).unwrap();
        assert_eq!(
            out.matches('\n').count(),
            out.matches("\r\n").count(),
            "{out:?}"
        );
    }

    #[test]
    fn incomplete_markers_are_error() {
        let text = format!("a\n{START}\nb\n");
        assert!(upsert_section(Some(&text)).is_err());
        assert!(remove_section(&text).is_err());
        let backwards = format!("{END}\nx\n{START}\n");
        assert!(upsert_section(Some(&backwards)).is_err());
        let twice = format!("{START}\n{END}\n{START}\n{END}\n");
        assert!(upsert_section(Some(&twice)).is_err());
    }

    #[test]
    fn upsert_then_remove_restores_bytes() {
        for orig in [
            "# Proj\nhello\n",
            "# Proj\nhello",
            "# Proj\r\nhello\r\n",
            "# Proj\r\nhello",
        ] {
            let added = upsert_section(Some(orig)).unwrap();
            assert_eq!(
                remove_section(&added).unwrap().as_deref(),
                Some(orig),
                "{added:?}"
            );
        }
    }

    #[test]
    fn remove_keeps_text_added_after_section() {
        let added = upsert_section(Some("hello\n")).unwrap();
        let with_more = format!("{added}more\n");
        assert_eq!(
            remove_section(&with_more).unwrap().as_deref(),
            Some("hello\nmore\n")
        );
    }

    #[test]
    fn remove_only_section_is_none() {
        assert_eq!(
            remove_section(&upsert_section(None).unwrap()).unwrap(),
            None
        );
    }

    #[test]
    fn remove_without_markers_is_unchanged() {
        assert_eq!(
            remove_section("plain\n").unwrap().as_deref(),
            Some("plain\n")
        );
    }

    #[test]
    fn guidance_mentions_tools() {
        let g = guidance();
        for word in [
            "delegate_task",
            "await_task",
            "revert_task",
            "git diff",
            "`diff:`",
            "not in the diff:",
            "diff omitted:",
            "600 lines and 48000 bytes or less",
        ] {
            assert!(g.contains(word), "{word}");
        }
    }

    #[test]
    fn guidance_mentions_the_report_outcome_judgements() {
        let g = guidance();
        for word in [
            "shortfall_cause",
            "unclear_task",
            "model_limit",
            "task_too_large",
            "verify_or_env",
            "delegate_again",
            "split = split it smaller first",
            "unless it was done right the first time",
        ] {
            assert!(g.contains(word), "{word}");
        }
    }

    #[test]
    fn guidance_mentions_wait_per_client() {
        let g = guidance();
        for word in [
            "handdown wait <task_id>",
            "run_in_background",
            "WaitMsBeforeAsync",
            "yield_time_ms: 300000",
            "reasoning: \"low\"",
            "max_tool_calls",
            "handdown wait <id1> <id2>",
            "continue_task",
            "Leave `max_tool_calls` unset",
            "Choose by the work, not only its size",
            "One task, not two",
        ] {
            assert!(g.contains(word), "{word}");
        }
    }

    #[test]
    fn guidance_delegates_by_what_a_command_can_check() {
        let g = guidance();
        for word in [
            "a command can check it",
            "Touching many files or layers is not a reason",
            "compiling is the whole point",
            "what no command can judge",
            "needs no questions",
            "`needs_input`",
            "ask the user first",
            "follows from what the user asked",
            "read them",
        ] {
            assert!(g.contains(word), "{word}");
        }
        for gone in ["clear, local", "large cross-cutting changes"] {
            assert!(!g.contains(gone), "{gone}");
        }
    }

    #[test]
    fn guidance_does_not_mention_bypass_sandbox() {
        assert!(!guidance().contains("BypassSandbox"));
    }

    #[test]
    fn antigravity_rule_has_frontmatter_and_guidance() {
        let rule = antigravity_rule();
        assert!(rule.starts_with("---\ntrigger: always_on\n"), "{rule}");
        assert!(rule.contains(&guidance()));
        assert!(rule.ends_with('\n') && !rule.ends_with("\n\n"));
    }
}
