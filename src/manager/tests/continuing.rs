use super::*;
use crate::manager::request::DEFAULT_CONTINUE;

#[tokio::test]
async fn continue_records_a_second_run() {
    let mut script = edit_and_finish();
    script.extend([
        edit_turn("bye", "again"),
        tool_turn("finish", json!({"summary": "ok"})),
    ]);
    let e = env(Arc::new(ScriptedBackend::new(script)));
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    e.mgr.continue_task(cont(&id, None)).await.unwrap();
    let second = e.mgr.wait(&id, 5).await.unwrap();
    assert_eq!(second.status, TaskStatus::Success);

    let path = crate::stats::record::stats_path(e._data.path());
    let (records, skipped) = crate::stats::record::load(&path).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(
        records.iter().map(|r| r.run).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(records.iter().all(|r| r.id == id));
    let task_dir = e.store.task_dir(&id).unwrap();
    let r1 = std::fs::read_to_string(task_dir.join("report-1.txt")).unwrap();
    let r2 = std::fs::read_to_string(task_dir.join("report-2.txt")).unwrap();
    assert_ne!(r1, r2);
    assert_eq!(r2, second.report.unwrap());
}

#[tokio::test]
async fn continued_records_carry_task_kind_and_cumulative_rust_changes() {
    let rust_edit = |old: &str, new: &str| {
        tool_turn(
            "edit_file",
            json!({"path": "src/lib.rs", "old_text": old, "new_text": new}),
        )
    };
    let e = env(Arc::new(ScriptedBackend::new(vec![
        rust_edit("fn value() {}", "fn value() {\n    1\n}"),
        tool_turn("finish", json!({"summary": "first"})),
        rust_edit("    1", "    1\n    2"),
        tool_turn("finish", json!({"summary": "second"})),
    ])));
    let p = git_project();
    std::fs::write(p.path().join("src/lib.rs"), "fn value() {}\n").unwrap();
    let id = e
        .mgr
        .delegate(DelegateRequest {
            task_type: Some(crate::stats::TaskType::RefactorFix),
            size: Some(crate::stats::TaskSize::Small),
            ..req(p.path())
        })
        .await
        .unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    e.mgr.continue_task(cont(&id, None)).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );

    let path = crate::stats::record::stats_path(e._data.path());
    let (records, skipped) = crate::stats::record::load(&path).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_eq!(record.task_type, Some(crate::stats::TaskType::RefactorFix));
        assert_eq!(record.size, Some(crate::stats::TaskSize::Small));
        assert_eq!(record.language.as_deref(), Some("rust"));
        assert_eq!(record.files, Some(1));
    }
    assert_eq!(records[0].lines_added, Some(3));
    assert_eq!(records[0].lines_removed, Some(1));
    assert_eq!(records[1].lines_added, Some(4));
    assert_eq!(records[1].lines_removed, Some(1));
}

#[tokio::test]
async fn files_only_a_command_changed_are_not_counted() {
    let command = if cfg!(windows) {
        "echo generated>generated.rs"
    } else {
        "echo generated > generated.rs"
    };
    let e = env(Arc::new(ScriptedBackend::new(vec![
        tool_turn("run_command", json!({"name": "generate"})),
        tool_turn("finish", json!({"summary": "done"})),
    ])));
    let p = git_project();
    let config = if cfg!(windows) {
        format!("[commands]\ngenerate = \"{command}\"\n")
    } else {
        format!("[commands]\ngenerate = '{command}'\n")
    };
    std::fs::write(p.path().join(".handdown.toml"), config).unwrap();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );

    let path = crate::stats::record::stats_path(e._data.path());
    let (records, skipped) = crate::stats::record::load(&path).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].files, Some(0));
    assert_eq!(records[0].lines_added, Some(0));
    assert_eq!(records[0].lines_removed, Some(0));
    assert_eq!(records[0].language, None);
}

