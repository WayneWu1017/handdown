//! A privacy-safe, grouped export of the local run records.
//!
//! The records are merged by task id first, just as [`super::summary::summarize`] does. The
//! export then groups tasks by the hardware/model and the reviewer's classification. It keeps
//! out task ids, projects, text and timestamps; the only model-specific value is a file name
//! when the recorded model looks like a path.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::stats::{Correction, DelegateAgain, Delivery, RunRecord, ShortfallCause};
use crate::store::TaskStatus;

/// The explanation stored next to the export, so a reader knows what `verify` and `delivery`
/// mean without having the records or the reviewer's notes beside them.
pub const NOTE: &str = "verify is the result at the time of the task and ignores later cloud edits; delivery was reported afterwards, unconfirmed means nobody reported it; shortfall_cause and delegate_again were reported afterwards too, unreported means nobody reported it.";

/// The JSON document written by `handdown stats --export`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Export {
    pub format: u32,
    pub note: String,
    pub groups: Vec<Group>,
    /// Tasks left out because they have no server record or are waiting for an answer. This is
    /// operational information for the terminal, not part of the exported document.
    #[serde(skip)]
    pub skipped: usize,
}

/// One group of tasks with the same export key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub server: String,
    pub gpu: Option<String>,
    pub vram_gb: Option<u32>,
    pub ram_gb: Option<u32>,
    pub model: String,
    pub reasoning: Option<String>,
    pub context_window: Option<u64>,
    pub task_type: String,
    pub size: String,
    pub language: Option<String>,
    pub handdown_versions: Vec<String>,
    pub tasks: usize,
    pub continued: usize,
    pub verify: VerifyCounts,
    pub delivery: DeliveryCounts,
    pub shortfall_cause: ShortfallCauseCounts,
    pub delegate_again: DelegateAgainCounts,
    pub median: Median,
}

/// Verify outcomes. Zero-count keys are omitted from the JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VerifyCounts {
    #[serde(skip_serializing_if = "is_zero")]
    pub success: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub unverified: usize,
    #[serde(flatten)]
    pub failures: BTreeMap<String, usize>,
}

/// Delivery outcomes. All five keys are present, including zero counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DeliveryCounts {
    pub independent: usize,
    pub assisted: usize,
    pub partial: usize,
    pub failed: usize,
    pub unconfirmed: usize,
}

/// Shortfall causes. All keys are present, including zero counts; `unreported` counts tasks
/// with no (or a stale) judgement, including ones done right the first time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ShortfallCauseCounts {
    pub unclear_task: usize,
    pub model_limit: usize,
    pub task_too_large: usize,
    pub verify_or_env: usize,
    pub other: usize,
    pub unreported: usize,
}

/// Would-delegate-again outcomes. All keys are present, including zero counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DelegateAgainCounts {
    pub yes: usize,
    pub split: usize,
    pub no: usize,
    pub unreported: usize,
}

/// Nearest-rank medians over the tasks in a group. An optional value is `null` when no task in
/// the group has that value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Median {
    pub secs: Option<u64>,
    pub turns: Option<u64>,
    pub tool_calls: Option<u64>,
    pub max_tool_calls: Option<u64>,
    pub peak_context: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub files: Option<u64>,
    pub lines: Option<u64>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The values that identify a group. `Ord` makes the output order independent of record order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey {
    server: String,
    gpu: Option<String>,
    vram_gb: Option<u32>,
    ram_gb: Option<u32>,
    model: String,
    reasoning: Option<String>,
    context_window: Option<u64>,
    task_type: String,
    size: String,
    language: Option<String>,
}

impl GroupKey {
    fn into_group(self, group: GroupAccumulator) -> Group {
        let median = group.median();
        Group {
            server: self.server,
            gpu: self.gpu,
            vram_gb: self.vram_gb,
            ram_gb: self.ram_gb,
            model: self.model,
            reasoning: self.reasoning,
            context_window: self.context_window,
            task_type: self.task_type,
            size: self.size,
            language: self.language,
            handdown_versions: group.versions.into_iter().collect(),
            tasks: group.tasks,
            continued: group.continued,
            verify: group.verify,
            delivery: group.delivery,
            shortfall_cause: group.shortfall_cause,
            delegate_again: group.delegate_again,
            median,
        }
    }
}

