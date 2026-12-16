//! The `handdown` skill: typing its name asks the cloud agent to delegate the task.

/// In every file written here. A file of the same name without it is the user's own.
const MARKER: &str = "handdown:skill";

pub fn is_ours(text: &str) -> bool {
    text.contains(MARKER)
}

/// `SKILL.md`. `manual_only` adds Claude Code's field that keeps the model from using the
/// skill on its own; other clients do not read it.
pub fn skill_md(manual_only: bool) -> String {
    let manual = if manual_only {
        "disable-model-invocation: true\n"
    } else {
        ""
    };
    format!(
        "---
name: handdown
description: Hand this task to the local model. Use only when the user asks for this skill by name.
{manual}---

<!-- {MARKER}: written by `handdown init` and rewritten by it; `handdown uninit` removes it -->

This project has handdown set up. Use handdown's `delegate_task` to hand the implementation
to the local model, then check the result and make sure verification passes.

The task is what the user wrote along with this skill. If they wrote nothing, it is what you
have just been discussing; ask if that is not clear.
"
    )
}

/// `agents/openai.yaml`: Codex's way to say "only when the user names it".
pub fn codex_policy() -> String {
    format!(
        "# {MARKER}
policy:
  allow_implicit_invocation: false
"
    )
}
