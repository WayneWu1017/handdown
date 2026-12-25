//! What the records in `<data>/stats.jsonl` add up to, and how that is printed. Pure
//! functions: they read no file and never look at the clock; the caller decides the window
//! and the project filter.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::report::format_duration;
use crate::stats::{FailureKind, PhasesMs, RunRecord};
use crate::store::TaskStatus;

/// What every counted run adds up to, one entry per task `id`.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub tasks: usize,
    pub runs: usize,
    pub succeeded: usize,
    /// Of the succeeded ones: those whose last run never ran verify.
    pub unverified: usize,
    pub needs_input: usize,
    /// Tasks with more than one run.
    pub continued: usize,
    pub failures: BTreeMap<FailureKind, usize>,
    /// Total time per task (all its runs), nearest rank.
    pub median_secs: u64,
    pub p90_secs: u64,
    pub elapsed_ms: u64,
    pub phases_ms: PhasesMs,
    /// Cached prompt tokens as a share of prompt tokens, over the counted runs that said
    /// how much was cached; None when none did.
    pub cache_hit_percent: Option<u64>,
    pub skipped_lines: usize,
    /// Check commands that really ran over the counted runs, only over the runs that
    /// recorded it; None when no counted run did.
    pub check_runs: Option<u32>,
    /// Of those, the ones on unchanged files, over the same runs.
    pub check_repeats: Option<u32>,
    /// Verifies over the counted runs that recorded it; None when no counted run did.
    pub verify_runs: Option<u32>,
    /// Of those, the ones on unchanged files, over the same runs.
    pub verify_repeats: Option<u32>,
}

