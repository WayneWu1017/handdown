//! The tools the local model can call: their definitions and their dispatch.

use serde_json::json;

use crate::codegraph::{self};
use crate::llm::ToolDef;
use crate::tools::glob::glob;
use crate::tools::grep::grep;
use crate::tools::read::{list_dir, read_file};
use crate::tools::truncate_output;
use crate::tools::write::{
    FileEdit, MoveLines, create_file, delete_file, edit_files, move_file, move_lines,
};

use super::run::Run;
use super::todo::{parse_todos, render_todos};

/// Definitions of the built-in file tools plus `finish`.
pub fn local_tool_defs(has_deps: bool) -> Vec<ToolDef> {
    // Offered only when this project has dependency sources on this machine.
    let dep = |hint: &'static str| if has_deps { hint } else { "" };
    let def = |name: &str, description: &str, parameters: serde_json::Value| ToolDef {
        name: name.into(),
        description: description.into(),
        parameters,
    };
    vec![
        def(
            "read_file",
            "Read a text file with line numbers (max 400 lines per call). Files over 256 KiB need start_line/end_line; find the part with grep first.",
            json!({"type": "object", "properties": {
                "path": {"type": "string", "description": format!("Path relative to the repository root{}", dep(", or dep:<package>/<path> for a dependency's source"))},
                "start_line": {"type": "integer", "description": "First line to show (1-based)"},
                "end_line": {"type": "integer", "description": "Last line to show (inclusive)"}
            }, "required": ["path"]}),
        ),
        def(
            "list_dir",
            "List one directory level (respects .gitignore). Directories end with /.",
            json!({"type": "object", "properties": {
                "path": {"type": "string", "description": format!("Directory relative to the root; default .{}", dep(", or \"dep:\" to list the dependencies"))}
            }}),
        ),
        def(
            "grep",
            "Search file contents with a regex (respects .gitignore). Returns path:line: text.",
            json!({"type": "object", "properties": {
                "pattern": {"type": "string", "description": "Regular expression"},
                "path": {"type": "string", "description": format!("Limit to this file or directory{}", dep(", or dep:<package> to search a dependency"))},
                "glob": {"type": "string", "description": "Only files matching this glob, e.g. *.rs"}
            }, "required": ["pattern"]}),
        ),
        def(
            "glob",
            "Find files by name with a glob (respects .gitignore), e.g. \"**/*.test.ts\". A pattern without / matches at any depth; limit the directory with path.",
            json!({"type": "object", "properties": {
                "pattern": {"type": "string", "description": "Glob pattern, e.g. \"*.rs\" or \"src/**/Button*\""},
                "path": {"type": "string", "description": format!("Limit to this directory{}", dep(", or dep:<package> to search a dependency"))}
            }, "required": ["pattern"]}),
        ),
        def(
            "edit_file",
            "Replace text in a file or in several files: old_text + new_text for one change, or edits [{old_text, new_text}, ...] for up to 50 changes in one or more files (applied in order, all or nothing; each old_text must match exactly once at that point, after the earlier edits, unless replace_all is set). An edits item without path uses the top-level path.",
            json!({"type": "object", "properties": {
                "path": {"type": "string", "description": "The file, or the file for every edits item without its own path"},
                "old_text": {"type": "string", "description": "Exact current text, copied without line numbers"},
                "new_text": {"type": "string", "description": "Replacement text"},
                "replace_all": {"type": "boolean", "description": "Replace every occurrence of old_text in the file, not just one (also inside longer words)"},
                "edits": {"type": "array", "items": {"type": "object", "properties": {
                    "path": {"type": "string", "description": "The file for this item; without it the top-level path is used"},
                    "old_text": {"type": "string"},
                    "new_text": {"type": "string"},
                    "replace_all": {"type": "boolean", "description": "Replace every occurrence of this old_text in its file"}
                }, "required": ["old_text", "new_text"]}}
            }}),
        ),
        def(
            "create_file",
            "Create a new file (fails if it already exists).",
            json!({"type": "object", "properties": {
                "path": {"type": "string"},
                "content": {"type": "string"}
            }, "required": ["path", "content"]}),
        ),
        def(
            "delete_file",
            "Delete one file. It can be restored by revert_task. Directories are not supported.",
            json!({"type": "object", "properties": {
                "path": {"type": "string"}
            }, "required": ["path"]}),
        ),
        def(
            "move_file",
            "Move or rename one file. 'to' must not exist. Imports and references are not updated: grep for the old path afterwards.",
            json!({"type": "object", "properties": {
                "from": {"type": "string"},
                "to": {"type": "string"}
            }, "required": ["from", "to"]}),
        ),
        def(
            "move_lines",
            "Cut lines start_line..end_line out of `from` and paste them into `to` (created when missing; at_line = insert before that line, omitted = append). \
Use it to move a block between files instead of retyping it. first_line/last_line must be the exact text of the first and last moved line (they guard against a stale line number). \
Imports and references are not updated: grep afterwards.",
            json!({"type": "object", "properties": {
                "from": {"type": "string", "description": "The file the lines are cut from (must exist)"},
                "start_line": {"type": "integer", "description": "First line to move (1-based, inclusive, same numbering as read_file)"},
                "end_line": {"type": "integer", "description": "Last line to move (1-based, inclusive)"},
                "first_line": {"type": "string", "description": "The exact text of line start_line, without line numbers and without the line break (a mismatch is refused)"},
                "last_line": {"type": "string", "description": "The exact text of line end_line, without line numbers and without the line break (a mismatch is refused)"},
                "to": {"type": "string", "description": "The file the lines are pasted into; created when it does not exist"},
                "at_line": {"type": "integer", "description": "The moved block becomes lines at_line.. of to, inserted before the old line at_line; omitted = append at the end"}
            }, "required": ["from", "start_line", "end_line", "first_line", "last_line", "to"]}),
        ),
        def(
            "todo_write",
            "Keep a checklist for a task with 3 or more steps. Send the whole list every time; mark items pending, in_progress or completed and update it after each finished step. Do not use it for one- or two-step tasks.",
            json!({"type": "object", "properties": {
                "todos": {"type": "array", "items": {"type": "object", "properties": {
                    "content": {"type": "string"},
                    "status": {"type": "string", "enum": ["pending", "in_progress", "completed"]}
                }, "required": ["content", "status"]}}
            }, "required": ["todos"]}),
        ),
        def(
            "finish",
            "Call when the task is complete. The project's verify command may run afterwards.",
            json!({"type": "object", "properties": {
                "summary": {"type": "string", "description": "2-4 sentences: what changed and what to double-check"}
            }, "required": ["summary"]}),
        ),
    ]
}