/// Per-task values used for the medians. Values that are not present in any run stay `None`.
#[derive(Debug, Clone, Default)]
struct TaskValues {
    secs: Option<u64>,
    turns: Option<u64>,
    tool_calls: Option<u64>,
    max_tool_calls: Option<u64>,
    peak_context: Option<u64>,
    completion_tokens: Option<u64>,
    files: Option<u64>,
    lines: Option<u64>,
}

#[derive(Debug, Default)]
struct GroupAccumulator {
    versions: BTreeSet<String>,
    tasks: usize,
    continued: usize,
    verify: VerifyCounts,
    delivery: DeliveryCounts,
    shortfall_cause: ShortfallCauseCounts,
    delegate_again: DelegateAgainCounts,
    values: Vec<TaskValues>,
}

impl GroupAccumulator {
    fn median(&self) -> Median {
        Median {
            secs: nearest_rank(self.values.iter().filter_map(|v| v.secs)),
            turns: nearest_rank(self.values.iter().filter_map(|v| v.turns)),
            tool_calls: nearest_rank(self.values.iter().filter_map(|v| v.tool_calls)),
            max_tool_calls: nearest_rank(self.values.iter().filter_map(|v| v.max_tool_calls)),
            peak_context: nearest_rank(self.values.iter().filter_map(|v| v.peak_context)),
            completion_tokens: nearest_rank(self.values.iter().filter_map(|v| v.completion_tokens)),
            files: nearest_rank(self.values.iter().filter_map(|v| v.files)),
            lines: nearest_rank(self.values.iter().filter_map(|v| v.lines)),
        }
    }
}

/// The nearest-rank median (the 50th percentile) of the supplied values, or `None` for no
/// values. The input is sorted so the result does not depend on task or record order.
fn nearest_rank(values: impl Iterator<Item = u64>) -> Option<u64> {
    let mut values: Vec<u64> = values.collect();
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let rank = ((values.len() as f64 * 0.5).ceil() as usize).clamp(1, values.len());
    Some(values[rank - 1])
}

/// One task's runs, retained until the task-level aggregates and group key are known.
struct Task {
    project: std::path::PathBuf,
    last_ended_at: u64,
    last: RunRecord,
    last_with_server: Option<RunRecord>,
    runs: Vec<RunRecord>,
}

/// Later record of a run wins; of two records of one run, the later ended one wins. This is the
/// same ordering used by `summarize` and `stats::apply`.
fn is_later(candidate: &RunRecord, current: &RunRecord) -> bool {
    candidate.run > current.run
        || (candidate.run == current.run && candidate.ended_at >= current.ended_at)
}

