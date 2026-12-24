<picture>
  <source media="(min-width: 768px)" srcset="assets/brand/handdown-banner.svg">
  <img width="100%" src="assets/brand/handdown-banner-compact.svg" alt="handdown — Think in the cloud. Hand the coding down.">
</picture>

[Website](https://handdown.dev/) · [繁體中文](README.zh-TW.md) · [Install](#installation) · [Benchmarks](docs/benchmarks.md) · [Docs](docs/usage.md)

**handdown** is an MCP server that lets Claude Code, Codex and Antigravity delegate coding tasks to a **local model** to save cloud quota.

The cloud agent plans the change and reviews the result. The local model finds the relevant files and edits them. handdown runs your verification command and sends failures back to the local model to fix. The cloud agent gets a short report with the status, changed files and verification result.

<details>
<summary>How it works</summary>

```
cloud agent ──MCP(stdio)──▶ handdown ──OpenAI API──▶ local model server (Strata, Basalt, ...)
                                │
                                ├─ sandboxed read / search / edit tools (+ codegraph, optional)
                                └─ runs your verify command; failures go back to the local model to fix
```

**Screenshot check (optional).** Give a project a command that takes screenshots, and handdown compares them before and after a task, so a broken layout goes back to the local model to fix. It needs a model server that accepts images. See [Screenshot check](docs/usage.md#screenshot-check-optional).

</details>

## Why

Much of a cloud agent's cost goes into the loop of reading files, editing, hitting a compile error and editing again, and every turn of that loop re-reads the whole conversation. With the loop handed to a local model, the cloud agent only writes the task, reads the report and spot-checks the diff.

**How much can you save?** Across seven tasks, asking Claude Code (Sonnet 5.5) to delegate to Qwen4-35B on one RTX 5060 Ti used **27.2% fewer price-weighted cloud tokens** and took **2.7× as long** as Claude Code working alone. We ran each task twice per workflow.

Delegation cut cloud usage by 67.4% for a multi-file Python API but increased it by 12.0% for a TypeScript API client. [See all seven results, earlier comparisons and the measurement method](docs/benchmarks/cloud-savings.md).

The [35 field reports](docs/reports/en/field/README.md) cover real projects through v0.16.1.

| Metric | Result |
| --- | --- |
| Delegated tasks that passed | 131/188 (about 70%) |
| Tasks whose local code shipped, counting those the cloud agent had to fix | 186/188 (about 99%) |
| Code and tests written by the local model | about 73,900 lines |
| Local prompt cache hit rate | 50%–100% (only a few tasks below 79%) |

The [local model comparisons](docs/reports/en/model-comparison/README.md) ran the same tasks on different local models. In the latest run on Strata with an RTX 5060 Ti 16 GB, Qwen4-35B and Qwen3.8-Flash-Next both passed 12/12, and the 35B model was clearly faster.

Limitations to know before you start:

- **The saving above applies when you ask for delegation.** Without being asked, the cloud agent often does the work itself, and no saving has been shown for that case. It has not been measured with Codex or Antigravity, or with other local models.
- **Small changes are cheaper to make yourself.** For roughly 40 lines or less, or when the cloud agent has already read the code and can finish in a few steps, writing the task, waiting and reading the report costs more than the edit.
- **Running out of tool calls is a recurring failure**, especially for multi-file wiring and interfaces with many states.
- **Passing static checks does not mean it works.** The more behavior your verify command exercises, the more reliable the result.

The reports explain how lines are counted and what went wrong in each batch.

## Requirements

- Windows or Linux (x86_64).
- A local model server with an OpenAI-compatible API and tool calling. **Only Strata and [Basalt](https://github.com/jesdga95/basalt) have been tested.** Ollama, llama.cpp, LM Studio and vLLM can be configured but are untested (see [Connecting other servers](docs/usage.md#connecting-other-servers)).
- A cloud coding agent: Claude Code, Codex or Antigravity.

## Installation

**Let your agent do it.** Paste this into Claude Code, Codex or Antigravity, and it checks your hardware, discusses the engine and model with you, and asks before it downloads anything ([what it follows](docs/setup-with-agent.md)):

```
Set up handdown with me by following https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.md
```

**Or do it yourself:**

You do not need to clone the repository or install Rust.

**1. Install.** This downloads a prebuilt binary into `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows) and adds it to your PATH.

Linux:

```bash
curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh
```

Windows (PowerShell):

```powershell
irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex
```

**2. Open a new terminal** (the PATH change only applies to terminals opened afterwards) and point handdown at your server:

```bash
handdown config
```

It asks for the server type, `base_url`, API key and model in turn. Press Enter to keep the current value. The last question is an optional [Exa](https://exa.ai) key for [web search](docs/usage.md#web-search-optional); press Enter to skip it.

**`handdown` not found?** Windows that were already open do not pick up the new PATH. A new tab in Windows Terminal or VS Code is not enough; close the whole application and open it again. To keep the current window instead, run:

```powershell
# Windows (PowerShell)
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
```

```bash
# Linux
. "$HOME/.cargo/env"
```

**Update:** run the install command from step 1 again, or run `handdown-update`.

**Build from source:** with Rust stable installed (plus MSVC Build Tools on Windows), run `cargo install --path .` in a clone of the repository.

## Upgrading from llm-bridge

handdown was called llm-bridge up to v0.10.0. Nothing is migrated automatically.

1. The old install URL and `llm-bridge-update` do not give you the new versions. Install with the command in step 1 above.
2. The global settings are not carried over: run `handdown config` again, or copy your old `config.toml` to where `handdown config --show` says the new one lives.
3. In each project:
   - rename `.llm-bridge.toml` to `.handdown.toml`;
   - in a screenshot command, change `LLM_BRIDGE_SHOTS` to `HANDDOWN_SHOTS`;
   - run `llm-bridge uninit`, then `handdown init` (add `--local` if you used it before).
4. Restart any open Claude Code, Codex or Antigravity session. Until then it keeps running the old server, which does not protect `.handdown.toml`.
5. Tasks started with llm-bridge cannot be continued or reverted with handdown.
6. Once everything works, you can delete the old `llm-bridge` and `llm-bridge-update` executables, the old `llm-bridge` settings and data folders, and each project's `.llm-bridge/`.

## Enable it in a project

Installing does not enable anything by itself. handdown is enabled per project and writes no global settings. In your project directory, run:

```bash
handdown init              # set up Claude Code, Codex and Antigravity CLI
handdown init --local      # same, but none of the files go into git
handdown uninit            # remove everything init added
```

`init` registers the MCP server, adds delegation guidance to `CLAUDE.md` / `AGENTS.md`, and detects a verify command from the project type (override it with `--verify "make test"`). Claude Code and Codex also need to trust the project; see [per-project setup](docs/usage.md#one-command-per-project-setup-recommended).

**Check the verify command.** The verify command is how you and the local model learn whether a task worked, so confirm it before the first task: open `.handdown.toml` and run the `verify` line yourself in the project root. It should pass on the project as it is now. If it fails, or runs nothing useful, fix `verify` in `.handdown.toml` before you delegate. If `init` says "No verify command detected", add one there. A command that only compiles proves less than one that runs your tests, so prefer the tests when you have them.

When the project root has no build file (separate `backend/` and `frontend/` folders, for example), `init` looks one level down and chains one step per subfolder, such as `cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test`. The chain stops at the first step that fails, so a broken backend hides the frontend; write your own command if you want something else. The [detection rules](docs/usage.md#one-command-per-project-setup-recommended) list what `init` looks for.

Then use your cloud agent. To delegate reliably, say "hand this to the local model", or type `/handdown <task>` (`$handdown` in Codex). The guidance also asks the agent to delegate on its own implementation work that tests or another command can check and that needs much reading or writing, but it does not always do so.

## Safety

- The local model can only read and write files inside the project root (plus read-only access to dependency sources), and cannot touch `.git/` or `.handdown/`. It cannot change files that run commands or instruct your agents (`.handdown.toml`, `.mcp.json`, `.vscode/`, `.claude/`, `.codex/`, `.agents/`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`; see the [full list](docs/usage.md#what-the-local-model-can-do)).
- The local model **has no shell**. handdown runs only the `verify` and `check` commands you configured, plus [named commands](docs/usage.md#configuration) for format, lint, test and build that it detects from the project (`commands = false` turns them off).
- Changes are never committed automatically, and `revert_task` undoes a task.
- The local model is offline unless you set an Exa key; with one it can search and read [trusted sites only](docs/usage.md#web-search-optional).

## Documentation

- [Usage guide](docs/usage.md): configuration, other servers, thinking levels, tool parameters, saving quota, troubleshooting
- [Example config files](examples/)
- [Measurement reports](docs/reports/en/README.md)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
