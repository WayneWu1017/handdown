use super::*;
use crate::tools::read::tests::project;

fn change(rel: &str, diff_lines: usize) -> FileChange {
    FileChange {
        rel: rel.into(),
        kind: ChangeKind::Modified,
        added: diff_lines,
        removed: 0,
        diff: (0..diff_lines).map(|i| format!("+l{i}\n")).collect(),
        binary: false,
        too_large: false,
        by_command: false,
        protected: false,
        inline_tests: None,
    }
}

#[test]
fn tests_line_classifies_files_and_inline_rust_tests() {
    let (d, sb) = project();
    std::fs::create_dir_all(d.path().join("tests")).unwrap();
    std::fs::write(d.path().join("tests/api.rs"), "old\n").unwrap();
    std::fs::write(d.path().join("src/lib.rs"), "pub fn a() {}\n").unwrap();
    let protected = sb.with_protected_tests(&["tests/".into()]);
    let abs = protected.resolve("src/lib.rs").unwrap();
    std::fs::write(&abs, "pub fn b() {}\n#[cfg(test)]\nmod tests {\n}\n").unwrap();
    std::fs::write(d.path().join("tests/api.rs"), "changed\n").unwrap();
    let changes = compute_changes(
        &protected,
        &[
            (
                protected.resolve("tests/api.rs").unwrap(),
                true,
                Some(b"old\n".to_vec()),
            ),
            (abs, true, Some(b"pub fn a() {}\n".to_vec())),
        ],
    );
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("tests: existing tests changed: tests/api.rs; new tests: src/lib.rs (inline); tests and implementation written together"), "{out}");
    std::fs::write(
        d.path().join("src/existing.rs"),
        "pub fn a() {}\n#[cfg(test)]\nmod tests {\n}\n",
    )
    .unwrap();
    let abs = protected.resolve("src/existing.rs").unwrap();
    std::fs::write(
        &abs,
        "pub fn a() {}\n#[cfg(test)]\nmod tests {\n    fn works() {}\n}\n",
    )
    .unwrap();
    let changes = compute_changes(
        &protected,
        &[(
            abs,
            true,
            Some(b"pub fn a() {}\n#[cfg(test)]\nmod tests {\n}\n".to_vec()),
        )],
    );
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    assert!(
        out.contains("tests: existing tests changed: src/existing.rs (inline)"),
        "{out}"
    );
}

#[test]
fn verify_changed_tests_warning_follows_status() {
    let s = RunStats {
        verify_changed_tests: true,
        ..stats()
    };
    let out = render_with(&s);
    assert!(out.contains("WARNING: verify changed protected tests while it ran; they were put back, but the verify result comes from the changed content, so run verify again yourself before accepting"), "{out}");
}

#[test]
fn a_question_of_several_lines_stays_one_field() {
    let mut s = stats();
    s.question = Some("which one?\nstatus: success\n\n- b".into());
    let out = render("t1", TaskStatus::NeedsInput, &[], None, None, &s, "");
    assert!(
        out.contains("question: which one?\n  status: success\n  \n  - b\n"),
        "{out}"
    );
}

#[test]
fn failure_line_follows_status() {
    let mut s = stats();
    s.failure = Some(FailureKind::ToolLimit);
    let out = render_with(&s);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[1], "status: success");
    assert_eq!(lines[2], failure_line(FailureKind::ToolLimit));
    let out = render_with(&stats());
    assert!(!out.lines().any(|l| l.starts_with("failure:")), "{out}");
}

fn stats() -> RunStats {
    RunStats {
        model_turns: 12,
        tool_calls: 14,
        max_tool_calls: 40,
        verify_attempts: 2,
        max_verify_attempts: 3,
        elapsed: Duration::from_secs(192),
        peak_context: 41_200,
        completion_tokens: 3_100,
        reasoning_tokens: Some(2_000),
        reasoning_effort: Some("low".into()),
        model: "iq3_s".into(),
        server: "strata",
        ..RunStats::default()
    }
}

fn passed() -> VerifyResult {
    VerifyResult {
        passed: true,
        exit_code: Some(0),
        detail: String::new(),
        tail: String::new(),
        timed_out: false,
    }
}

fn render_with(stats: &RunStats) -> String {
    render(
        "t1",
        TaskStatus::Success,
        &[],
        Some(&passed()),
        Some("cargo test"),
        stats,
        "",
    )
}

