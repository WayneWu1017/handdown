//! End to end: launch the real binary over stdio, drive it with an MCP client,
//! and stand in for Strata with a mock HTTP server.

use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Harness {
    _mock: MockServer,
    _data: tempfile::TempDir,
    project: tempfile::TempDir,
    client: RunningService<rmcp::RoleClient, ()>,
}

fn tool_call_response(id: &str, name: &str, args: serde_json::Value) -> serde_json::Value {
    json!({
        "id": "chatcmpl", "object": "chat.completion", "model": "iq3_s",
        "choices": [{"index": 0, "finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null, "reasoning_content": "thinking",
            "tool_calls": [{"id": id, "type": "function",
                "function": {"name": name, "arguments": args.to_string()}}]
        }}],
        "usage": {"prompt_tokens": 500, "completion_tokens": 20},
        "timings": {"cache_n": 480}
    })
}

async fn start() -> Harness {
    start_with("").await
}

/// `extra_llm`: more `[llm]` lines for the config file (e.g. `server = "ollama"`).
async fn start_with(extra_llm: &str) -> Harness {
    start_full(extra_llm, &["iq3_s"]).await
}

/// Like `start_with`, with the model ids the mock server lists on `/v1/models`.
async fn start_full(extra_llm: &str, listed: &[&str]) -> Harness {
    start_at(extra_llm, listed, false).await
}

/// `in_project`: run the server in the project directory, as a client does. Otherwise it
/// runs in a git repository that was never set up for handdown.
async fn start_at(extra_llm: &str, listed: &[&str], in_project: bool) -> Harness {
    let mock = MockServer::start().await;
    let data: Vec<serde_json::Value> = listed
        .iter()
        .map(|id| json!({"id": id, "object": "model"}))
        .collect();
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list", "data": data
        })))
        .mount(&mock)
        .await;
    // First chat call edits the file, every later one finishes.
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_response(
            "call_1",
            "edit_file",
            json!({"path": "a.txt", "old_text": "hello", "new_text": "bye"}),
        )))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&mock)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_response(
            "call_2",
            "finish",
            json!({"summary": "Changed hello to bye."}),
        )))
        .with_priority(2)
        .mount(&mock)
        .await;

    let data = tempfile::tempdir().unwrap();
    let config = data.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "[llm]\nbase_url = \"{}/v1\"\n{extra_llm}\n\n[codegraph]\ncommand = \"off\"\n",
            mock.uri()
        ),
    )
    .unwrap();

    let project = tempfile::tempdir().unwrap();
    std::fs::create_dir(project.path().join(".git")).unwrap();
    std::fs::write(project.path().join("a.txt"), "hello\n").unwrap();
    std::fs::write(
        project.path().join(".handdown.toml"),
        "verify = \"exit 0\"\n",
    )
    .unwrap();

    std::fs::create_dir(data.path().join(".git")).unwrap();
    let cwd = if in_project {
        project.path()
    } else {
        data.path()
    };
    let cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_handdown")).configure(|c| {
        c.current_dir(cwd)
            .env("HANDDOWN_CONFIG", &config)
            .env("HANDDOWN_DATA_DIR", data.path());
    });
    let client = ().serve(TokioChildProcess::new(cmd).unwrap()).await.unwrap();
    Harness {
        _mock: mock,
        _data: data,
        project,
        client,
    }
}

async fn call(h: &Harness, name: &str, args: serde_json::Value) -> CallToolResult {
    let serde_json::Value::Object(args) = args else {
        panic!("args must be an object")
    };
    h.client
        .call_tool(CallToolRequestParams::new(name.to_string()).with_arguments(args))
        .await
        .unwrap()
}

fn text(r: &CallToolResult) -> String {
    r.content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn task_id(report: &str) -> String {
    report
        .lines()
        .find_map(|l| l.strip_prefix("task: "))
        .expect("task line")
        .to_string()
}

#[tokio::test]
async fn e2e_lists_six_tools() {
    let h = start().await;
    let tools = h.client.list_all_tools().await.unwrap();
    let mut names: Vec<String> = tools.into_iter().map(|t| t.name.to_string()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "await_task",
            "cancel_task",
            "continue_task",
            "delegate_task",
            "handdown_status",
            "report_outcome",
            "revert_task"
        ]
    );
}