/// Definition of the `ask_cloud` tool: one question, paused until the answer arrives.
pub fn ask_cloud_tool_def() -> ToolDef {
    ToolDef {
        name: "ask_cloud".into(),
        description: "Pause the task and ask the cloud agent that gave it to you one question. \
Look in the repository first. Ask only when the answer is not there and a wrong guess would \
waste the work, such as a decision about behaviour that the task leaves open. The task stops \
until the answer arrives, and you have very few questions."
            .into(),
        parameters: json!({"type": "object", "properties": {
            "question": {"type": "string", "description": "The one question to ask"}
        }, "required": ["question"]}),
    }
}

/// Definition of the `run_check` tool: no parameters, the command comes from the project.
pub fn check_tool_def() -> ToolDef {
    ToolDef {
        name: "run_check".into(),
        description: "Run the project's quick check (build / type-check) and show the errors. \
Use it after a batch of edits, before finish. It does not replace finish."
            .into(),
        parameters: json!({"type": "object", "properties": {}}),
    }
}

/// Definition of the `run_command` tool: a named command detected from the project,
/// `listing` is what [`crate::commands::listing`] shows.
pub fn command_tool_def(listing: &str) -> ToolDef {
    ToolDef {
        name: "run_command".into(),
        description: format!(
            "Run one of the project's named commands and show its output. Use it after you \
changed files, for example to format or to test. You cannot run any other command. \
`format`, and any command that runs with --fix or --write, keeps its changes only to files \
you changed. Available:\n{listing}"
        ),
        parameters: json!({"type": "object", "properties": {
            "name": {"type": "string", "description": "The command's name"},
            "dir": {"type": "string", "description": "Directory of the command; default ."},
            "filter": {"type": "string", "description": "Filter for commands that have a filter version"}
        }, "required": ["name"]}),
    }
}

