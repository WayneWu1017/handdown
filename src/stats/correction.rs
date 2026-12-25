//! A reviewer's correction of a task's delivery and classification, kept separately from the
//! immutable run records.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::stats::record::append_json;
use crate::stats::{DelegateAgain, Delivery, RunRecord, ShortfallCause, TaskSize, TaskType};

/// One JSON line of `<data>/corrections.jsonl`. Every field is optional so a reviewer can
/// correct only what they observed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Correction {
    pub id: String,
    /// Unix seconds at which the reviewer made the correction.
    pub at: u64,
    #[serde(default)]
    pub delivery: Option<Delivery>,
    #[serde(default)]
    pub task_type: Option<TaskType>,
    #[serde(default)]
    pub size: Option<TaskSize>,
    #[serde(default)]
    pub shortfall_cause: Option<ShortfallCause>,
    #[serde(default)]
    pub delegate_again: Option<DelegateAgain>,
}

/// `<data>/corrections.jsonl`, where reviewers' corrections are appended.
pub fn corrections_path(data_dir: &Path) -> PathBuf {
    data_dir.join("corrections.jsonl")
}

/// Append one correction as one line, using the same half-written-line protection as the run
/// records.
pub fn append_correction(path: &Path, correction: &Correction) -> io::Result<()> {
    append_json(path, correction)
}

/// Every readable correction of `path`, in file order, and how many lines were skipped.
pub fn load_corrections(path: &Path) -> io::Result<(Vec<Correction>, usize)> {
    use std::io::BufRead;
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut corrections = Vec::new();
    let mut skipped = 0;
    for line in std::io::BufReader::new(file).split(b'\n') {
        let line = line?;
        if line.trim_ascii().is_empty() {
            continue;
        }
        match serde_json::from_slice::<Correction>(&line) {
            Ok(correction) => corrections.push(correction),
            Err(_) => skipped += 1,
        }
    }
    Ok((corrections, skipped))
}

/// The latest judgement of every task that has a run record. Corrections are applied in file
/// order, independently for each field; a delivery older than the task's last run is stale and
/// is dropped, while type and size corrections remain useful.
pub fn apply(records: &[RunRecord], corrections: &[Correction]) -> HashMap<String, Judgement> {
    let mut latest: HashMap<&str, &RunRecord> = HashMap::new();
    for record in records {
        let current = latest.get(record.id.as_str()).copied();
        if current.is_none_or(|last| {
            record.run > last.run || (record.run == last.run && record.ended_at >= last.ended_at)
        }) {
            latest.insert(record.id.as_str(), record);
        }
    }

    let mut judgements: HashMap<String, WorkingJudgement> = latest
        .iter()
        .map(|(id, record)| {
            (
                (*id).to_string(),
                WorkingJudgement {
                    delivery: None,
                    task_type: record.task_type,
                    size: record.size,
                    shortfall_cause: None,
                    delegate_again: None,
                    last_ended_at: record.ended_at,
                },
            )
        })
        .collect();
    for correction in corrections {
        let Some(judgement) = judgements.get_mut(&correction.id) else {
            continue;
        };
        if correction.delivery.is_some() && correction.at >= judgement.last_ended_at {
            judgement.delivery = correction.delivery;
        }
        if correction.task_type.is_some() {
            judgement.task_type = correction.task_type;
        }
        if correction.size.is_some() {
            judgement.size = correction.size;
        }
        if correction.shortfall_cause.is_some() && correction.at >= judgement.last_ended_at {
            judgement.shortfall_cause = correction.shortfall_cause;
        }
        if correction.delegate_again.is_some() && correction.at >= judgement.last_ended_at {
            judgement.delegate_again = correction.delegate_again;
        }
    }
    judgements
        .into_iter()
        .map(|(id, judgement)| {
            (
                id,
                Judgement {
                    delivery: judgement.delivery,
                    task_type: judgement.task_type,
                    size: judgement.size,
                    shortfall_cause: judgement.shortfall_cause,
                    delegate_again: judgement.delegate_again,
                },
            )
        })
        .collect()
}

/// The corrected values used by the later export. Absent means the reviewer did not supply a
/// delivery, or its correction was stale.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Judgement {
    pub delivery: Option<Delivery>,
    pub task_type: Option<TaskType>,
    pub size: Option<TaskSize>,
    pub shortfall_cause: Option<ShortfallCause>,
    pub delegate_again: Option<DelegateAgain>,
}

#[derive(Debug)]
struct WorkingJudgement {
    delivery: Option<Delivery>,
    task_type: Option<TaskType>,
    size: Option<TaskSize>,
    shortfall_cause: Option<ShortfallCause>,
    delegate_again: Option<DelegateAgain>,
    last_ended_at: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::PhasesMs;
    use crate::store::TaskStatus;