#[tokio::test]
async fn e2e_delegate_edits_file_then_revert() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30}),
    )
    .await;
    let report = text(&r);
    assert_ne!(r.is_error, Some(true), "{report}");
    assert!(report.contains("status: success"), "{report}");
    assert!(report.contains("a.txt (+1 -1)"), "{report}");
    assert!(!report.contains("project_root was not given"), "{report}");
    assert!(report.contains("verify: `exit 0` passed"), "{report}");
    assert!(
        !report.contains("thinking"),
        "reasoning must not leak: {report}"
    );
    assert_eq!(
        std::fs::read_to_string(h.project.path().join("a.txt")).unwrap(),
        "bye\n"
    );

    let r = call(&h, "revert_task", json!({"task_id": task_id(&report)})).await;
    assert!(text(&r).contains("restored: a.txt"), "{}", text(&r));
    assert_eq!(
        std::fs::read_to_string(h.project.path().join("a.txt")).unwrap(),
        "hello\n"
    );
}

#[tokio::test]
async fn e2e_report_outcome_records_a_delivery() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30}),
    )
    .await;
    let report = text(&r);
    assert_ne!(r.is_error, Some(true), "{report}");
    let id = task_id(&report);
    let r = call(
        &h,
        "report_outcome",
        json!({"task_id": id, "delivery": "independent"}),
    )
    .await;
    assert_ne!(r.is_error, Some(true), "{}", text(&r));
    let path = handdown::stats::corrections_path(h._data.path());
    let (corrections, _) = handdown::stats::load_corrections(&path).unwrap();
    assert_eq!(corrections.len(), 1);
    assert_eq!(
        corrections[0].delivery,
        Some(handdown::stats::Delivery::Independent)
    );
}

#[tokio::test]
async fn e2e_delegate_without_project_root_uses_the_project_the_server_runs_in() {
    let h = start_at("", &["iq3_s"], true).await;
    let r = call(
        &h,
        "delegate_task",
        json!({"task": "change hello to bye", "wait_secs": 30}),
    )
    .await;
    let report = text(&r);
    assert_ne!(r.is_error, Some(true), "{report}");
    assert!(report.contains("status: success"), "{report}");
    let note = report
        .lines()
        .find(|l| l.contains("project_root was not given"))
        .expect("the caller is told which directory was used");
    let name = h.project.path().file_name().unwrap().to_string_lossy();
    assert!(note.contains(name.as_ref()), "{note}");
    assert_eq!(
        std::fs::read_to_string(h.project.path().join("a.txt")).unwrap(),
        "bye\n"
    );
}

#[tokio::test]
async fn e2e_delegate_without_project_root_is_refused_outside_a_handdown_project() {
    let h = start().await;
    for args in [
        json!({"task": "x"}),
        json!({"task": "x", "project_root": "  "}),
    ] {
        let r = call(&h, "delegate_task", args).await;
        assert_eq!(r.is_error, Some(true), "{}", text(&r));
        assert!(text(&r).contains("pass project_root"), "{}", text(&r));
    }
}

#[tokio::test]
async fn e2e_the_schema_still_asks_for_project_root() {
    let h = start().await;
    let tools = h.client.list_all_tools().await.unwrap();
    let delegate = tools.iter().find(|t| t.name == "delegate_task").unwrap();
    let schema = serde_json::Value::Object((*delegate.input_schema).clone());
    let required = schema["required"].as_array().unwrap();
    assert!(required.contains(&json!("project_root")), "{schema}");
    assert_eq!(
        schema["properties"]["project_root"]["type"], "string",
        "{schema}"
    );
}

#[tokio::test]
async fn e2e_await_after_running() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 0}),
    )
    .await;
    let first = text(&r);
    let id = task_id(&first);
    assert!(
        first.contains(&format!("handdown wait {id}")),
        "running text should offer the background wait: {first}"
    );
    let r = call(&h, "await_task", json!({"task_id": id, "wait_secs": 30})).await;
    assert!(text(&r).contains("status: success"), "{}", text(&r));
}

#[tokio::test]
async fn e2e_non_git_is_tool_error() {
    let h = start().await;
    let d = tempfile::tempdir().unwrap();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": d.path().to_string_lossy(), "task": "x"}),
    )
    .await;
    assert_eq!(r.is_error, Some(true));
    assert!(text(&r).contains("git"), "{}", text(&r));
}

#[tokio::test]
async fn e2e_handdown_status_reports_model() {
    let h = start().await;
    let r = call(&h, "handdown_status", json!({})).await;
    let t = text(&r);
    assert!(t.contains("reachable"), "{t}");
    assert!(t.contains("iq3_s"), "{t}");
    assert!(t.contains("web search: off (no Exa key)"), "{t}");
}

/// The harness has no GPU configured, so the records block says the GPU is unknown and the
/// call still succeeds.
#[tokio::test]
async fn e2e_handdown_status_shows_the_records_block() {
    let h = start().await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    // The machine may or may not have a detectable GPU; either way the block is there.
    assert!(
        t.contains("records: unknown GPU (see handdown models)") || t.contains("records for "),
        "{t}"
    );
}