/// The whole summary as text, ending with a newline. `window` is the `--last` text (`30d`).
/// Lines of zero (`waiting`, `continued`, `skipped`, `, N of them unverified`) and the
/// `failures:` line are left out when there is nothing to show.
pub fn render_text(s: &Summary, window: Option<&str>) -> String {
    let mut lines = vec![format!(
        "handdown stats: {}, {}{}",
        count(s.tasks, "task"),
        count(s.runs, "run"),
        window.map_or(String::new(), |w| format!(" (last {w})"))
    )];

    // Success over the tasks that were not waiting for an answer; `-` when there are none.
    let done = s.tasks - s.needs_input;
    let mut success = if done == 0 {
        "success: -".to_string()
    } else {
        format!("success: {}/{}", s.succeeded, done)
    };
    if done > 0 {
        success.push_str(&format!(
            " ({}%)",
            ((s.succeeded as f64 / done as f64) * 100.0).round()
        ));
    }
    if s.unverified > 0 {
        success.push_str(&format!(", {} of them unverified", s.unverified));
    }
    lines.push(success);

    if s.needs_input > 0 {
        lines.push(format!("waiting for an answer: {}", s.needs_input));
    }
    if s.continued > 0 {
        lines.push(format!("continued: {}", count(s.continued, "task")));
    }
    if !s.failures.is_empty() {
        // Most first; ties by name.
        let mut failures: Vec<(&FailureKind, &usize)> = s.failures.iter().collect();
        failures.sort_by_key(|(kind, n)| (std::cmp::Reverse(*n), kind.as_str()));
        let parts = failures
            .iter()
            .map(|(kind, n)| format!("{} {n}", kind.as_str()))
            .collect::<Vec<_>>();
        lines.push(format!("failures: {}", parts.join(", ")));
    }
    lines.push(format!(
        "time per task: median {}, p90 {}",
        format_duration(Duration::from_secs(s.median_secs)),
        format_duration(Duration::from_secs(s.p90_secs))
    ));

    // Only phases whose rounded share is at least 1%, most first; `other` is the remainder
    // and is always listed last.
    let sum = phases_total(&s.phases_ms);
    let other = s.elapsed_ms.saturating_sub(sum);
    let mut phases: Vec<(&str, u64)> = vec![
        ("model", s.phases_ms.model),
        ("tools", s.phases_ms.tools),
        ("snapshot", s.phases_ms.snapshot),
        ("checks", s.phases_ms.check),
        ("verify", s.phases_ms.verify),
        ("screenshots", s.phases_ms.screenshot),
    ];
    phases.sort_by_key(|&(_, ms)| std::cmp::Reverse(ms));
    if percent(other, s.elapsed_ms) >= 1 {
        phases.push(("other", other));
    }
    let shown = phases
        .iter()
        .filter(|(_, ms)| percent(*ms, s.elapsed_ms) >= 1)
        .map(|(name, ms)| format!("{name} {}%", percent(*ms, s.elapsed_ms)))
        .collect::<Vec<_>>()
        .join(", ");
    if !shown.is_empty() {
        lines.push(format!("time: {shown}"));
    }

    if let Some(hit) = s.cache_hit_percent {
        lines.push(format!("prompt cache hit: {hit}%"));
    }
    // A check or verify that ran again while the task's files still held what they held
    // before the previous one ran: repeats / runs. A part with 0 runs is left out.
    let repeats = |name: &str, runs: Option<u32>, repeats: Option<u32>| {
        let (runs, repeats) = (runs?, repeats?);
        if runs == 0 {
            return None;
        }
        Some(format!(
            "{name} {repeats}/{runs} ({}%)",
            percent(repeats as u64, runs as u64)
        ))
    };
    let repeated = [
        repeats("check", s.check_runs, s.check_repeats),
        repeats("verify", s.verify_runs, s.verify_repeats),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if !repeated.is_empty() {
        lines.push(format!(
            "repeated on unchanged files: {}",
            repeated.join(", ")
        ));
    }
    if s.skipped_lines > 0 {
        lines.push(format!(
            "skipped {}",
            count(s.skipped_lines, "unreadable line")
        ));
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// `1 task`, `2 tasks`.
fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

fn percent(ms: u64, total_ms: u64) -> u64 {
    if total_ms == 0 {
        return 0;
    }
    ((ms as f64 / total_ms as f64) * 100.0).round() as u64
}

/// The text of `--last` (`30d`, `12h`) as seconds.
pub fn parse_last(text: &str) -> Result<u64, String> {
    // The last character is the unit; the rest is the number.
    let split = text
        .char_indices()
        .nth(text.chars().count().saturating_sub(1))
        .map(|(i, _)| i)
        .unwrap_or(text.len());
    let (num, unit) = text.split_at(split);
    let n: u64 = num.parse().map_err(|_| bad(text))?;
    let secs = match unit {
        "d" => n.checked_mul(86_400),
        "h" => n.checked_mul(3_600),
        _ => None,
    }
    .filter(|s| *s > 0)
    .ok_or_else(|| bad(text))?;
    Ok(secs)
}

fn bad(text: &str) -> String {
    format!("'{text}' is not a time window; use e.g. 30d or 12h")
}

/// One task's counted runs.
struct Task {
    project: PathBuf,
    last_ended_at: u64,
    last: RunRecord,
    runs: usize,
    elapsed_ms: u64,
    phases_ms: PhasesMs,
    prompt_tokens: u64,
    cached_tokens: u64,
    /// Check runs, check repeats, verify runs and verify repeats, summed over the runs of
    /// the task that recorded them; the two sides of each rate come from the same runs.
    check_runs: u32,
    check_repeats: u32,
    verify_runs: u32,
    verify_repeats: u32,
}

/// Merge `records` by task id; keep the tasks whose last counted run ended at or after
/// `since` (all of their counted runs then count), and whose project is `project` or lies
/// under it.
pub fn summarize(
    records: &[RunRecord],
    since: Option<u64>,
    project: Option<&Path>,
    skipped: usize,
) -> Summary {
    let mut tasks: BTreeMap<&str, Task> = BTreeMap::new();
    for r in records {
        let e = tasks.entry(r.id.as_str()).or_insert_with(|| Task {
            project: r.project.clone(),
            last_ended_at: 0,
            last: r.clone(),
            runs: 0,
            elapsed_ms: 0,
            phases_ms: PhasesMs::default(),
            prompt_tokens: 0,
            cached_tokens: 0,
            check_runs: 0,
            check_repeats: 0,
            verify_runs: 0,
            verify_repeats: 0,
        });
        // The later record of a run wins; of two records of one run, the later ended one.
        if r.run > e.last.run || (r.run == e.last.run && r.ended_at >= e.last.ended_at) {
            e.last = r.clone();
        }
        e.last_ended_at = e.last_ended_at.max(r.ended_at);
        e.runs += 1;
        e.elapsed_ms += r.elapsed_ms;
        add_phases(&mut e.phases_ms, &r.phases_ms);
        // Both sides of the hit rate come from the same runs.
        if let Some(cached) = r.cached_tokens {
            e.prompt_tokens += r.prompt_tokens;
            e.cached_tokens += cached;
        }
        // Same for the repeat rates: a run counts on both sides only when it has them.
        if let (Some(check_runs), Some(check_repeats)) = (r.check_runs, r.check_repeats) {
            e.check_runs += check_runs;
            e.check_repeats += check_repeats;
        }
        if let Some(verify_repeats) = r.verify_repeats {
            e.verify_repeats += verify_repeats;
            e.verify_runs += r.verify_attempts;
        }
    }

    let mut s = Summary {
        tasks: 0,
        runs: 0,
        succeeded: 0,
        unverified: 0,
        needs_input: 0,
        continued: 0,
        failures: BTreeMap::new(),
        median_secs: 0,
        p90_secs: 0,
        elapsed_ms: 0,
        phases_ms: PhasesMs::default(),
        cache_hit_percent: None,
        skipped_lines: skipped,
        check_runs: None,
        check_repeats: None,
        verify_runs: None,
        verify_repeats: None,
    };
    let mut per_task_secs: Vec<u64> = Vec::new();
    let mut prompt_tokens = 0u64;
    let mut cached_tokens = 0u64;
    let mut check_runs = 0u32;
    let mut check_repeats = 0u32;
    let mut verify_runs = 0u32;
    let mut verify_repeats = 0u32;
    for t in tasks.into_values() {
        if since.is_some_and(|since| t.last_ended_at < since) {
            continue;
        }
        if project.is_some_and(|project| !t.project.starts_with(project)) {
            continue;
        }
        s.tasks += 1;
        s.runs += t.runs;
        if t.runs > 1 {
            s.continued += 1;
        }
        match t.last.status {
            TaskStatus::Success => {
                s.succeeded += 1;
                if t.last.verify_attempts == 0 {
                    s.unverified += 1;
                }
            }
            TaskStatus::NeedsInput => s.needs_input += 1,
            _ => {
                if let Some(kind) = t.last.failure {
                    *s.failures.entry(kind).or_insert(0) += 1;
                }
            }
        }
        per_task_secs.push(t.elapsed_ms.div_ceil(1000));
        s.elapsed_ms += t.elapsed_ms;
        add_phases(&mut s.phases_ms, &t.phases_ms);
        prompt_tokens += t.prompt_tokens;
        cached_tokens += t.cached_tokens;
        check_runs += t.check_runs;
        check_repeats += t.check_repeats;
        verify_runs += t.verify_runs;
        verify_repeats += t.verify_repeats;
    }
    s.median_secs = nearest_rank(&mut per_task_secs, 0.5);
    s.p90_secs = nearest_rank(&mut per_task_secs, 0.9);
    if prompt_tokens > 0 {
        s.cache_hit_percent = Some(percent(cached_tokens, prompt_tokens));
    }
    // The repeat numbers cover the counted runs that recorded them, or none at all.
    if check_runs > 0 {
        s.check_runs = Some(check_runs);
        s.check_repeats = Some(check_repeats);
    }
    if verify_runs > 0 {
        s.verify_runs = Some(verify_runs);
        s.verify_repeats = Some(verify_repeats);
    }
    s
}

fn add_phases(sum: &mut PhasesMs, add: &PhasesMs) {
    sum.model += add.model;
    sum.tools += add.tools;
    sum.snapshot += add.snapshot;
    sum.check += add.check;
    sum.verify += add.verify;
    sum.screenshot += add.screenshot;
}

fn phases_total(p: &PhasesMs) -> u64 {
    p.model + p.tools + p.snapshot + p.check + p.verify + p.screenshot
}

/// The value at or below which `p` of the sorted `secs` lie (nearest rank).
fn nearest_rank(secs: &mut [u64], p: f64) -> u64 {
    if secs.is_empty() {
        return 0;
    }
    secs.sort_unstable();
    let rank = ((p * secs.len() as f64).ceil() as usize).clamp(1, secs.len());
    secs[rank - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, run: u32, ended_at: u64, elapsed_s: u64, status: TaskStatus) -> RunRecord {
        RunRecord {
            v: 1,
            handdown: "test".into(),
            id: id.into(),
            project: "/p".into(),
            run,
            started_at: ended_at - elapsed_s,
            ended_at,
            status,
            failure: None,
            model: "m".into(),
            turns: 1,
            tool_calls: 1,
            verify_attempts: 1,
            elapsed_ms: elapsed_s * 1000,
            phases_ms: PhasesMs::default(),
            prompt_tokens: 100,
            cached_tokens: Some(50),
            server: None,
            reasoning: None,
            context_window: None,
            peak_context: None,
            completion_tokens: None,
            max_tool_calls: None,
            task_type: None,
            size: None,
            files: None,
            lines_added: None,
            lines_removed: None,
            language: None,
            gpu: None,
            vram_gb: None,
            ram_gb: None,
            check_runs: None,
            check_repeats: None,
            verify_repeats: None,
        }
    }

    fn sum(records: &[RunRecord]) -> Summary {
        summarize(records, None, None, 0)
    }

    #[test]
    fn runs_of_one_task_merge() {
        let mut run1 = rec("t1", 1, 100, 100, TaskStatus::GaveUp);
        run1.failure = Some(FailureKind::ToolLimit);
        let run2 = rec("t1", 2, 150, 50, TaskStatus::Success);
        let s = sum(&[run1, run2]);
        assert_eq!(s.tasks, 1);
        assert_eq!(s.runs, 2);
        assert_eq!(s.succeeded, 1);
        assert_eq!(s.continued, 1);
        assert!(s.failures.is_empty());
        assert_eq!(s.median_secs, 150);
    }

    #[test]
    fn percentiles_are_nearest_rank() {
        let records: Vec<_> = [10u64, 20, 30, 40]
            .into_iter()
            .enumerate()
            .map(|(i, secs)| rec(&format!("t{i}"), 1, 100, secs, TaskStatus::Success))
            .collect();
        let s = sum(&records);
        assert_eq!(s.median_secs, 20);
        assert_eq!(s.p90_secs, 40);
    }

    #[test]
    fn success_without_verify_is_counted_as_unverified() {
        let mut r = rec("t1", 1, 100, 10, TaskStatus::Success);
        r.verify_attempts = 0;
        assert_eq!(sum(&[r]).unverified, 1);
    }

    #[test]
    fn since_keeps_all_runs_of_a_task_that_ended_inside() {
        let a1 = rec("t1", 1, 1000, 10, TaskStatus::GaveUp);
        let a2 = rec("t1", 2, 2000, 10, TaskStatus::Success);
        let b = rec("t2", 1, 100, 10, TaskStatus::Success);
        let s = summarize(&[a1, a2, b], Some(1500), None, 0);
        assert_eq!(s.tasks, 1);
        assert_eq!(s.runs, 2);
    }

    #[test]
    fn project_filter_includes_subfolders_only() {
        let mut in_a = rec("a", 1, 100, 10, TaskStatus::Success);
        in_a.project = "/a".into();
        let mut in_ab = rec("b", 1, 100, 10, TaskStatus::Success);
        in_ab.project = "/a/b".into();
        let mut sibling = rec("c", 1, 100, 10, TaskStatus::Success);
        sibling.project = "/ab".into();
        let records = vec![in_a, in_ab, sibling];
        let s = summarize(&records, None, Some(Path::new("/a")), 0);
        assert_eq!(s.tasks, 2);
        assert_eq!(s.runs, 2);
    }

    #[test]
    fn only_needs_input_shows_no_rate() {
        let records = vec![rec("t1", 1, 100, 10, TaskStatus::NeedsInput)];
        let s = sum(&records);
        assert!(render_text(&s, None).contains("success: -"));
    }

    #[test]
    fn a_run_without_cache_information_does_not_hide_the_hit_rate() {
        let with = rec("t1", 1, 100, 10, TaskStatus::Success);
        // As a task cancelled before it started is recorded: no turns, no cache numbers.
        let mut without = rec("t2", 1, 100, 0, TaskStatus::Cancelled);
        without.prompt_tokens = 0;
        without.cached_tokens = None;
        assert_eq!(sum(&[with, without]).cache_hit_percent, Some(50));
    }

    #[test]
    fn one_task_reads_as_one_and_no_time_means_no_time_line() {
        let s = sum(&[rec("t1", 1, 100, 0, TaskStatus::Cancelled)]);
        let text = render_text(&s, None);
        assert!(
            text.starts_with("handdown stats: 1 task, 1 run\n"),
            "{text}"
        );
        assert!(!text.lines().any(|l| l.starts_with("time:")), "{text}");
    }

    /// A record as the current version writes it, with the repeat numbers.
    fn with_repeats(r: &mut RunRecord, check_runs: u32, check_repeats: u32, verify_repeats: u32) {
        r.check_runs = Some(check_runs);
        r.check_repeats = Some(check_repeats);
        r.verify_repeats = Some(verify_repeats);
    }

    #[test]
    fn repeats_sum_over_the_runs_that_recorded_them() {
        let mut a = rec("t1", 1, 100, 10, TaskStatus::Success);
        with_repeats(&mut a, 10, 3, 1);
        let mut b = rec("t1", 2, 200, 10, TaskStatus::Success);
        with_repeats(&mut b, 10, 2, 1);
        // An old record without the new fields is left out entirely.
        let mut c = rec("t2", 1, 100, 10, TaskStatus::Success);
        with_repeats(&mut c, 5, 2, 2);
        c.verify_repeats = None;
        c.check_runs = None;
        c.check_repeats = None;
        let s = sum(&[a, b, c]);
        assert_eq!(s.check_runs, Some(20));
        assert_eq!(s.check_repeats, Some(5));
        assert_eq!(s.verify_runs, Some(2));
        assert_eq!(s.verify_repeats, Some(2));
        let text = render_text(&s, None);
        assert!(
            text.contains("repeated on unchanged files: check 5/20 (25%), verify 2/2 (100%)"),
            "{text}"
        );
    }

    #[test]
    fn a_part_without_runs_is_left_out_and_the_line_goes_with_them() {
        let mut a = rec("t1", 1, 100, 10, TaskStatus::Success);
        with_repeats(&mut a, 0, 0, 0);
        a.verify_attempts = 0;
        let text = render_text(&sum(&[a]), None);
        assert!(!text.contains("repeated on unchanged files"), "{text}");

        let mut b = rec("t2", 1, 100, 10, TaskStatus::Success);
        with_repeats(&mut b, 4, 1, 0);
        b.verify_attempts = 0;
        let text = render_text(&sum(&[b]), None);
        assert!(
            text.contains("repeated on unchanged files: check 1/4 (25%)"),
            "{text}"
        );
    }

    #[test]
    fn old_records_without_the_new_fields_show_no_repeat_line() {
        let text = render_text(&sum(&[rec("t1", 1, 100, 10, TaskStatus::Success)]), None);
        assert!(!text.contains("repeated on unchanged files"), "{text}");
    }

    #[test]
    fn parse_last_accepts_days_and_hours() {
        assert_eq!(parse_last("30d"), Ok(2_592_000));
        assert_eq!(parse_last("12h"), Ok(43_200));
        assert!(parse_last("30").is_err());
        assert!(parse_last("0d").is_err());
        assert!(parse_last("x").is_err());
    }

    #[test]
    fn render_text_full() {
        let s = Summary {
            tasks: 12,
            runs: 15,
            succeeded: 9,
            unverified: 2,
            needs_input: 1,
            continued: 3,
            failures: BTreeMap::from([(FailureKind::ToolLimit, 1), (FailureKind::VerifyFailed, 1)]),
            median_secs: 250,
            p90_secs: 750,
            elapsed_ms: 1_000_000,
            phases_ms: PhasesMs {
                model: 710_000,
                tools: 50_000,
                snapshot: 0,
                check: 0,
                verify: 150_000,
                screenshot: 0,
            },
            cache_hit_percent: Some(83),
            skipped_lines: 2,
            check_runs: None,
            check_repeats: None,
            verify_runs: None,
            verify_repeats: None,
        };
        let expected = "\
handdown stats: 12 tasks, 15 runs (last 30d)
success: 9/11 (82%), 2 of them unverified
waiting for an answer: 1
continued: 3 tasks
failures: tool_limit 1, verify_failed 1
time per task: median 4m10s, p90 12m30s
time: model 71%, verify 15%, tools 5%, other 9%
prompt cache hit: 83%
skipped 2 unreadable lines
";
        assert_eq!(render_text(&s, Some("30d")), expected);
    }
}