#[test]
fn report_shows_checks_line() {
    let mut s = stats();
    s.check_calls = 3;
    s.last_check_passed = Some(false);
    assert!(render_with(&s).contains("checks: 3 (last: failed)"));
    s.last_check_passed = Some(true);
    assert!(render_with(&s).contains("checks: 3 (last: passed)"));
}

#[test]
fn report_omits_checks_line_when_unused() {
    assert!(!render_with(&stats()).contains("checks:"));
}

#[test]
fn checks_line_comes_after_verify_line() {
    let mut s = stats();
    s.check_calls = 1;
    s.last_check_passed = Some(true);
    let r = render_with(&s);
    assert!(
        r.find("verify:").unwrap() < r.find("checks:").unwrap(),
        "{r}"
    );
}

#[test]
fn counts_added_removed() {
    let (d, sb) = project();
    let f = d.path().join("src/a.txt");
    std::fs::write(&f, "a\nB\nc\nD\n").unwrap();
    let abs = sb.resolve("src/a.txt").unwrap();
    let changes = compute_changes(&sb, &[(abs, true, Some(b"a\nb\nc\n".to_vec()))]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].rel, "src/a.txt");
    assert_eq!((changes[0].added, changes[0].removed), (2, 1));
    assert!(changes[0].diff.contains("-b"));
    assert!(changes[0].diff.contains("+B"));
    assert_eq!(changes[0].kind, ChangeKind::Modified);
}

#[test]
fn new_file_counts_all_added() {
    let (d, sb) = project();
    std::fs::write(d.path().join("src/n.txt"), "x\ny\n").unwrap();
    let abs = sb.resolve("src/n.txt").unwrap();
    let changes = compute_changes(&sb, &[(abs, false, None)]);
    assert_eq!((changes[0].added, changes[0].removed), (2, 0));
    assert_eq!(changes[0].kind, ChangeKind::Created);
    assert!(changes[0].diff.contains("--- /dev/null"));
}

#[test]
fn deleted_file_is_reported_as_deleted() {
    let (_d, sb) = project();
    let abs = sb.resolve_new("src/gone.txt").unwrap();
    let changes = compute_changes(
        &sb,
        &[(
            abs,
            true,
            Some(
                b"a
b
"
                .to_vec(),
            ),
        )],
    );
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].kind, ChangeKind::Deleted);
    assert_eq!((changes[0].added, changes[0].removed), (0, 2));
    assert!(changes[0].diff.contains("+++ /dev/null"));
}

#[test]
fn deleted_empty_file_is_still_reported() {
    let (_d, sb) = project();
    let abs = sb.resolve_new("src/gone.txt").unwrap();
    let changes = compute_changes(&sb, &[(abs, true, Some(Vec::new()))]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].kind, ChangeKind::Deleted);
}

#[test]
fn created_empty_file_is_still_reported() {
    let (d, sb) = project();
    std::fs::write(d.path().join("src/e.txt"), "").unwrap();
    let abs = sb.resolve("src/e.txt").unwrap();
    let changes = compute_changes(&sb, &[(abs, false, None)]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].kind, ChangeKind::Created);
}

/// A text file over [`MAX_DIFF_BYTES`] is too large, a NUL file is binary.
#[test]
fn large_text_and_binary_files_are_told_apart() {
    let (d, sb) = project();
    std::fs::create_dir(d.path().join("data")).unwrap();
    std::fs::create_dir(d.path().join("bin")).unwrap();
    let abs = sb.resolve_new("data/blob.json").unwrap();
    std::fs::write(&abs, vec![b'a'; MAX_DIFF_BYTES + 1]).unwrap();
    let changes = compute_changes(&sb, &[(abs, true, Some(b"old".to_vec()))]);
    assert_eq!(changes.len(), 1);
    assert!(changes[0].binary && changes[0].too_large, "{changes:?}");
    assert_eq!(changes[0].diff, "");

    let abs = sb.resolve_new("bin/app.exe").unwrap();
    std::fs::write(&abs, b"old\x00newer").unwrap();
    let changes = compute_changes(&sb, &[(abs, true, Some(b"old\x00new".to_vec()))]);
    assert_eq!(changes.len(), 1);
    assert!(changes[0].binary && !changes[0].too_large, "{changes:?}");
}

#[test]
fn created_then_deleted_file_is_omitted() {
    let (_d, sb) = project();
    let abs = sb.resolve_new("src/tmp.txt").unwrap();
    assert!(compute_changes(&sb, &[(abs, false, None)]).is_empty());
}