impl Run {
    /// Run one non-finish tool; every failure becomes an `Error: …` string for the model.
    pub(super) async fn dispatch(&mut self, name: &str, raw_args: &str) -> String {
        let args: serde_json::Value = match serde_json::from_str(raw_args) {
            Ok(v @ serde_json::Value::Object(_)) => v,
            Ok(_) => return "Error: arguments must be a JSON object".into(),
            Err(e) => return format!("Error: arguments are not valid JSON ({e})"),
        };
        let result = match name {
            "read_file" => arg(&args, "path").and_then(|p| {
                read_file(
                    &self.sb,
                    p,
                    opt_usize(&args, "start_line"),
                    opt_usize(&args, "end_line"),
                )
                .map_err(|e| e.to_string())
            }),
            "list_dir" => {
                list_dir(&self.sb, opt_str(&args, "path").unwrap_or(".")).map_err(|e| e.to_string())
            }
            "grep" => arg(&args, "pattern").and_then(|pat| {
                grep(
                    &self.sb,
                    pat,
                    opt_str(&args, "path"),
                    opt_str(&args, "glob"),
                )
                .map_err(|e| e.to_string())
            }),
            "glob" => arg(&args, "pattern").and_then(|pat| {
                glob(&self.sb, pat, opt_str(&args, "path")).map_err(|e| e.to_string())
            }),
            "edit_file" => edit_args(&args).and_then(|edits| {
                edit_files(&self.sb, &self.rec, &edits).map_err(|e| e.to_string())
            }),
            "create_file" => (|| {
                let (p, content) = (arg(&args, "path")?, arg(&args, "content")?);
                create_file(&self.sb, &self.rec, p, content).map_err(|e| e.to_string())
            })(),
            "delete_file" => arg(&args, "path")
                .and_then(|p| delete_file(&self.sb, &self.rec, p).map_err(|e| e.to_string())),
            "move_file" => (|| {
                let (from, to) = (arg(&args, "from")?, arg(&args, "to")?);
                move_file(&self.sb, &self.rec, from, to).map_err(|e| e.to_string())
            })(),
            "move_lines" => (|| {
                let from = arg(&args, "from")?.to_string();
                let to = arg(&args, "to")?.to_string();
                let first_line = arg(&args, "first_line")?.to_string();
                let last_line = arg(&args, "last_line")?.to_string();
                let start_line = num(&args, "start_line")?;
                let end_line = num(&args, "end_line")?;
                let at_line = match args.get("at_line") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(_) => Some(num(&args, "at_line")?),
                };
                move_lines(
                    &self.sb,
                    &self.rec,
                    &MoveLines {
                        from,
                        start_line,
                        end_line,
                        first_line,
                        last_line,
                        to,
                        at_line,
                    },
                )
                .map_err(|e| e.to_string())
            })(),
            "todo_write" => match parse_todos(&args) {
                Ok(parsed) => {
                    self.todos = parsed;
                    Ok(render_todos(&self.todos))
                }
                Err(e) => Err(e),
            },
            other if codegraph::is_codegraph_tool(other) => match &self.codegraph {
                Some(cg) => cg.call(other, args.clone()).await,
                None => Err(format!("unknown tool '{other}'")),
            },
            other => Err(format!(
                "unknown tool '{other}'; available: read_file, list_dir, grep, glob, edit_file, create_file, delete_file, move_file, move_lines, todo_write, finish"
            )),
        };
        match result {
            Ok(text) => truncate_output(text),
            Err(e) => truncate_output(format!("Error: {e}")),
        }
    }
}

