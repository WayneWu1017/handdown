//! Recording what a reviewer observed after a delegated task finished.

use crate::stats::{
    Correction, DelegateAgain, Delivery, RunRecord, ShortfallCause, TaskSize, TaskType,
    append_correction, load,
};
use crate::store::{TaskStore, is_stale, now_secs};

/// The five optional values of one `mark` / `report_outcome` call; at least one is required.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JudgementEdits {
    pub delivery: Option<Delivery>,
    pub task_type: Option<TaskType>,
    pub size: Option<TaskSize>,
    pub shortfall_cause: Option<ShortfallCause>,
    pub delegate_again: Option<DelegateAgain>,
}

impl JudgementEdits {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Validate and append one correction. The task must have a run record and must not still be
/// running with a fresh heartbeat. The state is read from the project in that record, not from
/// the global task index, so deleting the project does not make an already recorded task
/// unmarkable.
pub fn mark(store: &TaskStore, id: &str, edits: JudgementEdits) -> Result<Correction, String> {
    if edits.is_empty() {
        return Err(
            "at least one of delivery, task_type, size, shortfall_cause or delegate_again is required"
                .into(),
        );
    }
    let (records, _) = load(&store.stats_path()).map_err(|e| e.to_string())?;
    let last = latest(records.iter().filter(|record| record.id == id))
        .ok_or_else(|| format!("task '{id}' has no record in stats.jsonl"))?;
    if let Some(state) = store
        .load_from_project(&last.project, id)
        .map_err(|e| format!("cannot read the state of task '{id}': {e}"))?
        && !is_stale(&state, now_secs())
        && !state.status.is_finished()
    {
        return Err(format!(
            "task '{id}' is still {}; wait for it to finish before marking it",
            state.status.as_str()
        ));
    }
    let correction = Correction {
        id: id.to_string(),
        at: now_secs(),
        delivery: edits.delivery,
        task_type: edits.task_type,
        size: edits.size,
        shortfall_cause: edits.shortfall_cause,
        delegate_again: edits.delegate_again,
    };
    append_correction(&store.corrections_path(), &correction)
        .map_err(|e| format!("cannot write the correction for task '{id}': {e}"))?;
    Ok(correction)
}

/// The last run of a task: highest run number, then latest end time for duplicate records.
pub fn latest<'a>(records: impl Iterator<Item = &'a RunRecord>) -> Option<&'a RunRecord> {
    records.reduce(|last, record| {
        if record.run > last.run || (record.run == last.run && record.ended_at >= last.ended_at) {
            record
        } else {
            last
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::RunStats;
    use crate::stats::stats_path;
    use crate::store::{TaskState, TaskStatus};
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, tempfile::TempDir, TaskStore) {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let store = TaskStore::new(data.path()).unwrap();
        (data, project, store)
    }

    fn record(project: &Path, id: &str, status: TaskStatus, ended_at: u64) -> RunRecord {
        let state = TaskState {
            id: id.into(),
            project_root: project.into(),
            task: "do it".into(),
            status,
            report: None,
            pid: 1,
            created_at: ended_at - 10,
            heartbeat_at: ended_at,
            progress: None,
            runs: 1,
            task_type: None,
            size: None,
        };
        RunRecord::new(
            &state,
            "m",
            ended_at - 5,
            ended_at,
            &RunStats {
                phases: crate::report::PhaseTimes {
                    model: std::time::Duration::from_millis(1),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
    }

    fn state(id: &str, project: &Path, status: TaskStatus, heartbeat_at: u64) -> TaskState {
        TaskState {
            id: id.into(),
            project_root: project.into(),
            task: "do it".into(),
            status,
            report: None,
            pid: 1,
            created_at: 0,
            heartbeat_at,
            progress: None,
            runs: 1,
            task_type: None,
            size: None,
        }
    }

    #[test]
    fn mark_needs_at_least_one_field() {
        let (_data, _project, store) = setup();
        let err = mark(&store, "t1", JudgementEdits::default()).unwrap_err();
        assert!(err.contains("at least one"), "{err}");
        assert!(
            err.contains("shortfall_cause") && err.contains("delegate_again"),
            "{err}"
        );
    }

    #[test]
    fn mark_unknown_id_fails() {
        let (_data, _project, store) = setup();
        let err = mark(
            &store,
            "unknown",
            JudgementEdits {
                delivery: Some(Delivery::Failed),
                ..JudgementEdits::default()
            },
        )
        .unwrap_err();
        assert!(
            err.contains("no record") && err.contains("stats.jsonl"),
            "{err}"
        );
    }

    #[test]
    fn mark_running_task_fails() {
        let (_data, project, store) = setup();
        let now = now_secs();
        crate::stats::append(
            &stats_path(store.stats_path().parent().unwrap()),
            &record(project.path(), "t1", TaskStatus::Success, now),
        )
        .unwrap();
        store
            .save(&state("t1", project.path(), TaskStatus::Running, now))
            .unwrap();
        let err = mark(
            &store,
            "t1",
            JudgementEdits {
                delivery: Some(Delivery::Failed),
                ..JudgementEdits::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("still running"), "{err}");
    }

    #[test]
    fn mark_works_after_the_project_is_deleted() {
        let (_data, project, store) = setup();
        let now = now_secs();
        crate::stats::append(
            &stats_path(store.stats_path().parent().unwrap()),
            &record(project.path(), "t1", TaskStatus::Success, now),
        )
        .unwrap();
        store
            .save(&state("t1", project.path(), TaskStatus::Success, now))
            .unwrap();
        let root = project.path().to_path_buf();
        drop(project);
        assert!(!root.exists());
        let correction = mark(
            &store,
            "t1",
            JudgementEdits {
                delivery: Some(Delivery::Independent),
                shortfall_cause: Some(ShortfallCause::ModelLimit),
                delegate_again: Some(DelegateAgain::Split),
                ..JudgementEdits::default()
            },
        )
        .unwrap();
        assert_eq!(correction.delivery, Some(Delivery::Independent));
        assert_eq!(correction.shortfall_cause, Some(ShortfallCause::ModelLimit));
        assert_eq!(correction.delegate_again, Some(DelegateAgain::Split));
    }

    #[test]
    fn an_old_unfinished_task_can_be_marked() {
        let (_data, project, store) = setup();
        let now = now_secs();
        crate::stats::append(
            &stats_path(store.stats_path().parent().unwrap()),
            &record(project.path(), "t1", TaskStatus::Success, now),
        )
        .unwrap();
        store
            .save(&state(
                "t1",
                project.path(),
                TaskStatus::Running,
                now.saturating_sub(3600),
            ))
            .unwrap();
        assert!(
            mark(
                &store,
                "t1",
                JudgementEdits {
                    delivery: Some(Delivery::Partial),
                    ..JudgementEdits::default()
                }
            )
            .is_ok()
        );
    }
}