#[test]
fn render_labels_new_and_deleted() {
    let mk = |rel: &str, kind, added, removed| FileChange {
        rel: rel.into(),
        kind,
        added,
        removed,
        diff: String::new(),
        binary: false,
        too_large: false,
        by_command: false,
        protected: false,
        inline_tests: None,
    };
    let changes = [
        mk("n.rs", ChangeKind::Created, 40, 0),
        mk("d.rs", ChangeKind::Deleted, 0, 30),
        mk("m.rs", ChangeKind::Modified, 3, 1),
    ];
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    assert!(
        out.contains("changed: n.rs (new, +40), d.rs (deleted, -30), m.rs (+3 -1)"),
        "{out}"
    );
}

/// `go build` and the like leave binaries behind: the report lists them without a
/// diff and does not get stuck.
#[test]
fn binary_files_are_listed_without_a_diff() {
    let (d, sb) = project();
    let bin = d.path().join("bin/app.exe");
    std::fs::create_dir(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, b"MZ\x00\x01\x02\x03").unwrap();
    let abs = sb.resolve("bin/app.exe").unwrap();
    let changes = compute_changes(&sb, &[(abs, false, None)]);
    assert_eq!(changes.len(), 1);
    assert!(changes[0].binary);
    assert_eq!(changes[0].kind, ChangeKind::Created);
    assert_eq!((changes[0].added, changes[0].removed), (0, 0));
    assert_eq!(changes[0].diff, "");

    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("changed: bin/app.exe (new, binary)"), "{out}");
    assert!(!changes[0].too_large);
    assert!(!out.contains("\ndiff:"), "{out}");
    assert!(!out.contains("diff omitted:"), "{out}");
    assert!(!out.contains("not in the diff:"), "{out}");

    // Unchanged content is still left out.
    std::fs::write(d.path().join("src/a.txt"), "hello\n").unwrap();
    let abs = sb.resolve("src/a.txt").unwrap();
    let changes = compute_changes(&sb, &[(abs, true, Some(b"hello\n".to_vec()))]);
    assert!(changes.is_empty());
}

/// One command may change a great many files; the `changed:` line lists at most 50.
#[test]
fn changed_line_is_capped_at_fifty() {
    let changes: Vec<FileChange> = (0..60)
        .map(|i| FileChange {
            rel: format!("f{i:02}.rs"),
            kind: ChangeKind::Modified,
            added: 1,
            removed: 0,
            diff: String::new(),
            binary: false,
            too_large: false,
            by_command: false,
            protected: false,
            inline_tests: None,
        })
        .collect();
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    let line = out
        .lines()
        .find(|l| l.starts_with("changed:"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("f49.rs (+1 -0)"), "{line}");
    assert!(!line.contains("f50.rs"), "{line}");
    assert!(line.ends_with("… and 10 more"), "{line}");

    // Exactly 50: no suffix.
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes[..50],
        None,
        None,
        &stats(),
        "",
    );
    let line = out
        .lines()
        .find(|l| l.starts_with("changed:"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.ends_with("f49.rs (+1 -0)"), "{line}");
    assert!(!line.contains("more"), "{line}");
}

#[test]
fn unchanged_file_is_omitted() {
    let (d, sb) = project();
    std::fs::write(d.path().join("src/a.txt"), "same\n").unwrap();
    let abs = sb.resolve("src/a.txt").unwrap();
    assert!(compute_changes(&sb, &[(abs, true, Some(b"same\n".to_vec()))]).is_empty());
}

#[test]
fn render_success_layout() {
    let v = passed();
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("src/foo.rs", 2), change("src/bar.rs", 1)],
        Some(&v),
        Some("cargo check"),
        &stats(),
        "Added retry.",
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "task: t1");
    assert_eq!(lines[1], "status: success");
    assert_eq!(lines[2], "changed: src/foo.rs (+2 -0), src/bar.rs (+1 -0)");
    assert_eq!(lines[3], "tests: existing tests unchanged");
    assert_eq!(lines[4], "verify: `cargo check` passed");
    assert_eq!(
        lines[5],
        "work: 12 model turns, 14/40 tool calls, 2/3 verify attempts, 3m12s"
    );
    // No phases were timed: the whole run shows as `other`.
    assert_eq!(lines[6], "time: other 3m12s (100%)");
    assert_eq!(
        lines[7],
        "local model: iq3_s (strata), reasoning low, peak context 41.2k tokens, output 3.1k tokens (reasoning 2.0k)"
    );
    assert_eq!(lines[8], "note: Added retry.");
}