#[tokio::test]
async fn continue_gave_up_task_to_success() {
    let b = Arc::new(ScriptedBackend::new(vec![
        tool_turn("read_file", json!({"path": "src/a.txt"})),
        // Running out of tool calls costs one more, tool-less turn: it asks what is left.
        text_turn("Done: read the file.\nNot done: the edit."),
        edit_turn("hello", "bye"),
        tool_turn("finish", json!({"summary": "done"})),
    ]));
    let e = env(b.clone());
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    let first = e.mgr.wait(&id, 5).await.unwrap();
    assert_eq!(first.status, TaskStatus::GaveUp);

    let again = e.mgr.continue_task(cont(&id, Some(5))).await.unwrap();
    assert_eq!(again, id);
    let second = e.mgr.wait(&id, 5).await.unwrap();
    assert_eq!(second.status, TaskStatus::Success, "{:?}", second.report);
    let report = second.report.unwrap();
    assert!(report.contains("run: 2"), "{report}");
    assert_eq!(second.runs, 2);
    // Request 1 is the tool-less "what is left" turn that ended run 1; the second run's first
    // request is the one after it: the first run's conversation plus the instruction, and
    // without that extra question (it is never saved).
    let reqs = b.requests();
    assert_eq!(&reqs[2][..reqs[0].len()], &reqs[0][..]);
    assert_eq!(
        reqs[2].len(),
        5,
        "history of run 1 (4 messages) + the instruction"
    );
    assert_eq!(
        reqs[2].last().unwrap().content.as_deref(),
        Some(DEFAULT_CONTINUE)
    );
    assert!(
        !reqs[2]
            .iter()
            .any(|m| m.content.as_deref() == Some(crate::harness::ACCOUNT_REQUEST))
    );
}

#[tokio::test]
async fn continue_success_task_is_allowed() {
    let mut script = edit_and_finish();
    script.extend([
        edit_turn("bye", "again"),
        tool_turn("finish", json!({"summary": "ok"})),
    ]);
    let e = env(Arc::new(ScriptedBackend::new(script)));
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    e.mgr.continue_task(cont(&id, None)).await.unwrap();
    let s = e.mgr.wait(&id, 5).await.unwrap();
    assert_eq!(s.status, TaskStatus::Success);
    assert_eq!(
        std::fs::read_to_string(p.path().join("src/a.txt")).unwrap(),
        "again\n"
    );
}

#[tokio::test]
async fn continue_running_task_is_refused() {
    let b = Arc::new(ScriptedBackend::new(edit_and_finish()).with_delay(Duration::from_secs(1)));
    let e = env(b);
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    let err = e.mgr.continue_task(cont(&id, None)).await.unwrap_err();
    assert!(err.contains("still"), "{err}");
}

#[tokio::test]
async fn continue_without_history_is_refused() {
    let e = env(Arc::new(ScriptedBackend::new(vec![])));
    let p = git_project();
    e.store
        .save(&TaskState {
            id: "old9".into(),
            project_root: p.path().into(),
            task: "x".into(),
            status: TaskStatus::GaveUp,
            report: Some("r".into()),
            pid: 1,
            created_at: 0,
            heartbeat_at: 0,
            progress: None,
            runs: 1,
            task_type: None,
            size: None,
        })
        .unwrap();
    let err = e.mgr.continue_task(cont("old9", None)).await.unwrap_err();
    assert!(err.contains("nothing to continue"), "{err}");
    assert!(e.mgr.continue_task(cont("nope", None)).await.is_err());
}