/// Build the grouped export. `since` and `project` have the same meaning as for `summarize`:
/// a task is selected by the end of its runs and by its project path, and all of its runs then
/// contribute to the aggregates.
pub fn export(
    records: &[RunRecord],
    corrections: &[Correction],
    since: Option<u64>,
    project: Option<&Path>,
) -> Export {
    let judgements = super::apply(records, corrections);
    let mut tasks: BTreeMap<&str, Task> = BTreeMap::new();
    for record in records {
        let task = tasks.entry(record.id.as_str()).or_insert_with(|| Task {
            project: record.project.clone(),
            last_ended_at: 0,
            last: record.clone(),
            last_with_server: None,
            runs: Vec::new(),
        });
        if is_later(record, &task.last) {
            task.last = record.clone();
        }
        if record.server.is_some()
            && task
                .last_with_server
                .as_ref()
                .is_none_or(|last| is_later(record, last))
        {
            task.last_with_server = Some(record.clone());
        }
        task.last_ended_at = task.last_ended_at.max(record.ended_at);
        task.runs.push(record.clone());
    }

    let mut grouped: BTreeMap<GroupKey, GroupAccumulator> = BTreeMap::new();
    let mut skipped = 0;
    for (id, task) in tasks {
        if since.is_some_and(|since| task.last_ended_at < since)
            || project.is_some_and(|project| !task.project.starts_with(project))
        {
            continue;
        }
        let Some(server_run) = task.last_with_server else {
            skipped += 1;
            continue;
        };
        if task.last.status == TaskStatus::NeedsInput {
            skipped += 1;
            continue;
        }

        let judgement = judgements.get(id).copied().unwrap_or_default();
        let task_type = judgement.task_type.map_or_else(
            || "unspecified".to_string(),
            |value| value.as_str().to_string(),
        );
        let size = judgement.size.map_or_else(
            || "unspecified".to_string(),
            |value| value.as_str().to_string(),
        );
        let model = model_name(&server_run.model);
        let key = GroupKey {
            server: server_run.server.clone().unwrap_or_default(),
            gpu: server_run.gpu.clone(),
            vram_gb: server_run.vram_gb,
            ram_gb: server_run.ram_gb,
            model,
            reasoning: server_run.reasoning.clone(),
            context_window: server_run.context_window,
            task_type,
            size,
            language: server_run.language.clone(),
        };
        let group = grouped.entry(key).or_default();
        group.tasks += 1;
        if task.runs.len() > 1 {
            group.continued += 1;
        }
        group
            .versions
            .extend(task.runs.iter().map(|run| version(&run.handdown)));

        match task.last.status {
            TaskStatus::Success if task.last.verify_attempts == 0 => {
                group.verify.unverified += 1;
            }
            TaskStatus::Success => group.verify.success += 1,
            _ => {
                if let Some(failure) = task.last.failure {
                    *group
                        .verify
                        .failures
                        .entry(failure.as_str().to_string())
                        .or_insert(0) += 1;
                }
            }
        }
        match judgement.delivery {
            Some(Delivery::Independent) => group.delivery.independent += 1,
            Some(Delivery::Assisted) => group.delivery.assisted += 1,
            Some(Delivery::Partial) => group.delivery.partial += 1,
            Some(Delivery::Failed) => group.delivery.failed += 1,
            None => group.delivery.unconfirmed += 1,
        }
        match judgement.shortfall_cause {
            Some(ShortfallCause::UnclearTask) => group.shortfall_cause.unclear_task += 1,
            Some(ShortfallCause::ModelLimit) => group.shortfall_cause.model_limit += 1,
            Some(ShortfallCause::TaskTooLarge) => group.shortfall_cause.task_too_large += 1,
            Some(ShortfallCause::VerifyOrEnv) => group.shortfall_cause.verify_or_env += 1,
            Some(ShortfallCause::Other) => group.shortfall_cause.other += 1,
            None => group.shortfall_cause.unreported += 1,
        }
        match judgement.delegate_again {
            Some(DelegateAgain::Yes) => group.delegate_again.yes += 1,
            Some(DelegateAgain::Split) => group.delegate_again.split += 1,
            Some(DelegateAgain::No) => group.delegate_again.no += 1,
            None => group.delegate_again.unreported += 1,
        }
        group.values.push(task_values(&task.runs, &task.last));
    }

    let groups = grouped
        .into_iter()
        .map(|(key, group)| key.into_group(group))
        .collect();
    Export {
        format: 2,
        note: NOTE.to_string(),
        groups,
        skipped,
    }
}

/// The build id without its `(commit)` suffix. Versions are sorted and deduplicated by the
/// `BTreeSet` in the group accumulator.
fn version(build_id: &str) -> String {
    build_id
        .split(" (")
        .next()
        .unwrap_or(build_id)
        .trim()
        .to_string()
}

/// Reduce a path-like model name to its final component. Ordinary model ids, including
/// `org/name`, are left alone.
fn model_name(model: &str) -> String {
    let looks_like_path = model.starts_with('/')
        || model.starts_with('~')
        || model.contains('\\')
        || model.ends_with(".gguf")
        || model.as_bytes().get(1).is_some_and(|byte| *byte == b':')
            && model
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic);
    if !looks_like_path {
        return model.to_string();
    }
    if looks_like_path && !model.contains(['/', '\\']) && model.as_bytes().get(1) == Some(&b':') {
        return model[2..].to_string();
    }
    model
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(model)
        .to_string()
}

/// Aggregate one task's runs. Cumulative counters add over runs; files and lines come from the
/// last run, and the two peak/limit fields follow their respective rules.
fn task_values(runs: &[RunRecord], last: &RunRecord) -> TaskValues {
    let secs = runs
        .iter()
        .fold(0u64, |sum, run| sum.saturating_add(run.elapsed_ms))
        .div_ceil(1000);
    let turns = runs
        .iter()
        .fold(0u64, |sum, run| sum.saturating_add(u64::from(run.turns)));
    let tool_calls = runs.iter().fold(0u64, |sum, run| {
        sum.saturating_add(u64::from(run.tool_calls))
    });
    let completion_tokens =
        runs.iter()
            .fold(None, |sum: Option<u64>, run| match run.completion_tokens {
                Some(tokens) => Some(sum.unwrap_or(0).saturating_add(tokens)),
                None => sum,
            });
    let peak_context = runs
        .iter()
        .fold(None, |peak: Option<u64>, run| match run.peak_context {
            Some(value) => Some(peak.map_or(value, |old| old.max(value))),
            None => peak,
        });
    let lines = last
        .lines_added
        .zip(last.lines_removed)
        .map(|(added, removed)| added.saturating_add(removed));
    TaskValues {
        secs: Some(secs),
        turns: Some(turns),
        tool_calls: Some(tool_calls),
        max_tool_calls: last.max_tool_calls.map(u64::from),
        peak_context,
        completion_tokens,
        files: last.files.map(u64::from),
        lines,
    }
}

