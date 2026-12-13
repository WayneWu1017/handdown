//! The project's `screenshot` setting, from `.llm-bridge.toml` to the judge.

use super::*;
use crate::testing::Looked;

/// Copies `src/a.txt` into the screenshot folder as `page.png`, so the screen is "changed"
/// whenever the model edits `hello` to `bye`.
fn shots_cmd() -> &'static str {
    if cfg!(windows) {
        r#"copy src\a.txt "%LLM_BRIDGE_SHOTS%\page.png" >nul"#
    } else {
        r#"cp src/a.txt "$LLM_BRIDGE_SHOTS/page.png""#
    }
}

/// The project config that gives the task the screenshot command above.
fn shots_toml() -> String {
    format!("screenshot = '{}'\n", shots_cmd())
}

/// The text of the first part of a `look` request: the judge's prompt.
fn prompt(look: &[Looked]) -> String {
    match look.first() {
        Some(Looked::Text(t)) => t.clone(),
        other => panic!("no text prompt in the look: {other:?}"),
    }
}

fn looks(b: &ScriptedBackend) -> Vec<Vec<Looked>> {
    b.looked.lock().unwrap().clone()
}

fn with_reasoning(mut r: DelegateRequest, reasoning: &str) -> DelegateRequest {
    r.reasoning = Some(reasoning.into());
    r
}

fn cont_with(id: &str, instruction: Option<&str>, extra: Option<u32>) -> ContinueRequest {
    ContinueRequest {
        task_id: id.into(),
        instruction: instruction.map(String::from),
        extra_tool_calls: extra,
    }
}

/// The setting reaches the task: the judge's prompt carries the task's text, and the judging
/// request goes at `medium`, whatever reasoning level the task itself asked for.
#[tokio::test]
async fn screenshot_setting_reaches_the_judge() {
    let b = Arc::new(
        ScriptedBackend::new(vec![
            tool_turn(
                "edit_file",
                json!({"path": "src/a.txt", "old_text": "hello", "new_text": "bye"}),
            ),
            tool_turn("finish", json!({"summary": "done"})),
        ])
        .with_looks(vec![text_turn("OK")]),
    );
    let e = env(b.clone());
    let p = git_project();
    std::fs::write(p.path().join(".llm-bridge.toml"), shots_toml()).unwrap();
    let id = e
        .mgr
        .delegate(with_reasoning(req(p.path()), "low"))
        .await
        .unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    let looked = looks(&b);
    assert_eq!(looked.len(), 1, "{looked:?}");
    let prompt = prompt(&looked[0]);
    assert!(prompt.contains("change hello"), "{prompt}");
    // The task asked for `low`; the judge still goes at `medium`.
    assert_eq!(
        *b.look_efforts.lock().unwrap(),
        vec![Some("medium".to_string())]
    );
}

/// Two continues with their own instructions: the judge's prompt carries both, and both
/// were saved.
#[tokio::test]
async fn continue_instructions_reach_the_judge() {
    let b = Arc::new(
        ScriptedBackend::new(vec![
            edit_turn("hello", "one"),
            text_turn("Done: the first edit."),
            edit_turn("one", "two"),
            text_turn("Done: the second edit."),
            edit_turn("two", "three"),
            tool_turn("finish", json!({"summary": "done"})),
        ])
        .with_looks(vec![text_turn("OK"), text_turn("OK"), text_turn("OK")]),
    );
    let e = env(b.clone());
    let p = git_project();
    std::fs::write(p.path().join(".llm-bridge.toml"), shots_toml()).unwrap();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    e.mgr
        .continue_task(cont_with(&id, Some("keep the header"), Some(1)))
        .await
        .unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    e.mgr
        .continue_task(cont_with(&id, Some("and the footer"), Some(5)))
        .await
        .unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    let looked = looks(&b);
    // Runs 1 and 2 gave up with nothing to verify, so only the finish of run 3 was checked.
    assert_eq!(looked.len(), 1, "{looked:?}");
    let prompt = prompt(&looked[0]);
    assert!(prompt.contains("keep the header"), "{prompt}");
    assert!(prompt.contains("and the footer"), "{prompt}");
    let saved = e.store.load_input(&id).unwrap().unwrap();
    assert_eq!(
        saved.instructions,
        vec!["keep the header", "and the footer"]
    );
}

/// An `input.json` written before `instructions` existed still loads.
#[tokio::test]
async fn old_saved_input_without_instructions_loads() {
    let b = Arc::new(ScriptedBackend::new(vec![tool_turn(
        "read_file",
        json!({"path": "src/a.txt"}),
    )]));
    let e = env(b);
    let p = git_project();
    let id = e.mgr.delegate(limited(p.path(), 1)).await.unwrap();
    assert_eq!(e.mgr.wait(&id, 5).await.unwrap().status, TaskStatus::GaveUp);
    let file = p.path().join(format!(".llm-bridge/tasks/{id}/input.json"));
    let mut text: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    text.as_object_mut().unwrap().remove("instructions");
    std::fs::write(&file, text.to_string()).unwrap();
    let loaded = e.store.load_input(&id).unwrap().unwrap();
    assert!(loaded.instructions.is_empty());
}

/// No `screenshot` setting: no baseline, no judging, whatever the model edits.
#[tokio::test]
async fn no_screenshot_setting_never_looks() {
    let b = Arc::new(
        ScriptedBackend::new(vec![
            edit_turn("hello", "bye"),
            tool_turn("finish", json!({"summary": "done"})),
        ])
        .with_looks(vec![text_turn("OK")]),
    );
    let e = env(b.clone());
    let p = git_project();
    let id = e.mgr.delegate(req(p.path())).await.unwrap();
    assert_eq!(
        e.mgr.wait(&id, 5).await.unwrap().status,
        TaskStatus::Success
    );
    assert!(looks(&b).is_empty(), "{:?}", looks(&b));
    assert!(
        !p.path()
            .join(format!(".llm-bridge/tasks/{id}/shots"))
            .exists(),
        "a baseline was taken without a screenshot setting"
    );
}