#[tokio::test]
async fn e2e_handdown_status_shows_what_is_sent() {
    let h = start().await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    assert!(
        t.contains("sends: reasoning_effort=yes, thinking_budget=yes"),
        "{t}"
    );
    let h = start_with("server = \"ollama\"").await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    assert!(
        t.contains("sends: reasoning_effort=no, thinking_budget=no"),
        "{t}"
    );
}

#[tokio::test]
async fn e2e_handdown_status_shows_model_switching() {
    let h = start().await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    assert!(t.contains("model switching: no (server type table)"), "{t}");
    assert!(t.contains("default model: iq3_s"), "{t}");

    let h = start_full(BASALT, &["flash-next", "qwen4"]).await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    assert!(
        t.contains("model switching: yes (server type table)"),
        "{t}"
    );
    assert!(t.contains("default model: flash-next"), "{t}");
    assert!(t.contains("models: flash-next, qwen4"), "{t}");

    let h = start_with(
        "server = \"ollama\"
model_switch = true",
    )
    .await;
    let t = text(&call(&h, "handdown_status", json!({})).await);
    assert!(t.contains("model switching: yes (config override)"), "{t}");
}

#[tokio::test]
async fn e2e_delegate_accepts_new_params() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30,
               "reasoning": "low", "max_tool_calls": 5, "timeout_secs": 120}),
    )
    .await;
    let report = text(&r);
    assert!(report.contains("status: success"), "{report}");
    assert!(report.contains("/5 tool calls"), "{report}");
    assert!(report.contains("reasoning low"), "{report}");
    assert!(report.contains("local model: iq3_s (strata)"), "{report}");
    let bodies = h._mock.received_requests().await.unwrap();
    let chats: Vec<serde_json::Value> = bodies
        .iter()
        .filter(|r| r.url.path().ends_with("/chat/completions"))
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert!(!chats.is_empty());
    for b in chats {
        assert_eq!(b["reasoning_effort"], "low", "{b}");
        assert_eq!(b["stream"], true, "{b}");
    }
}

/// Delegates a task with `reasoning: "low"`; returns the report and every chat request body.
async fn delegate_low(h: &Harness) -> (String, Vec<serde_json::Value>) {
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30,
               "reasoning": "low"}),
    )
    .await;
    let report = text(&r);
    assert!(report.contains("status: success"), "{report}");
    let chats: Vec<serde_json::Value> = h
        ._mock
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path().ends_with("/chat/completions"))
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert!(!chats.is_empty());
    (report, chats)
}

#[tokio::test]
async fn e2e_strata_requests_keep_reasoning_fields() {
    let h = start().await;
    let (_, chats) = delegate_low(&h).await;
    for b in chats {
        assert_eq!(b["model"], "iq3_s", "{b}");
        assert_eq!(b["reasoning_effort"], "low", "{b}");
        assert_eq!(b["thinking_budget"], 4096, "{b}");
    }
}

#[tokio::test]
async fn e2e_strata_request_body_has_exactly_the_old_keys() {
    let h = start().await;
    let (_, chats) = delegate_low(&h).await;
    for b in chats {
        let mut keys: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "messages",
                "model",
                "reasoning_effort",
                "stream",
                "stream_options",
                "thinking_budget",
                "tools"
            ],
            "{b}"
        );
    }
}

#[tokio::test]
async fn e2e_ollama_requests_carry_no_reasoning_fields() {
    let h = start_with("server = \"ollama\"").await;
    let (report, chats) = delegate_low(&h).await;
    assert!(report.contains("reasoning default"), "{report}");
    for b in chats {
        assert!(b.get("reasoning_effort").is_none(), "{b}");
        assert!(b.get("thinking_budget").is_none(), "{b}");
    }
}

#[tokio::test]
async fn e2e_ollama_override_sends_effort_only() {
    let h = start_with("server = \"ollama\"\nsend_reasoning_effort = true").await;
    let (_, chats) = delegate_low(&h).await;
    for b in chats {
        assert_eq!(b["reasoning_effort"], "low", "{b}");
        assert!(b.get("thinking_budget").is_none(), "{b}");
    }
}

#[tokio::test]
async fn e2e_basalt_requests_use_reasoning_budget_tokens() {
    let h = start_with("server = \"basalt\"").await;
    let (_, chats) = delegate_low(&h).await;
    for b in chats {
        assert_eq!(b["reasoning_effort"], "low", "{b}");
        assert_eq!(b["reasoning_budget_tokens"], 4096, "{b}");
        assert!(b.get("thinking_budget").is_none(), "{b}");
    }
}