/// `name path` when the call has a string `path` argument, else just `name`. `edit_file`
/// without a top-level `path` takes the file names of `edits`: `edit_file a.rs +2 files`.
pub(super) fn tool_label(name: &str, raw_args: &str) -> String {
    let v = match serde_json::from_str::<serde_json::Value>(raw_args).ok() {
        Some(v) => v,
        None => return name.to_string(),
    };
    let path = ["path", "from"]
        .iter()
        .find_map(|k| v.get(*k).and_then(|p| p.as_str()).map(String::from));
    match path {
        Some(p) => format!("{name} {p}"),
        None if name == "edit_file" => {
            // The file names of the `edits` items, without repeats.
            let mut names: Vec<String> = Vec::new();
            if let Some(items) = v.get("edits").and_then(|e| e.as_array()) {
                for item in items {
                    if let Some(p) = item.get("path").and_then(|p| p.as_str())
                        && !names.iter().any(|n| same_spelling(n, p))
                    {
                        names.push(p.to_string());
                    }
                }
            }
            match names.as_slice() {
                [] => name.to_string(),
                [only] => format!("{name} {only}"),
                [first, _] => format!("{name} {first} +1 file"),
                [first, rest @ ..] => format!("{name} {first} +{} files", rest.len()),
            }
        }
        None => name.to_string(),
    }
}

/// `a.rs` and `./a.rs` name the same file (for the label only; no file system access).
fn same_spelling(a: &str, b: &str) -> bool {
    a.trim_start_matches("./") == b.trim_start_matches("./")
}

fn arg<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("missing required string argument '{key}'"))
}

/// The edits of an `edit_file` call: either `old_text` + `new_text`, or `edits`. An item
/// without `path` takes the top-level `path`.
fn edit_args(args: &serde_json::Value) -> Result<Vec<FileEdit>, String> {
    let either = "edit_file needs either old_text and new_text, or edits";
    match args.get("edits") {
        Some(edits) => {
            let extra: Vec<&str> = ["old_text", "new_text", "replace_all"]
                .into_iter()
                .filter(|k| args.get(*k).is_some())
                .collect();
            if !extra.is_empty() {
                return Err(format!(
                    "{either}: do not combine edits with {}",
                    extra.join(" / ")
                ));
            }
            let Some(items) = edits.as_array() else {
                return Err("'edits' must be a list of {old_text, new_text} objects".into());
            };
            if items.is_empty() {
                return Err(
                    "'edits' must not be empty; give at least one {old_text, new_text}".into(),
                );
            }
            let mut out = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                let where_ = format!("edits[{i}]");
                let item = item.as_object().ok_or_else(|| {
                    format!("{where_} must be an object with old_text and new_text")
                })?;
                let text = |k: &str| {
                    item.get(k)
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .ok_or_else(|| format!("{where_} needs a string {k}"))
                };
                out.push(FileEdit {
                    path: match item.get("path").and_then(|v| v.as_str()) {
                        Some(p) => p.to_string(),
                        None => match args.get("path").and_then(|v| v.as_str()) {
                            Some(p) => p.to_string(),
                            None => {
                                return Err(format!(
                                    "{where_} has no path and the call has no top-level path"
                                ));
                            }
                        },
                    },
                    old_text: text("old_text")?,
                    new_text: text("new_text")?,
                    replace_all: opt_bool(item.get("replace_all"), "replace_all", &where_)?
                        .unwrap_or(false),
                });
            }
            Ok(out)
        }
        None => {
            if args.get("old_text").is_none() || args.get("new_text").is_none() {
                return Err(format!("{either}: old_text and new_text are missing"));
            }
            let old = arg(args, "old_text")?;
            let new = arg(args, "new_text")?;
            Ok(vec![FileEdit {
                path: arg(args, "path")?.to_string(),
                old_text: old.to_string(),
                new_text: new.to_string(),
                replace_all: opt_bool(args.get("replace_all"), "replace_all", "edit_file")?
                    .unwrap_or(false),
            }])
        }
    }
}

/// A boolean field; present but not `true` / `false` is an error, not a silent `false`.
fn opt_bool(
    value: Option<&serde_json::Value>,
    key: &str,
    what: &str,
) -> Result<Option<bool>, String> {
    match value {
        None => Ok(None),
        Some(serde_json::Value::Bool(b)) => Ok(Some(*b)),
        Some(v) => Err(format!("{what}: '{key}' must be true or false, not {v}")),
    }
}

fn opt_str<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn opt_usize(args: &serde_json::Value, key: &str) -> Option<usize> {
    args.get(key).and_then(|v| v.as_u64()).map(|n| n as usize)
}

/// A required integer argument; missing or not an integer is an error for the model.
fn num(args: &serde_json::Value, key: &str) -> Result<usize, String> {
    args.get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .ok_or_else(|| format!("'{key}' must be an integer"))
}