/// The text of the export file: compact, one group per line. A GitHub issue body holds 65,536
/// characters, and a pull request still shows which group changed.
pub fn export_json(export: &Export) -> String {
    let groups: Vec<String> = export
        .groups
        .iter()
        .map(|group| serde_json::to_string(group).unwrap_or_default())
        .collect();
    format!(
        "{{\"format\":{},\"note\":{},\"groups\":[\n{}\n]}}\n",
        export.format,
        serde_json::Value::from(export.note.as_str()),
        groups.join(",\n")
    )
}

/// Render the groups as a terminal table. Only identifying values and counts are shown; the
/// detailed medians stay in the JSON file, and no percentages are printed.
pub fn render_export(export: &Export) -> String {
    let header = [
        "server",
        "gpu",
        "vram_gb",
        "ram_gb",
        "model",
        "reasoning",
        "context_window",
        "task_type",
        "size",
        "language",
        "tasks",
        "continued",
        "verify",
        "delivery",
    ];
    let mut rows = vec![header.map(String::from)];
    for group in &export.groups {
        let verify = group
            .verify
            .failures
            .iter()
            .map(|(kind, count)| format!("{kind}:{count}"))
            .chain(
                [
                    (group.verify.success > 0).then(|| format!("success:{}", group.verify.success)),
                    (group.verify.unverified > 0)
                        .then(|| format!("unverified:{}", group.verify.unverified)),
                ]
                .into_iter()
                .flatten(),
            )
            .collect::<Vec<_>>()
            .join(",");
        let delivery = format!(
            "independent:{},assisted:{},partial:{},failed:{},unconfirmed:{}",
            group.delivery.independent,
            group.delivery.assisted,
            group.delivery.partial,
            group.delivery.failed,
            group.delivery.unconfirmed
        );
        rows.push([
            group.server.clone(),
            group.gpu.clone().unwrap_or_else(|| "null".to_string()),
            group
                .vram_gb
                .map_or_else(|| "null".to_string(), |v| v.to_string()),
            group
                .ram_gb
                .map_or_else(|| "null".to_string(), |v| v.to_string()),
            group.model.clone(),
            group
                .reasoning
                .clone()
                .unwrap_or_else(|| "null".to_string()),
            group
                .context_window
                .map_or_else(|| "null".to_string(), |v| v.to_string()),
            group.task_type.clone(),
            group.size.clone(),
            group.language.clone().unwrap_or_else(|| "null".to_string()),
            group.tasks.to_string(),
            group.continued.to_string(),
            if verify.is_empty() {
                "null".to_string()
            } else {
                verify
            },
            delivery,
        ]);
    }
    // Every column is as wide as its longest cell, so the rows can be checked by eye.
    let widths: [usize; 14] = std::array::from_fn(|column| {
        rows.iter()
            .map(|row| row[column].chars().count())
            .max()
            .unwrap_or(0)
    });
    let mut lines: Vec<String> = rows
        .iter()
        .map(|row| {
            row.iter()
                .zip(widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect::<Vec<_>>()
                .join("  ")
                .trim_end()
                .to_string()
        })
        .collect();
    lines.push(format!("skipped {} tasks", export.skipped));
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{PhasesMs, TaskSize, TaskType};

    fn rec(id: &str, run: u32, ended_at: u64, elapsed_ms: u64, status: TaskStatus) -> RunRecord {
        RunRecord {
            v: 1,
            handdown: "0.18.0 (abc123)".into(),
            id: id.into(),
            project: "/secret/project".into(),
            run,
            started_at: ended_at.saturating_sub(1),
            ended_at,
            status,
            failure: None,
            model: "example-model".into(),
            turns: 1,
            tool_calls: 1,
            verify_attempts: 1,
            elapsed_ms,
            phases_ms: PhasesMs::default(),
            prompt_tokens: 100,
            cached_tokens: None,
            server: Some("llamacpp".into()),
            reasoning: Some("medium".into()),
            context_window: Some(131072),
            peak_context: Some(1000),
            completion_tokens: Some(100),
            max_tool_calls: Some(160),
            task_type: Some(TaskType::CrossFile),
            size: Some(TaskSize::Medium),
            files: Some(1),
            lines_added: Some(2),
            lines_removed: Some(1),
            language: Some("rust".into()),
            gpu: Some("NVIDIA GeForce RTX 5060 Ti".into()),
            vram_gb: Some(16),
            ram_gb: Some(31),
            check_runs: None,
            check_repeats: None,
            verify_repeats: None,
        }
    }

    fn exported(records: &[RunRecord]) -> Export {
        export(records, &[], None, None)
    }

    #[test]
    fn continued_task_takes_last_files_and_sums_time() {
        let mut first = rec("t1", 1, 100, 1000, TaskStatus::GaveUp);
        first.files = Some(2);
        first.lines_added = Some(10);
        first.lines_removed = Some(5);
        first.max_tool_calls = Some(100);
        first.peak_context = Some(5000);
        let mut last = rec("t1", 2, 200, 2000, TaskStatus::Success);
        last.files = Some(7);
        last.lines_added = Some(20);
        last.lines_removed = Some(4);
        last.max_tool_calls = Some(80);
        last.peak_context = Some(3000);
        let result = exported(&[first, last]);
        let group = &result.groups[0];
        assert_eq!(group.tasks, 1);
        assert_eq!(group.continued, 1);
        assert_eq!(group.median.secs, Some(3));
        assert_eq!(group.median.files, Some(7));
        assert_eq!(group.median.lines, Some(24));
        assert_eq!(group.median.max_tool_calls, Some(80));
        assert_eq!(group.median.peak_context, Some(5000));
        assert_eq!(group.median.turns, Some(2));
        assert_eq!(group.median.tool_calls, Some(2));
        assert_eq!(group.median.completion_tokens, Some(200));

        let mut without_optional_values = rec("t1", 3, 300, 1000, TaskStatus::Success);
        without_optional_values.completion_tokens = None;
        without_optional_values.peak_context = None;
        let result = exported(&[
            rec("t1", 1, 100, 1000, TaskStatus::GaveUp),
            without_optional_values,
        ]);
        assert_eq!(result.groups[0].median.completion_tokens, Some(100));
        assert_eq!(result.groups[0].median.peak_context, Some(1000));
    }

    #[test]
    fn old_records_are_skipped_and_counted() {
        let mut old = rec("old", 1, 100, 1000, TaskStatus::Success);
        old.server = None;
        let result = exported(&[old, rec("new", 1, 100, 1000, TaskStatus::Success)]);
        assert_eq!(result.groups.len(), 1);
        assert_eq!(result.groups[0].tasks, 1);
        assert_eq!(result.skipped, 1);
        assert!(!serde_json::to_string(&result).unwrap().contains("skipped"));
    }

    #[test]
    fn the_file_holds_one_group_per_line() {
        let mut other = rec("b", 1, 100, 1000, TaskStatus::Success);
        other.model = "another-model".into();
        let result = exported(&[rec("a", 1, 100, 1000, TaskStatus::Success), other]);
        assert_eq!(result.groups.len(), 2);
        let text = export_json(&result);
        let read: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(read, serde_json::to_value(&result).unwrap());
        // The opening line, one line per group, the closing line.
        assert_eq!(text.lines().count(), 4, "{text}");
        assert!(text.ends_with("]}\n"), "{text}");
    }

    #[test]
    fn needs_input_is_left_out() {
        let result = exported(&[rec("waiting", 1, 100, 1000, TaskStatus::NeedsInput)]);
        assert!(result.groups.is_empty());
        assert_eq!(result.skipped, 1);
    }

    #[test]
    fn group_values_come_from_the_last_run_with_a_server() {
        let mut first = rec("t1", 1, 100, 1000, TaskStatus::GaveUp);
        first.server = Some("old-server".into());
        first.model = "old-model".into();
        first.gpu = Some("old-gpu".into());
        let mut second = rec("t1", 2, 200, 1000, TaskStatus::Success);
        second.server = None;
        second.model = "new-model-without-server".into();
        let mut third = rec("t1", 3, 300, 1000, TaskStatus::Success);
        third.server = Some("new-server".into());
        third.model = "new-model".into();
        third.gpu = Some("new-gpu".into());
        let result = exported(&[first, second, third]);
        let group = &result.groups[0];
        assert_eq!(group.server, "new-server");
        assert_eq!(group.model, "new-model");
        assert_eq!(group.gpu.as_deref(), Some("new-gpu"));
        assert_eq!(group.verify.success, 1);
    }

    #[test]
    fn model_paths_are_reduced_to_file_names() {
        for (input, expected) in [
            (r"D:\m\x.gguf", "x.gguf"),
            ("/home/a/x.gguf", "x.gguf"),
            ("~/m/x", "x"),
            ("x.gguf", "x.gguf"),
            ("D:/m/x.gguf", "x.gguf"),
            ("D:x.gguf", "x.gguf"),
            ("Qwen/Qwen3-32B", "Qwen/Qwen3-32B"),
        ] {
            let mut record = rec("t1", 1, 100, 1000, TaskStatus::Success);
            record.model = input.into();
            let result = exported(&[record]);
            assert_eq!(result.groups[0].model, expected, "{input}");
        }
    }

    #[test]
    fn export_has_no_project_id_or_time() {
        let mut record = rec("secret-task-id", 1, 123456, 1000, TaskStatus::Success);
        record.project = "/private/project".into();
        record.task_type = Some(TaskType::Tests);
        let result = exported(&[record]);
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("secret-task-id"));
        assert!(!json.contains("private"));
        assert!(!json.contains("123456"));
        assert!(!json.contains("skipped"));
    }

    #[test]
    fn ram_gb_is_in_the_group_and_the_table() {
        let result = exported(&[rec("t1", 1, 100, 1000, TaskStatus::Success)]);
        assert_eq!(result.format, 2);
        assert_eq!(result.groups[0].ram_gb, Some(31));
        let text = render_export(&result);
        let header = text.lines().next().unwrap();
        assert!(
            header.contains("vram_gb") && header.contains("ram_gb"),
            "{header}"
        );
        let vram_at = header.find("vram_gb").unwrap();
        let ram_at = header.find("ram_gb").unwrap();
        assert!(vram_at < ram_at, "{header}");
        let value_row = text.lines().nth(1).unwrap();
        assert!(value_row.contains("31"), "{value_row}");
    }

    #[test]
    fn shortfall_cause_and_delegate_again_are_aggregated() {
        let records = vec![
            rec("t1", 1, 100, 1000, TaskStatus::Success),
            rec("t2", 1, 100, 1000, TaskStatus::Success),
            rec("t3", 1, 100, 1000, TaskStatus::Success),
        ];
        let corrections = vec![
            Correction {
                id: "t1".into(),
                at: 101,
                delivery: None,
                task_type: None,
                size: None,
                shortfall_cause: Some(ShortfallCause::ModelLimit),
                delegate_again: Some(DelegateAgain::Split),
            },
            Correction {
                id: "t2".into(),
                at: 102,
                delivery: None,
                task_type: None,
                size: None,
                shortfall_cause: Some(ShortfallCause::Other),
                delegate_again: Some(DelegateAgain::No),
            },
            // A correction older than the last run is stale and counts as unreported.
            Correction {
                id: "t3".into(),
                at: 50,
                delivery: None,
                task_type: None,
                size: None,
                shortfall_cause: Some(ShortfallCause::TaskTooLarge),
                delegate_again: Some(DelegateAgain::Yes),
            },
        ];
        let result = export(&records, &corrections, None, None);
        let group = &result.groups[0];
        assert_eq!(group.shortfall_cause.model_limit, 1);
        assert_eq!(group.shortfall_cause.other, 1);
        assert_eq!(group.shortfall_cause.unreported, 1);
        assert_eq!(group.shortfall_cause.unclear_task, 0);
        assert_eq!(group.delegate_again.split, 1);
        assert_eq!(group.delegate_again.no, 1);
        assert_eq!(group.delegate_again.unreported, 1);

        // All keys are present in the JSON, zero counts included; the counts are not a table
        // column.
        let json = serde_json::to_string(group).unwrap();
        for key in [
            "unclear_task",
            "model_limit",
            "task_too_large",
            "verify_or_env",
            "other",
            "unreported",
        ] {
            assert!(json.contains(&format!("\"{key}\"")), "{json}");
        }
        let text = render_export(&result);
        assert!(!text.contains("unreported"), "{text}");
    }
}