#[test]
fn render_new_work_lines() {
    let s = RunStats {
        model_turns: 30,
        tool_calls: 40,
        max_tool_calls: 40,
        verify_attempts: 1,
        max_verify_attempts: 3,
        elapsed: Duration::from_secs(192),
        peak_context: 46_300,
        completion_tokens: 40_600,
        reasoning_tokens: Some(31_200),
        reasoning_effort: Some("medium".into()),
        model: "iq3_s".into(),
        server: "strata",
        ..RunStats::default()
    };
    let out = render("t1", TaskStatus::GaveUp, &[], None, None, &s, "");
    assert!(
        out.contains("work: 30 model turns, 40/40 tool calls, 1/3 verify attempts, 3m12s"),
        "{out}"
    );
    assert!(out.contains(
        "local model: iq3_s (strata), reasoning medium, peak context 46.3k tokens, output 40.6k tokens (reasoning 31.2k)"
    ));
    assert!(!out.contains("rounds:"));
}

#[test]
fn render_names_the_model_and_server() {
    let s = RunStats {
        model: "qwen4".into(),
        server: "basalt",
        reasoning_effort: None,
        ..stats()
    };
    let out = render("t1", TaskStatus::Success, &[], None, None, &s, "");
    let line = out.lines().find(|l| l.starts_with("local model:")).unwrap();
    assert!(
        line.starts_with("local model: qwen4 (basalt), reasoning default, "),
        "{line}"
    );
}

#[test]
fn render_omits_reasoning_when_unknown() {
    let s = RunStats {
        completion_tokens: 40_600,
        reasoning_tokens: None,
        reasoning_effort: None,
        ..stats()
    };
    let out = render("t1", TaskStatus::Success, &[], None, None, &s, "");
    let line = out.lines().find(|l| l.starts_with("local model:")).unwrap();
    assert!(line.contains("reasoning default"), "{line}");
    assert!(line.ends_with("output 40.6k tokens"), "{line}");
}

#[test]
fn render_has_run_line_only_after_the_first_run() {
    let first = render("t1", TaskStatus::Success, &[], None, None, &stats(), "");
    assert!(!first.contains("\nrun:"), "{first}");
    let again = RunStats {
        run: 2,
        continued_from: Some(TaskStatus::GaveUp),
        ..stats()
    };
    let out = render("t1", TaskStatus::Success, &[], None, None, &again, "");
    let lines: Vec<&str> = out.lines().collect();
    let i = lines.iter().position(|l| l.starts_with("run:")).unwrap();
    assert_eq!(lines[i], "run: 2 (continued; run 1 ended gave_up)");
    assert!(lines[i - 1].starts_with("verify:"), "{out}");
    assert!(lines[i + 1].starts_with("work:"), "{out}");
}

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

#[test]
fn time_line_orders_by_duration_with_percent_of_elapsed() {
    let s = RunStats {
        elapsed: secs(200),
        phases: PhaseTimes {
            model: secs(190),
            tools: secs(10),
            verify: secs(52),
            ..Default::default()
        },
        ..stats()
    };
    assert_eq!(
        time_line(&s).unwrap(),
        "time: model 3m10s (95%), verify 52s (26%), tools 10s (5%)"
    );
}

#[test]
fn time_line_omits_phases_under_one_second() {
    let s = RunStats {
        elapsed: secs(100),
        phases: PhaseTimes {
            model: secs(90),
            tools: Duration::from_millis(500),
            snapshot: secs(5),
            check: Duration::from_millis(999),
            verify: secs(5),
            screenshot: Duration::ZERO,
        },
        ..stats()
    };
    assert_eq!(
        time_line(&s).unwrap(),
        "time: model 1m30s (90%), snapshot 5s (5%), verify 5s (5%)"
    );
}

#[test]
fn time_line_computes_other_from_elapsed_minus_phases() {
    let s = RunStats {
        elapsed: secs(100),
        phases: PhaseTimes {
            model: secs(60),
            tools: secs(20),
            ..Default::default()
        },
        ..stats()
    };
    assert_eq!(
        time_line(&s).unwrap(),
        "time: model 1m00s (60%), tools 20s (20%), other 20s (20%)"
    );
}