#[tokio::test]
async fn continue_finished_task_of_another_process() {
    let a = env(Arc::new(ScriptedBackend::new(vec![tool_turn(
        "read_file",
        json!({"path": "src/a.txt"}),
    )])));
    let p = git_project();
    let id = a.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(a.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);

    let data = tempfile::tempdir().unwrap();
    let other_store = TaskStore::new(data.path())
        .unwrap()
        .with_search_from(p.path());
    let b = TaskManager::new_with_hardware(
        Arc::new(ScriptedBackend::new(vec![
            edit_turn("hello", "bye"),
            tool_turn("finish", json!({"summary": "done"})),
        ])),
        Config::default(),
        other_store,
        CodegraphPool::new(None),
        data.path().join("logs"),
        crate::hardware::Hardware::default(),
    );
    b.continue_task(cont(&id, Some(5))).await.unwrap();
    assert_eq!(b.wait(&id, 5).await.unwrap().status, TaskStatus::Success);
}

#[tokio::test]
async fn continue_clamps_extra_tool_calls() {
    // Distinct arguments, so these are not "the same call" over and over.
    let reads: Vec<_> = (0..170)
        .map(|i| {
            tool_turn(
                "read_file",
                json!({"path": "src/a.txt", "start_line": i + 1}),
            )
        })
        .collect();
    let e = env(Arc::new(ScriptedBackend::new(reads)));
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    e.mgr.wait(&id, 5).await.unwrap();
    e.mgr.continue_task(cont(&id, Some(1000))).await.unwrap();
    let s = e.mgr.wait(&id, 20).await.unwrap();
    let report = s.report.unwrap();
    assert!(report.contains("160/160 tool calls"), "{report}");
}