    fn record(id: &str, run: u32, ended_at: u64) -> RunRecord {
        RunRecord {
            v: 1,
            handdown: "test".into(),
            id: id.into(),
            project: "/p".into(),
            run,
            started_at: ended_at - 1,
            ended_at,
            status: TaskStatus::Success,
            failure: None,
            model: "m".into(),
            turns: 1,
            tool_calls: 1,
            verify_attempts: 1,
            elapsed_ms: 1,
            phases_ms: PhasesMs::default(),
            prompt_tokens: 1,
            cached_tokens: None,
            server: None,
            reasoning: None,
            context_window: None,
            peak_context: None,
            completion_tokens: None,
            max_tool_calls: None,
            task_type: Some(TaskType::SingleFile),
            size: Some(TaskSize::Small),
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

    fn correction(at: u64, delivery: Option<Delivery>) -> Correction {
        Correction {
            id: "t1".into(),
            at,
            delivery,
            task_type: None,
            size: None,
            shortfall_cause: None,
            delegate_again: None,
        }
    }

    #[test]
    fn latest_value_wins_per_field() {
        let records = vec![record("t1", 1, 10)];
        let corrections = vec![
            Correction {
                id: "t1".into(),
                at: 11,
                delivery: Some(Delivery::Independent),
                task_type: Some(TaskType::Tests),
                size: Some(TaskSize::Medium),
                shortfall_cause: Some(ShortfallCause::ModelLimit),
                delegate_again: Some(DelegateAgain::Split),
            },
            Correction {
                id: "t1".into(),
                at: 12,
                delivery: Some(Delivery::Assisted),
                task_type: None,
                size: Some(TaskSize::Large),
                shortfall_cause: Some(ShortfallCause::Other),
                delegate_again: None,
            },
            Correction {
                id: "t1".into(),
                at: 13,
                delivery: None,
                task_type: Some(TaskType::CrossFile),
                size: None,
                shortfall_cause: None,
                delegate_again: None,
            },
        ];
        let got = apply(&records, &corrections);
        assert_eq!(got["t1"].delivery, Some(Delivery::Assisted));
        assert_eq!(got["t1"].task_type, Some(TaskType::CrossFile));
        assert_eq!(got["t1"].size, Some(TaskSize::Large));
        assert_eq!(got["t1"].shortfall_cause, Some(ShortfallCause::Other));
        assert_eq!(got["t1"].delegate_again, Some(DelegateAgain::Split));
    }

    #[test]
    fn delivery_before_the_last_run_is_dropped() {
        let records = vec![record("t1", 1, 10), record("t1", 2, 20)];
        let corrections = vec![correction(19, Some(Delivery::Independent))];
        let got = apply(&records, &corrections);
        assert_eq!(got["t1"].delivery, None);
        assert_eq!(got["t1"].task_type, Some(TaskType::SingleFile));
        assert_eq!(got["t1"].size, Some(TaskSize::Small));
    }

    #[test]
    fn judgements_before_the_last_run_are_dropped() {
        let records = vec![record("t1", 1, 10), record("t1", 2, 20)];
        let corrections = vec![Correction {
            id: "t1".into(),
            at: 19,
            delivery: None,
            task_type: None,
            size: None,
            shortfall_cause: Some(ShortfallCause::TaskTooLarge),
            delegate_again: Some(DelegateAgain::No),
        }];
        let got = apply(&records, &corrections);
        assert_eq!(got["t1"].shortfall_cause, None);
        assert_eq!(got["t1"].delegate_again, None);
    }

    #[test]
    fn an_old_correction_line_without_the_new_fields_still_loads() {
        let d = tempfile::tempdir().unwrap();
        let path = corrections_path(d.path());
        std::fs::write(
            &path,
            "{\"id\":\"t1\",\"at\":11,\"delivery\":\"failed\",\"task_type\":\"tests\",\"size\":\"small\"}\n",
        )
        .unwrap();
        let (got, skipped) = load_corrections(&path).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].shortfall_cause, None);
        assert_eq!(got[0].delegate_again, None);
    }

    #[test]
    fn a_broken_line_is_skipped() {
        let d = tempfile::tempdir().unwrap();
        let path = corrections_path(d.path());
        std::fs::write(
            &path,
            "not json\n{\"id\":\"t1\",\"at\":1,\"delivery\":\"failed\"}\n",
        )
        .unwrap();
        let (got, skipped) = load_corrections(&path).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].delivery, Some(Delivery::Failed));
    }

    #[test]
    fn append_and_load_round_trip_after_a_half_written_line() {
        let d = tempfile::tempdir().unwrap();
        let path = corrections_path(d.path());
        std::fs::write(&path, "{\"id\":").unwrap();
        let value = correction(20, Some(Delivery::Partial));
        append_correction(&path, &value).unwrap();
        let (got, skipped) = load_corrections(&path).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(got, vec![value]);
    }
}