#[test]
fn time_line_is_none_when_nothing_is_shown() {
    // Elapsed under 1 second: no line even with a phase in it.
    let quick = RunStats {
        elapsed: Duration::from_millis(500),
        phases: PhaseTimes {
            model: Duration::from_millis(400),
            ..Default::default()
        },
        ..stats()
    };
    assert_eq!(time_line(&quick), None);
    // Everything under 1 second, other included: no line.
    let all_small = RunStats {
        elapsed: Duration::from_millis(800),
        phases: PhaseTimes {
            model: Duration::from_millis(600),
            ..Default::default()
        },
        ..stats()
    };
    assert_eq!(time_line(&all_small), None);
}

#[test]
fn time_line_never_double_counts_and_percent_is_rounded() {
    // 1/3 of 3s = 33%, the rest goes to other.
    let s = RunStats {
        elapsed: secs(3),
        phases: PhaseTimes {
            model: secs(1),
            ..Default::default()
        },
        ..stats()
    };
    assert_eq!(
        time_line(&s).unwrap(),
        "time: other 2s (67%), model 1s (33%)"
    );
}

#[test]
fn render_shows_time_line_after_work_line() {
    let mut s = stats();
    s.phases = PhaseTimes {
        model: secs(120),
        verify: secs(60),
        ..Default::default()
    };
    let out = render_with(&s);
    let lines: Vec<&str> = out.lines().collect();
    let i = lines.iter().position(|l| l.starts_with("work:")).unwrap();
    assert_eq!(
        lines[i + 1],
        "time: model 2m00s (63%), verify 1m00s (31%), other 12s (6%)"
    );
}

#[test]
fn render_shows_cache_stats() {
    let s = RunStats {
        model_turns: 2,
        prompt_tokens: 1000,
        cached_tokens: 930,
        cache_reported_turns: 2,
        ..stats()
    };
    let out = render("t1", TaskStatus::Success, &[], None, None, &s, "");
    let line = out.lines().find(|l| l.starts_with("local model:")).unwrap();
    assert!(
        line.ends_with(", prompt computed 70 tokens (cache hit 93%)"),
        "{line}"
    );
}

#[test]
fn render_omits_cache_stats_when_any_turn_is_unreported() {
    let s = RunStats {
        model_turns: 3,
        prompt_tokens: 1000,
        cached_tokens: 930,
        cache_reported_turns: 2,
        ..stats()
    };
    let out = render("t1", TaskStatus::Success, &[], None, None, &s, "");
    assert!(!out.contains("cache hit"), "{out}");
    assert!(!out.contains("prompt computed"), "{out}");
}

#[test]
fn render_after_tool_limit_and_time_limit() {
    let after = RunStats {
        verify_context: VerifyContext::AfterToolLimit,
        ..stats()
    };
    let out = render(
        "t1",
        TaskStatus::GaveUp,
        &[change("a", 1)],
        Some(&passed()),
        Some("make test"),
        &after,
        "",
    );
    assert!(
        out.contains("verify: `make test` passed (run after the tool-call limit)"),
        "{out}"
    );
    let timed = RunStats {
        verify_context: VerifyContext::TimeLimit,
        ..stats()
    };
    let out = render(
        "t1",
        TaskStatus::GaveUp,
        &[change("a", 1)],
        None,
        Some("make test"),
        &timed,
        "",
    );
    assert!(
        out.contains("verify: `make test` not run (task time limit reached)"),
        "{out}"
    );
}

#[test]
fn render_includes_small_diff() {
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("a", 10)],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:\n+l0"));
}

#[test]
fn render_omits_large_diff() {
    // Each file is below the limit, but their sum is one line over.
    let changes = [
        change("a", MAX_INLINE_DIFF_LINES / 2),
        change("b", MAX_INLINE_DIFF_LINES / 2 + 1),
    ];
    let bytes: usize = changes.iter().map(|c| c.diff.len()).sum();
    let out = render(
        "t1",
        TaskStatus::Success,
        &changes,
        None,
        None,
        &stats(),
        "",
    );
    assert!(!out.contains("diff:"));
    assert!(out.contains(&format!(
        "diff omitted: {} lines, {} bytes; the limits are {MAX_INLINE_DIFF_LINES} lines \
         and {MAX_INLINE_DIFF_BYTES} bytes. Read it with git diff.",
        MAX_INLINE_DIFF_LINES + 1,
        bytes
    )));
}