/// A delete in run 1 and a continue: revert still goes back to the original file.
#[tokio::test]
async fn continue_after_delete_keeps_one_baseline() {
    let e = env(Arc::new(ScriptedBackend::new(vec![
        tool_turn("delete_file", json!({"path": "src/a.txt"})),
        tool_turn(
            "create_file",
            json!({"path": "src/a.txt", "content": "again
"}),
        ),
        tool_turn("finish", json!({"summary": "done"})),
    ])));
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    assert!(!p.path().join("src/a.txt").exists());
    e.mgr.continue_task(cont(&id, Some(5))).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    let r = e.mgr.revert(&id, false).unwrap();
    assert_eq!(r.restored, vec!["src/a.txt".to_string()], "{r:?}");
    assert_eq!(
        std::fs::read_to_string(p.path().join("src/a.txt")).unwrap(),
        "hello
"
    );
}

/// Review focus 6: two continues, then revert goes back to before the first run.
#[tokio::test]
async fn revert_after_two_continues_restores_the_original() {
    let e = env(Arc::new(ScriptedBackend::new(vec![
        edit_turn("hello", "one"),
        text_turn("Done: first edit."),
        edit_turn("one", "two"),
        text_turn("Done: second edit."),
        edit_turn("two", "three"),
        tool_turn("finish", json!({"summary": "done"})),
    ])));
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    e.mgr.continue_task(cont(&id, Some(1))).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    e.mgr.continue_task(cont(&id, Some(5))).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    assert_eq!(
        std::fs::read_to_string(p.path().join("src/a.txt")).unwrap(),
        "three\n"
    );
    let r = e.mgr.revert(&id, false).unwrap();
    assert_eq!(r.restored, vec!["src/a.txt".to_string()], "{r:?}");
    assert_eq!(
        std::fs::read_to_string(p.path().join("src/a.txt")).unwrap(),
        "hello\n"
    );
}

#[tokio::test]
async fn concurrent_continue_runs_only_once() {
    let e = env(Arc::new(
        ScriptedBackend::new(vec![
            tool_turn("read_file", json!({"path": "src/a.txt"})),
            tool_turn("finish", json!({"summary": "done"})),
        ])
        .with_delay(Duration::from_millis(300)),
    ));
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    e.mgr.wait(&id, 5).await.unwrap();
    let (a, b) = tokio::join!(
        e.mgr.continue_task(cont(&id, None)),
        e.mgr.continue_task(cont(&id, None))
    );
    assert_eq!(a.is_ok() as u8 + b.is_ok() as u8, 1, "{a:?} {b:?}");
}

#[tokio::test]
async fn continue_is_refused_when_another_session_claimed_the_run() {
    let e = env(Arc::new(ScriptedBackend::new(vec![tool_turn(
        "read_file",
        json!({"path": "src/a.txt"}),
    )])));
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    // Another session got to run 2 first.
    assert!(e.store.claim_run(&id, 2).unwrap());
    let err = e.mgr.continue_task(cont(&id, None)).await.unwrap_err();
    assert!(err.contains("already being continued"), "{err}");
}

#[tokio::test]
async fn answering_a_question_continues_the_task() {
    let b = Arc::new(ScriptedBackend::new(vec![
        tool_turn("ask_cloud", json!({"question": "which?"})),
        tool_turn("finish", json!({"summary": "ok"})),
    ]));
    let e = env(b.clone());
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::NeedsInput
    );
    let answer = |instruction: Option<&str>| ContinueRequest {
        task_id: id.clone(),
        instruction: instruction.map(String::from),
        extra_tool_calls: None,
    };
    for blank in [None, Some("  ")] {
        let err = e.mgr.continue_task(answer(blank)).await.unwrap_err();
        assert!(err.contains("waiting for an answer"), "{err}");
    }
    assert_eq!(
        e.mgr.wait(&id, 0).await.unwrap().status,
        TaskStatus::NeedsInput
    );
    e.mgr.continue_task(answer(Some("use A"))).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    let sent = b
        .requests()
        .last()
        .unwrap()
        .last()
        .unwrap()
        .content
        .clone()
        .unwrap();
    assert!(
        sent.starts_with("Answer to your question:\nuse A"),
        "{sent}"
    );
    assert!(sent.contains("re-read"), "{sent}");
}

#[tokio::test]
async fn an_answer_lost_in_the_queue_is_asked_for_again() {
    let b = Arc::new(
        ScriptedBackend::new(vec![
            tool_turn("ask_cloud", json!({"question": "which?"})),
            tool_turn("finish", json!({"summary": "other"})),
            tool_turn("finish", json!({"summary": "ok"})),
        ])
        .with_delay(Duration::from_millis(500)),
    );
    let e = env(b.clone());
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::NeedsInput
    );
    let answer = |instruction: Option<&str>| ContinueRequest {
        task_id: id.clone(),
        instruction: instruction.map(String::from),
        extra_tool_calls: None,
    };
    // The continue waits behind another task of the project and is cancelled there.
    let other = e.mgr.delegate(req(p.path())).await.unwrap();
    e.mgr.continue_task(answer(Some("use A"))).await.unwrap();
    e.mgr.cancel(&id).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Cancelled
    );
    e.mgr.wait(&other, 5).await.unwrap();

    let err = e.mgr.continue_task(answer(None)).await.unwrap_err();
    assert!(err.contains("waiting for an answer"), "{err}");
    e.mgr.continue_task(answer(Some("use A"))).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    let sent = b.requests().last().unwrap().last().unwrap().clone();
    assert!(
        sent.content
            .unwrap()
            .starts_with("Answer to your question:\nuse A")
    );
}

#[tokio::test]
async fn a_paused_task_is_listed_until_it_is_answered() {
    let b = Arc::new(ScriptedBackend::new(vec![
        tool_turn("ask_cloud", json!({"question": "which?"})),
        tool_turn("finish", json!({"summary": "ok"})),
    ]));
    let e = env(b.clone());
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    e.mgr.wait(&id, 5).await.unwrap();
    let paused: Vec<String> = e.mgr.paused().into_iter().map(|s| s.id).collect();
    assert_eq!(paused, std::slice::from_ref(&id));
    assert!(e.mgr.active().is_empty());
    e.mgr
        .continue_task(ContinueRequest {
            task_id: id.clone(),
            instruction: Some("use A".into()),
            extra_tool_calls: None,
        })
        .await
        .unwrap();
    e.mgr.wait(&id, 5).await.unwrap();
    assert!(e.mgr.paused().is_empty());
}
