# What can go wrong when you delegate?

[Benchmarks](../benchmarks.md) · [Field reports](real-world.md) · [Verification and configuration](../usage.md#configuration)

A green check answers one question. Did the configured command pass? To decide whether to accept a change, also ask which behavior the command exercised, who wrote the assertions and what the local model left unfinished.

## Changes that passed but were wrong

| What happened | What to check before accepting |
| --- | --- |
| [PrimeVue, 0.8.0](../reports/en/field/2026-12-14-v0.8.0-vue-primevue.md) passed type checks, lint and build. Review found nine issues, including editing a record creating a new one and broken pagination. | Start with a known record, edit it and assert that the record count stays constant. Change pages and check the rows. A screenshot alone cannot verify a write. |
| [Data import, 0.8.0](../reports/en/field/2026-12-14-v0.8.0-dotnet-vue.md) included tests that repeated the implementation’s mistake. Reimporting could overwrite existing values with zero. | Write expected results from the original requirements. Import twice and compare the persisted values. Review any changes to existing assertions. |
| [Rust desktop, 0.10.0](../reports/en/field/2026-12-15-v0.10.0-rust-tauri-svelte.md) contained a byte slice that could panic on non-ASCII filenames. | Include a filename with multibyte characters and a short name. Exercise the exact extension check used in production. |
| [Muse vs. Qwen4, 0.16.1](../reports/en/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md) and the [three-arm comparison](../reports/en/ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md) passed `20/20` acceptance runs, yet failed post-hoc hidden behavior checks on T3/W3 and T4/W4 (`2/6` and `3/6` in the model study; `4/6` Muse, `5/6` Qwen4, and `5/6` cloud-only in the A/B trial). | Do not treat green acceptance tests as spec completeness. Check cross-record state resets, version checks on edits, and boundary inputs not exercised by the test suite. |

## When the local model stops early

In a [20-task desktop batch](../reports/en/field/2026-12-10-v0.4.0-rust-tauri-vanilla.md), seven tasks exhausted the tool budget and ended with `gave_up`. In three other cases the model never called `finish`, yet verification passed. In the [0.16.1 tool-limit study](../reports/en/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md), Qwen4 hit the default 120-call limit on four of six full-stack tasks and needed `171`–`317` calls (up to `330` in the [three-arm comparison](../reports/en/ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md)) to pass cleanly.

1. Read the unfinished items and inspect the changed files. Check that callers actually use the new implementation.
2. If the direction is sound, use `continue_task` with the smallest failing example and a clear acceptance condition. In the desktop batch, two tasks passed after the cloud agent sent back concrete issues.
3. For large multi-file features, raise `max_tool_calls`, `max_check_calls`, and `max_command_calls` ahead of time or split at an independent test boundary. In a [cross-platform batch](../reports/en/field/2026-12-14-v0.9.0-go-python-nextjs-flutter.md), peak context also exceeded 190k tokens on some tasks.

## When the command is the problem

- **Formatting masked test results.** In the [0.7.0 Rust MCP batch](../reports/en/field/2026-12-13-v0.7.0-rust-tokio-mcp.md), three attempts at delegated work stopped at the formatting gate before tests ran. Run behavior checks early enough to expose failures and keep formatting in the final gate.
- **Shell syntax changed the command.** A [0.9.0 verification failure](../reports/en/field/2026-12-14-v0.9.0-go-python-nextjs-flutter.md) came from PowerShell syntax reaching the test runner as an argument. Try the command in the project's actual verification shell before asking the model to repair source code.
- **Wrong verify working directory.** In one cell of the [three-arm experiment](../reports/en/ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md), the cloud agent passed a custom verify command without entering the subproject directory, causing 10 failed retries before the cloud intervened. Check custom `verify` overrides carefully.
- **Two writers changed the same files.** A [Vue and ASP.NET Core task](../reports/en/field/2026-12-14-v0.8.0-vue-aspnetcore.md) failed after concurrent cloud edits. Give one agent responsibility for those files until the handoff.

## What later releases addressed

The [first Rust supervisor comparison](../reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) included a deadlock and a manually stopped run. Version 0.11.1 added a separate timeout for final verification. It bounds waiting. The implementation still needs tests for lock ordering, cancellation and shutdown.

A [later Windows incident](../reports/en/ab-experiment/2026-12-18-rerun-adjacent-ab.md) involved child processes holding output pipes and executable files open. Version 0.13.0 added cleanup for leftover processes. The paired runs never triggered the cleanup warning, so those runs cannot establish how often the fix helps. See the [release notes](../../CHANGELOG.md) for the behavior changes.