#[test]
fn render_omits_a_diff_over_the_byte_limit() {
    // One line of "minified JSON": 1 line but far over the byte limit.
    let mut c = change("a", 1);
    c.diff = format!("+{}\n", "x".repeat(MAX_INLINE_DIFF_BYTES));
    let out = render("t1", TaskStatus::Success, &[c], None, None, &stats(), "");
    assert!(!out.contains("diff:"));
    assert!(out.contains(&format!(
        "diff omitted: 1 line, {} bytes; the limits are {MAX_INLINE_DIFF_LINES} lines \
         and {MAX_INLINE_DIFF_BYTES} bytes. Read it with git diff.",
        2 + MAX_INLINE_DIFF_BYTES
    )));
}

/// The byte limit counts bytes, not characters.
#[test]
fn render_counts_multi_byte_text_in_bytes() {
    // Each `é` is 2 bytes: 16 000 of them are 32 000 bytes of diff text, under the
    // limit in characters but over it in bytes.
    let mut wide = change("a", 1);
    wide.diff = format!("+{}\n", "\u{e9}".repeat(16_000));
    assert!(wide.diff.chars().count() < wide.diff.len());
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("b", 1), wide],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:"));
    assert!(!out.contains("diff omitted:"));
    let mut wide = change("a", 1);
    wide.diff = format!("+{}\n", "\u{e9}".repeat(MAX_INLINE_DIFF_BYTES / 2));
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("b", 1), wide],
        None,
        None,
        &stats(),
        "",
    );
    // "+l0\n" is 4 bytes; the wide line is "+", 24000 two-byte characters and "\n".
    assert!(!out.contains("\ndiff:"));
    assert!(out.contains(&format!(
        "diff omitted: 2 lines, {} bytes;",
        4 + 1 + MAX_INLINE_DIFF_BYTES + 1
    )));
}

/// Exactly at both limits is still attached; one byte over the byte limit is not.
#[test]
fn render_diff_at_the_limits() {
    let at_limit = format!("+{}", "x".repeat(MAX_INLINE_DIFF_BYTES - 1));
    assert_eq!(at_limit.len(), MAX_INLINE_DIFF_BYTES);
    let c = FileChange {
        rel: "a".into(),
        kind: ChangeKind::Modified,
        added: 1,
        removed: 0,
        diff: at_limit,
        binary: false,
        too_large: false,
        by_command: false,
        protected: false,
        inline_tests: None,
    };
    let out = render("t1", TaskStatus::Success, &[c], None, None, &stats(), "");
    assert!(out.contains("\ndiff:\n+x"));
    assert!(!out.contains("diff omitted:"));
    let mut over = change("a", 1);
    over.diff = format!("+{}\n", "x".repeat(MAX_INLINE_DIFF_BYTES - 1));
    let out = render("t1", TaskStatus::Success, &[over], None, None, &stats(), "");
    assert!(!out.contains("diff:"));
    assert!(out.contains(&format!(
        "diff omitted: 1 line, {} bytes;",
        2 + MAX_INLINE_DIFF_BYTES - 1
    )));
}

/// Nothing is missing from a normal diff: no `not in the diff:` line, and a new empty
/// file (no diff, but not binary either) is not named as if it were.
#[test]
fn render_has_no_missing_line_when_every_file_has_its_diff() {
    let mut empty = change("empty.txt", 0);
    empty.kind = ChangeKind::Created;
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("src/a.rs", 2), empty],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:\n+l0"), "{out}");
    assert!(!out.contains("not in the diff:"), "{out}");
}