#[tokio::test]
async fn e2e_other_with_budget_override_still_sends_thinking_budget() {
    let h = start_with(
        "server = \"other\"
send_reasoning_effort = true
send_thinking_budget = true",
    )
    .await;
    let (_, chats) = delegate_low(&h).await;
    for b in chats {
        assert_eq!(b["thinking_budget"], 4096, "{b}");
        assert!(b.get("reasoning_budget_tokens").is_none(), "{b}");
    }
}

const BASALT: &str = "server = \"basalt\"
model = \"flash-next\"";

/// `delegate_task` with a `model`; returns the tool result.
async fn delegate_model(h: &Harness, model: &str) -> CallToolResult {
    let root = h.project.path().to_string_lossy().into_owned();
    call(
        h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30,
               "model": model}),
    )
    .await
}

#[tokio::test]
async fn e2e_basalt_delegate_with_model_uses_it() {
    let h = start_full(BASALT, &["flash-next", "qwen4"]).await;
    let r = delegate_model(&h, "qwen4").await;
    let report = text(&r);
    assert!(report.contains("status: success"), "{report}");
    assert!(report.contains("local model: qwen4 (basalt)"), "{report}");
    let chats: Vec<serde_json::Value> = h
        ._mock
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path().ends_with("/chat/completions"))
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert!(!chats.is_empty());
    for b in chats {
        assert_eq!(b["model"], "qwen4", "{b}");
    }
}

#[tokio::test]
async fn e2e_strata_rejects_a_different_model() {
    let h = start().await;
    let r = delegate_model(&h, "qwen4").await;
    assert_eq!(r.is_error, Some(true));
    assert!(text(&r).contains("strata"), "{}", text(&r));
}

#[tokio::test]
async fn e2e_unlisted_model_error_lists_the_names() {
    let h = start_full(BASALT, &["flash-next", "qwen4"]).await;
    let r = delegate_model(&h, "nope").await;
    assert_eq!(r.is_error, Some(true));
    assert!(text(&r).contains("flash-next, qwen4"), "{}", text(&r));
}

#[tokio::test]
async fn e2e_run_check_reaches_the_model() {
    let h = start().await;
    // The project's verify command is also the fallback for the model's quick check.
    let (report, chats) = delegate_low(&h).await;
    for b in &chats {
        let names: Vec<&str> = b["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"run_check"), "{names:?}");
    }
    // The scripted model never called it, so the report has no checks line.
    assert!(!report.contains("checks:"), "{report}");
}

#[tokio::test]
async fn e2e_cancel_finished_task() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = call(
        &h,
        "delegate_task",
        json!({"project_root": root, "task": "change hello to bye", "wait_secs": 30}),
    )
    .await;
    let id = task_id(&text(&r));
    let r = call(&h, "cancel_task", json!({"task_id": id})).await;
    assert_ne!(r.is_error, Some(true), "{}", text(&r));
    assert!(text(&r).contains("status: success"), "{}", text(&r));
    assert!(text(&r).contains("nothing to cancel"), "{}", text(&r));
}

#[tokio::test]
async fn e2e_rejects_unknown_reasoning_level() {
    let h = start().await;
    let root = h.project.path().to_string_lossy().into_owned();
    let r = h
        .client
        .call_tool(
            CallToolRequestParams::new("delegate_task").with_arguments(
                json!({"project_root": root, "task": "x", "reasoning": "extreme"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        )
        .await;
    let rejected = match r {
        Err(_) => true,
        Ok(res) => res.is_error == Some(true),
    };
    assert!(rejected, "an unknown reasoning level must be refused");
}

#[tokio::test]
async fn e2e_server_texts_tell_what_to_delegate() {
    let h = start().await;
    let info = h
        .client
        .peer_info()
        .expect("initialized")
        .instructions
        .clone()
        .unwrap();
    for word in [
        "a command can check it",
        "needs_input",
        "ask the user first",
        "decisions already made, otherwise",
        "not only that it compiles",
        "`diff:`",
        "instead of running `git diff`",
    ] {
        assert!(info.contains(word), "{word}");
    }
    assert!(!info.contains("clear, local"), "{info}");
    let tools = h.client.list_all_tools().await.unwrap();
    let delegate = tools.iter().find(|t| t.name == "delegate_task").unwrap();
    let description = delegate.description.as_deref().unwrap();
    assert!(
        description.contains("needs much reading or writing"),
        "{description}"
    );
    assert!(
        description.contains("not only that it compiles"),
        "{description}"
    );
    assert!(
        description.contains("verify command can check"),
        "{description}"
    );
    let schema = serde_json::to_string(&delegate.input_schema).unwrap();
    assert!(
        schema.contains("do not wrap it in another shell"),
        "{schema}"
    );
}