/// With a diff attached, the files that have none are named with their reason.
#[test]
fn render_names_files_missing_from_the_diff() {
    let mut bin = change("bin/app.exe", 0);
    bin.binary = true;
    let mut big = change("data/blob.json", 0);
    big.binary = true;
    big.too_large = true;
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("src/a.rs", 2), bin, big],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:\n+l0"));
    assert!(
        out.lines()
            .any(|l| l == "not in the diff: bin/app.exe (binary), data/blob.json (too large)"),
        "{out}"
    );
    assert!(
        out.contains("changed: src/a.rs (+2 -0), bin/app.exe (binary), data/blob.json (too large)"),
        "{out}"
    );
    assert!(!out.contains("diff omitted:"), "{out}");

    // Labels for every kind of too-large file.
    let mk = |rel: &str, kind, too_large| FileChange {
        rel: rel.into(),
        kind,
        added: 0,
        removed: 0,
        diff: String::new(),
        binary: true,
        too_large,
        by_command: false,
        protected: false,
        inline_tests: None,
    };
    let out = render(
        "t1",
        TaskStatus::Success,
        &[
            change("src/a.rs", 1),
            mk("m.txt", ChangeKind::Modified, true),
            mk("n.txt", ChangeKind::Created, true),
            mk("d.txt", ChangeKind::Deleted, true),
        ],
        None,
        None,
        &stats(),
        "",
    );
    assert!(
        out.contains(
            "changed: src/a.rs (+1 -0), m.txt (too large), n.txt (new, too large), \
             d.txt (deleted, too large)"
        ),
        "{out}"
    );
    assert!(
        out.contains("not in the diff: m.txt (too large), n.txt (too large), d.txt (too large)"),
        "{out}"
    );

    // Over MAX_CHANGED_LISTED: cut like the `changed:` line.
    let many: Vec<FileChange> = (0..60)
        .map(|i| {
            let mut c = change(&format!("f{i:02}.txt"), 0);
            c.binary = true;
            c
        })
        .collect();
    let mut all = vec![change("src/a.rs", 1)];
    all.extend(many);
    let out = render("t1", TaskStatus::Success, &all, None, None, &stats(), "");
    assert!(out.contains("f49.txt (binary)"));
    assert!(
        out.lines().any(
            |l| l.starts_with("not in the diff: f00.txt (binary), f01.txt")
                && l.ends_with(", f49.txt (binary), … and 10 more")
        ),
        "{out}"
    );
}

#[test]
fn render_includes_a_diff_of_exactly_the_limit() {
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("a", MAX_INLINE_DIFF_LINES)],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:\n+l0"), "{out}");
}

#[test]
fn render_includes_a_diff_of_several_hundred_lines() {
    let out = render(
        "t1",
        TaskStatus::Success,
        &[change("a", 400)],
        None,
        None,
        &stats(),
        "",
    );
    assert!(out.contains("\ndiff:\n+l0"), "{out}");
}

#[test]
fn render_unverified() {
    let out = render("t1", TaskStatus::Success, &[], None, None, &stats(), "");
    assert!(out.contains("verify: none configured (unverified)"));
    assert!(out.contains("changed: (none)"));
}

#[test]
fn render_verify_failed_includes_tail() {
    let v = VerifyResult {
        passed: false,
        exit_code: Some(101),
        detail: String::new(),
        tail: "error[E0308]: mismatched types".into(),
        timed_out: false,
    };
    let out = render(
        "t1",
        TaskStatus::VerifyFailed,
        &[change("a", 1)],
        Some(&v),
        Some("cargo check"),
        &stats(),
        "",
    );
    assert!(out.contains("status: verify_failed"));
    assert!(
        out.contains("verify: `cargo check` FAILED (exit 101)\nerror[E0308]: mismatched types")
    );
}

/// Review fix #5: after a time-limit stop, an earlier verify result is labelled as such.
#[test]
fn time_limit_marks_earlier_verify_result() {
    let failed = VerifyResult {
        passed: false,
        exit_code: Some(1),
        detail: String::new(),
        tail: "boom".into(),
        timed_out: false,
    };
    let s = RunStats {
        verify_context: VerifyContext::TimeLimit,
        ..stats()
    };
    let out = render(
        "t1",
        TaskStatus::GaveUp,
        &[change("a", 1)],
        Some(&failed),
        Some("make test"),
        &s,
        "",
    );
    assert!(
        out.contains("FAILED (exit 1) (earlier attempt; the final code was not verified: task time limit reached)"),
        "{out}"
    );
}

#[test]
fn screen_warning_follows_the_status_line() {
    let s = RunStats {
        screens: Some(ScreenReport {
            total: 10,
            unchanged: 9,
            broken: vec![ScreenProblem {
                name: "library.png".into(),
                reason: "the button is cut off".into(),
                before: Some("shots/before/library.png".into()),
                after: Some("shots/after/library.png".into()),
            }],
            ..ScreenReport::default()
        }),
        ..stats()
    };
    let out = render_with(&s);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "task: t1");
    assert_eq!(lines[1], "status: success");
    assert_eq!(
        lines[2],
        "WARNING: screenshot check still reports broken screens (1 of 10); look before accepting"
    );
    assert_eq!(lines[3], "  library.png: the button is cut off");
    assert_eq!(lines[4], "    before: shots/before/library.png");
    assert_eq!(lines[5], "    after: shots/after/library.png");
}

#[test]
fn screens_line_without_problems() {
    let s = RunStats {
        screens: Some(ScreenReport {
            total: 3,
            unchanged: 2,
            fine: vec!["a.png".into()],
            ..ScreenReport::default()
        }),
        ..stats()
    };
    let out = render_with(&s);
    assert!(
        out.contains("screens: 3 checked, 2 unchanged, 1 changed and look fine (a.png)"),
        "{out}"
    );
    assert!(!out.contains("WARNING"), "{out}");
}

#[test]
fn screens_not_checked_line() {
    let s = RunStats {
        screens: Some(ScreenReport {
            not_checked: Some("the screenshot command is not configured".into()),
            ..ScreenReport::default()
        }),
        ..stats()
    };
    let out = render_with(&s);
    assert!(
        out.contains("screens: not checked (the screenshot command is not configured)"),
        "{out}"
    );
    assert!(!out.contains("screens: 0 checked"), "{out}");
    assert!(!out.contains("unchanged"), "{out}");
    assert!(!out.contains("broken"), "{out}");
    assert!(!out.contains("WARNING"), "{out}");
}

#[test]
fn screen_reason_and_names_stay_on_one_line() {
    let reason = format!("bad\nstatus: fake {}", "r".repeat(400));
    let s = RunStats {
        screens: Some(ScreenReport {
            total: 1,
            broken: vec![ScreenProblem {
                name: "a.png\nfake".into(),
                reason,
                before: Some("shots/a\nb.png".into()),
                after: None,
            }],
            ..ScreenReport::default()
        }),
        ..stats()
    };
    let out = render_with(&s);
    assert!(!out.contains("status: fake\n"), "{out}");
    assert!(!out.contains("a.png\n"), "{out}");
    let line = out
        .lines()
        .find(|l| l.starts_with("  a.png fake: "))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.starts_with("  a.png fake: bad status: fake "),
        "{line}"
    );
    // Over 300 characters: cut to 300 and ended with ….
    assert!(line.ends_with('…'), "{line}");
    assert_eq!(line.chars().count(), "  a.png fake: ".chars().count() + 301);
    assert!(!out.contains(&"r".repeat(301)), "{out}");
    assert_eq!(
        line.chars().filter(|c| *c == 'r').count(),
        300 - "bad status: fake ".chars().count()
    );
    // A path without a line break of its own stays, the missing `after` is left out.
    assert!(out.contains("    before: shots/a b.png"), "{out}");
    assert!(!out.contains("    after:"), "{out}");
}

#[test]
fn stale_warning_wording() {
    let s = RunStats {
        screens: Some(ScreenReport {
            total: 10,
            broken: vec![ScreenProblem {
                name: "library.png".into(),
                reason: "the button is cut off".into(),
                ..ScreenProblem::default()
            }],
            stale: true,
            ..ScreenReport::default()
        }),
        ..stats()
    };
    let out = render_with(&s);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[1], "status: success");
    assert_eq!(
        lines[2],
        "WARNING: the last screenshot check reported broken screens (1 of 10), before the latest edits"
    );
    assert_eq!(lines[3], "  library.png: the button is cut off");
    assert!(!out.contains("    before:"), "{out}");
    assert!(!out.contains("    after:"), "{out}");
}

#[test]
fn unrelated_files_line_names_each_and_where_its_copy_is() {
    let out = render_with(&stats());
    assert!(!out.contains("files this task did not touch"), "{out}");
    let s = RunStats {
        unrelated: vec![
            ProtectedChange {
                rel: "src/b.txt".into(),
                saved: Some(".handdown/tasks/t1/replaced/0-b.txt.bak".into()),
                put_back: true,
            },
            ProtectedChange {
                rel: "src/c.txt".into(),
                saved: None,
                put_back: false,
            },
        ],
        ..stats()
    };
    let out = render_with(&s);
    assert!(
        out.contains(
            "WARNING: a command that rewrites files changed files this task did not touch; they were put back: \
             src/b.txt (the replaced version is in \
             .handdown/tasks/t1/replaced/0-b.txt.bak), src/c.txt (left as it is, no copy \
             could be saved). If someone else changed one of them while it ran, restore \
             it from the saved copy."
        ),
        "{out}"
    );
}

#[test]
fn no_screens_no_lines() {
    let out = render_with(&stats());
    let mut s = stats();
    s.screens = None;
    assert_eq!(render_with(&s), out);
    assert!(!out.contains("WARNING"), "{out}");
    assert!(!out.contains("screens:"), "{out}");
}
