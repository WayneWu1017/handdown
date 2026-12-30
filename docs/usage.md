# handdown usage guide

English | [繁體中文](usage.zh-TW.md)

For installation and a quick start, see the [README](../README.md). This guide covers what you usually need; see also [optional features](optional-features.md) and the [reference](reference.md).

## Configuration

Without a config file, defaults apply: Strata at `http://127.0.0.1:47831/v1` with model `iq3_s`. The four values that differ between machines (server type `server`, `base_url`, `api_key`, `model`) are set with `handdown config`, so you do not need to edit TOML by hand:

```bash
handdown config                       # asks for server type → base_url → API key → model → Exa key (optional); press Enter to keep the current value
handdown config --server ollama       # switch server type: base_url is reset to that type's default (add --base-url to use another)
handdown config --base-url http://100.64.0.5:47831/v1 --model iq3_s --api-key KEY
                                        # with flags it asks nothing and writes only the values given (for scripts); --api-key "" clears the key
                                        # note: an API key on the command line stays in shell history; interactive mode does not echo it
handdown config --show                # show the effective values, the config file location (not the API key, only whether one is set) and which reasoning fields are sent
handdown config --gpu "NVIDIA GeForce RTX 5060 Ti" --vram-gb 16 --ram-gb 32
                                      # record the GPU, its total VRAM and the system RAM in GiB under [hardware]; use --gpu "" or --vram-gb 0 / --ram-gb 0 to clear one
```

It keeps comments and other settings, and `handdown config --show` prints the values in effect. **After switching servers, restart any open Claude Code / Codex session so it picks up the new settings.**

| | Windows | Linux |
|---|---|---|
| Global config | `%APPDATA%\handdown\config\config.toml` | `~/.config/handdown/config.toml` |
| Logs, task index | `%LOCALAPPDATA%\handdown\data\` | `~/.local/share/handdown/` |

A complete global config example is in [`examples/config.toml`](../examples/config.toml). To use Strata on another computer from a Linux machine, just change `base_url`, for example to a Tailscale address.

Each project can have a `.handdown.toml` in its root to set the verify command (example: [`examples/handdown.toml`](../examples/handdown.toml)):

```toml
verify = "cargo check && cargo test --quiet"
```

The verify command is chosen in this order: the `verify` parameter of `delegate_task` → `.handdown.toml` → none (the report says unverified).

Everything else under this heading (quick checks, named commands, protected tests, `[env]`, timeouts, where task records live) is in [Configuration details](reference.md#configuration-details).

## Connecting other servers

handdown speaks the OpenAI-compatible API, so servers other than Strata work too. Choosing a server type in `handdown config` applies that type's default address and decides whether `reasoning_effort` and `thinking_budget` are sent (see the next section). **Only Strata and Basalt have been tested**; the behavior of the other types is marked "untested" in the table.

| Type | Default address | reasoning_effort | Thinking budget (key sent) | Per-task model switching | Test status | Notes |
|---|---|---|---|---|---|---|
| `strata` | `http://127.0.0.1:47831/v1` | sent | sent (`thinking_budget`) | no (tested: a model that is not loaded returns 404) | tested | — |
| `basalt` | `http://127.0.0.1:8080/v1` | sent | sent (`reasoning_budget_tokens`) | yes | tested (2026-12-07): `reasoning_effort`, `reasoning_budget_tokens` and per-task model switching | see "Basalt" below |
| `ollama` | `http://127.0.0.1:11434/v1` | not sent | not sent | no (untested) | untested; its docs say `reasoning_effort` is supported | the API key is ignored |
| `llamacpp` | `http://127.0.0.1:8080/v1` | not sent | not sent | no (untested) | untested; whether `reasoning_effort` works depends on the version | **start it with `--jinja`, or tool calling does not work**; check the default port with `llama-server --help` |
| `lmstudio` | `http://127.0.0.1:1234/v1` | not sent | not sent | no (untested) | untested | tool use needs LM Studio 0.3.6 or later |
| `vllm` | `http://127.0.0.1:8000/v1` | not sent | not sent | no (untested) | untested | enable tool calling and the matching parser at startup |
| `other` | none (you must set it) | not sent | not sent (`thinking_budget` if turned on) | no (untested) | untested | strict servers (such as the official OpenAI API) accept `reasoning_effort` only for certain models |

An old config file without the `server` key behaves as `strata`, and the requests are the same as before.

"Not sent" means we are not sure, not that it is known to fail. Once you have tested that your server accepts a field, add this under `[llm]`:

```toml
send_reasoning_effort = true   # or false; unset follows the table above
send_thinking_budget = true
model_switch = true            # let delegate_task name another model; unset follows the table above
```

The first two keys only decide whether a field is sent (the server type decides which key); `model_switch` decides whether a task can use a different model. The values still come from `reasoning_effort`, `thinking_budget` and the task's `reasoning`, and `reasoning_effort = ""` or `thinking_budget = 0` still mean "do not send". On a server that is not sent the field, the `reasoning` a cloud agent passes to `delegate_task` is ignored; `reasoning default` on the report's `local model:` line (for example `local model: iq3_s (ollama), reasoning default, ...`) shows that the field was not sent. The `sends:` line in `handdown_status` and `handdown config --show` shows which fields are currently sent.

If you try any of these types, whether it works or not, please report the result so the table can be updated.

### Basalt

[Basalt](https://github.com/jesdga95/basalt) is a fork of Strata that switches models based on the request's `model` field (one loaded at a time).

- List every model you want to use under `models` in `basalt_config.json` and give each an alias, such as `qwen4` or `flash-next`. Set handdown's `model` to the alias:

  ```toml
  [llm]
  server = "basalt"
  model = "qwen4"
  ```

- handdown sends the thinking budget according to the task's `reasoning` level (`reasoning_budget_tokens`), so you do not need to set it in Basalt's config file.
- A cloud agent can pass `model` to `delegate_task`, but only when `handdown_status` shows `model switching: yes`. The name must be one listed by `/v1/models`. A name that is not listed, or an engine that cannot switch (such as Strata), returns an error instead of silently using another model. `continue_task` keeps the task's original model.
- Switching reloads the model, and the report's elapsed time includes the wait. Measured on an RTX 5060 Ti: qwen4 → flash-next about 35 seconds, flash-next → qwen4 about 27 seconds. During a switch Basalt sends the HTTP headers first (after about 10 seconds) and then a keep-alive every 10 seconds, so `request_timeout_secs` is not hit; `/v1/models` also answers immediately. If tasks for two different models run at once, Basalt swaps back and forth and both slow down, so when comparing models, run tasks for one model at a time.
- On Windows, Basalt cannot park models in RAM, so every switch reloads from disk.

## Thinking levels (speed and quality)

By default Strata lets the model think as long as it likes (equivalent to `high`), and deciding the next step alone can take minutes. handdown sends `reasoning_effort = "medium"` by default. Change it under `[llm]` in the global config, or let the cloud agent set it per task with the `reasoning` parameter of `delegate_task`.

Measured on 2026-12-01: two problems, 3 runs each, scored by automated tests (a cron parser with 250 cases and an expression evaluator with 392 cases).

| Setting | All correct | Average output tokens | Average time |
|---|---|---|---|
| Strata default (high) | 6/6 | ~25,000 | ~430s |
| `medium` (handdown default) | 6/6 | 3,700–5,500 | 50–76s |
| `low` | 6/6 | 3,100–4,400 | 40–60s |
| `none` | 4/6 | 1,200–2,400 | 16–33s |

`none` makes noticeably more mistakes and is not recommended.

**Per-turn thinking cap.** `thinking_budget` under `[llm]` (default 4096, `0` to not send it) is sent together with `low` or `medium`. It stops the model from thinking without end: in one measured `low` run a single problem produced 24.8k output tokens and took 437 seconds. It is not sent with `high` or `none`, and cloud agents cannot set it, because capping without lowering the effort cuts the model off halfway through `high`-style thinking and does worse (only 2 of 6 all correct). On real tasks a turn averages only about 500 reasoning tokens, so the cap rarely applies; the share of reasoning in the output mostly depends on the number of turns. **When upgrading:** an old config file without `reasoning_effort` now gets `medium` too. Set it to `"high"` to keep the old behavior. Servers other than Strata are not sent this field by default; see "Connecting other servers".

**If your model does not support `reasoning_effort`.** When the server rejects the field or the value, either set a value it accepts, or stop sending the field, under `[llm]`:

```toml
reasoning_effort = "high"        # a value your model accepts
send_reasoning_effort = false    # or: never send the field
```

A task's own `reasoning` overrides `reasoning_effort`, so if the cloud agent may pass a level your model rejects, use `send_reasoning_effort = false`.

Requests are always streamed. Strata's proxy cuts off non-streaming requests after 5 minutes with HTTP 502; streaming avoids this for long answers. `request_timeout_secs` now means "give up when the model has sent nothing for this long".

## One-command per-project setup (recommended)

Not every project suits a local model, so handdown is always enabled per project and **writes no global settings**. In the project, run:

```bash
handdown init                              # set up Claude Code, Codex and Antigravity CLI
handdown init --target claude,codex        # set up only some clients
handdown init --local                      # leave git untouched: all files go into .git/info/exclude (see below)
handdown init --verify "make test"         # set the verify command (by default detected from the project type)
handdown uninit                            # remove everything init added
```

Running it from a subdirectory works too; it walks up to the git repository root. It writes these files:

| Client | File | Content |
|---|---|---|
| Claude Code | `.mcp.json` | registers `handdown` |
| Claude Code | `.claude/settings.local.json` | enables the server and allows its tools and `handdown wait` to run without prompting (not committed, affects only you) |
| Claude Code | `CLAUDE.md` | delegation guidance section |
| Codex | `.codex/config.toml` | `[mcp_servers.handdown]` with `default_tools_approval_mode = "approve"` (without it, `codex exec` refuses to call handdown's tools) |
| Codex / Antigravity | `AGENTS.md` | delegation guidance section |
| Antigravity CLI | `.agents/plugins/handdown/` | workspace plugin (`plugin.json` + `mcp_config.json`) |
| Claude Code | `.claude/skills/handdown/` | the `handdown` skill (see below) |
| Codex / Antigravity | `.agents/skills/handdown/` | the same skill; for Codex also `agents/openai.yaml`, which stops it from using the skill on its own |
| Shared | `.handdown.toml` | the `verify` command; a new file for a Rust project also gets `check` |

- **Delegate on request (the `handdown` skill):** type `/handdown <task>` in Claude Code or Antigravity, or `$handdown <task>` in Codex, and the agent hands that task to the local model. Claude Code and Codex are set not to use the skill on their own; Antigravity has no such setting, so its description only asks the agent to wait to be named. `init` rewrites the files it wrote; a `handdown` skill of your own is left alone, and `uninit` does not remove it. Tried in Claude Code only so far.
- **`--local` (completely clean):** for personal use, when you do not want any of these files in a PR. Everything init writes is listed in `.git/info/exclude` (valid only in your clone; the shared `.gitignore` is not touched), and `git status` shows nothing. The guidance is not written to `CLAUDE.md` / `AGENTS.md` but to each client's machine-local location:

  | Client | Where the guidance goes with `--local` |
  |---|---|
  | Claude Code | a SessionStart hook in `.claude/settings.local.json` that runs `handdown guidance` (prints the same text). A git-ignored `CLAUDE.local.md` or `.claude/rules/` was not picked up in testing, hence the hook |
  | Codex | `developer_instructions` in `.codex/config.toml` (existing content is kept; our section is wrapped in the same markers) |
  | Antigravity | `.agents/rules/handdown.md` (`trigger: always_on`; init owns the whole file) |

  Files already tracked by git (for example an existing `.mcp.json`) cannot be excluded; init warns and writes them anyway. Switching `init` between `--local` and normal mode removes the other form of the guidance, so it is never loaded twice; `uninit` needs no flag and cleans both forms (including the exclude block). The Claude Code hook needs `handdown` on PATH. If guidance from normal mode was already committed to `CLAUDE.md` / `AGENTS.md`, `--local` does not edit those tracked files; it reminds you to remove that section yourself, otherwise the guidance loads twice. Codex project settings override global ones, so if you set your own `developer_instructions` in `~/.codex/config.toml`, the project value may replace it in a local-mode project (untested).
- **Proactive delegation:** the guidance tells the cloud agent to hand to `delegate_task` work whose completion a command can check and that needs much reading or writing, even across many files, and to keep for itself what no command can judge (requirements, design, how a screen compares with a design, the final review). The section is wrapped in `<!-- handdown:start -->` / `<!-- handdown:end -->`, and running `init` again updates only that section.
- **Existing content is preserved:** other servers in existing settings, TOML comments and the original text of instruction files are kept. If any file fails to parse, the whole run aborts and nothing is written. After `uninit` the project is back to its pre-init state, with one exception: a JSON file that was not 2-space indented gets reformatted.
- **Verify auto-detection:** `Cargo.toml` → `cargo check && cargo test --quiet`; `package.json` with a test script → `npm test`; Python → `pytest -q`; Go → `go build ./... && go test ./...`; .NET (a solution or project file in the root) → `dotnet build && dotnet test`; `pom.xml` → `mvn test`; Gradle → `gradle test` (Maven and Gradle use the wrapper when there is one). When the root has no build file, `init` looks one folder down and chains one segment per subproject with `&&`, e.g. `cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test` (a failing first segment stops the rest). An existing `.handdown.toml` is not overwritten unless you add `--force`.
- **Codex:** mark the project as trusted in Codex, or `.codex/config.toml` has no effect.
- **Claude Code:** the project must also be trusted (open Claude Code interactively in it once and accept the trust dialog), or the allow rules in `.claude/settings.local.json` have no effect.
- **Antigravity CLI:** tested; handdown's tools are visible inside the project and not outside it. Whether the **Antigravity IDE** also reads `.agents/plugins/` has not been verified.
- **Projects already set up:** after upgrading handdown, run `handdown init` again to update the guidance (what to delegate, how to wait, task sizing, `continue_task`, answering `needs_input`) and Claude Code's permissions.

### Git worktrees

With `handdown init --local`, handdown installs a `post-checkout` hook in the git common directory. A new worktree created with `git worktree add` gets the main checkout's local setup automatically, provided `handdown` is on `PATH`. For a worktree that already exists, run `handdown init --from-main` inside it. An existing foreign `post-checkout` hook or a non-empty `core.hooksPath` is left unchanged; the command reports how to add the hook line yourself. Claude Code's own worktrees (`claude --worktree`, the desktop app, subagents) do not run that hook; for them `init --local` lists the same files in `.worktreeinclude`, which Claude Code copies. A `.worktreeinclude` tracked by git is not edited. The `.handdown.toml` copy happens once: later changes in the main checkout are not synced.

## Model records: `handdown models`

Not sure whether a task is worth delegating? The records say how models did on tasks like it on your GPU.

```bash
handdown models            # records for this computer's GPU (name and VRAM from [hardware])
handdown models --all      # every GPU in the database
handdown models --by-size  # one entry per task type and size
```

Each model gets one block: one entry per task type with a `public` line (submissions from other users, embedded in the binary) and a `local` line (this computer's own runs, merged like `stats --export`), then `setups (public):` lines with the server, RAM, reasoning, context window, submissions, tasks and median time range. A delivery rate is shown only when at least 10 tasks were rated; `unused` counts partial and failed tasks, `K not rated` the unconfirmed ones. Local records with no GPU are skipped and counted in a last line. A GPU with no record says so; an unknown GPU lists every GPU and tells you to set it with `handdown config --gpu ... --vram-gb ...`. Nothing is sent or fetched.

`handdown_status` appends a short block for the configured model on this GPU: one line per task type with `public` and `local` delivered/rated counts, then `details: handdown models`. Unreadable local records never fail the call.

### Share your records

The `public` records come from what others submitted. To add your own computer:

1. Set your hardware first with `handdown config --gpu "..." --vram-gb ... --ram-gb ...`. Records without a GPU are never matched by `handdown models`.
2. Run `handdown stats --export` without `--last`: the file holds everything this computer has recorded.
3. Read the file before you send it. It has grouped counts and medians per setup, the hardware, and the `server` and `model` names from your own configuration. It has no project names or paths, task text, task ids or times; a `model` name that looks like a path is reduced to its last component (see the [`stats --export` reference](reference.md)).
4. Either open the ["Share model records" issue form](https://github.com/WayneWu1017/handdown/issues/new/choose) and paste the JSON, or open a pull request that adds only `data/models/submissions/<login>.json` (`<login>` is your GitHub account in lower case; a second computer is `<login>-2.json`). No script to run. An issue holds at most 65,536 characters, so a larger file has to go in a pull request.
5. Sending the same computer again replaces its earlier file under the same name, so the older records are not counted twice.
6. Records from versions before 0.20.0 are skipped; your data reaches `handdown models` with the next release.

## Tips for saving quota

- After planning (brainstorming, writing a plan), execute it in a fresh conversation. The cloud model re-reads the whole conversation every turn, so dropping the context from 180k to 30–50k cuts the cost per turn by 3 to 4 times.
- Accept work based on verify and a `git diff --stat` spot check; there is no need to read whole files into the cloud context. The report carries a `diff:` when the whole diff is 600 lines and 48000 bytes or less: that is the full change of every file except the ones named on the `not in the diff:` line (binary or too large; check those with `git diff --stat` or open them). A `diff omitted:` line, or no `diff:` at all, means spot-check with `git diff`.
- Use `max_tool_calls: 30` for a single-file change and leave it unset for anything bigger. When a task hits the limit, resume it with `continue_task` instead of delegating again.
- Delegate big pieces, not small ones. For about 40 lines or less, one `edit_file` by the cloud agent is cheaper than writing a spec, waiting and reading the report. Good candidates are single tasks whose completion a command can check, with behaviour and interfaces decided, that mean reading much code the cloud agent has not read (a feature across several files) or writing a lot (300+ lines, many repetitive tests). Keep what it has already read and can finish in a few steps.
- A large front end can be delegated in layers (types and data, presentational components, page wiring), each with its own check. In [one project](reports/en/field/2026-12-21-v0.12.0-vue-primevue.md) this kept far more of the local model's lines than an earlier single task did; it was not a controlled comparison.
- When a task changes an interface that a later task still depends on, say in the task how to bridge it.
- Say what `verify` must exercise: a script needs a command that checks the script, and text handling should cover non-ASCII input. `verify` runs under `cmd /C` on Windows and `sh -c` elsewhere, so put shell logic in a project script.
- Put tests and implementation in the same task rather than delegating "red" and then "green", unless you really need to see the failing state first. Splitting doubles the round trips.
- The local model sometimes gets things wrong (bit fields, unfamiliar syntax). Still read the verify result and spot-check `git diff`; do not skip it just because the work was delegated.

These tips come from one measured session of 11 delegated tasks, in which the local model wrote about 1,900 lines of working code; see [this field report](reports/en/field/2026-12-04-v0.1.0-rust-tauri-windows-service.md). Most of the saving is the "read, edit, fail to compile, edit again" loop absorbed locally, which never piles up in the cloud conversation context. Finely split delegations and mistakes the cloud agent has to fix cancel part of it out, so how you delegate decides the net saving.

## What the local model can do

- Read only: `read_file`, `list_dir`, `grep`, `glob` (honors `.gitignore`, skips binary files), limited to files inside the project root; `.git/` and `.handdown/` are off limits. Independent git repositories the root's `.gitignore` hides directly under it are searched too, with their own `.gitignore` applying inside them.
- It cannot change files that run commands on this computer or instruct your agents (it can read them): `.handdown.toml`, `.mcp.json` and `.vscode/` in the project root; `.claude/`, `.codex/`, `.agents/`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md`, `AGENTS.override.md` and `GEMINI.md` in any folder. This applies with or without web search; leave such changes to the cloud agent.
- With an Exa key configured it can also search and read trusted sites: see [Web search](optional-features.md#web-search-optional).
- Read dependency sources: these tools also accept `dep:<package>/<path>` (for example `dep:windows-sys/src/lib.rs`), so the model can confirm a package's real API instead of guessing module paths. `list_dir` on `dep:` lists the available packages; when a package has several versions, write `dep:package@version`. The scope is only Rust registry packages that are listed in the project's `Cargo.lock` and already present in `$CARGO_HOME/registry/src` (`~/.cargo` if unset): git and path dependencies are not listed, packages never built are not found, and nothing is downloaded. Searches under `dep:` ignore `.gitignore`, and a `grep` or `glob` running over 10 seconds is stopped with a hint to narrow the scope. All write tools refuse `dep:`.
- Edit: `edit_file` (exact search/replace; CRLF/LF line endings are preserved; `old_text` must occur exactly once, unless `replace_all` is set, which replaces every occurrence of it in that file, substrings included, and is an error on zero matches; it can also take `edits` to change several places in one or more files at once, each item may have its own `path` (without one the top-level `path` is used), up to 50 items, applied in order, all or nothing: nothing is written until every item matched), `create_file`, `delete_file` (deletes one file), `move_file` (moves or renames one file; the destination must not exist; imports and references are not updated), `move_lines` (cuts a range of lines from one file and pastes it into another, creating the destination when it is missing; the first and last line's text must be given so a stale line number is refused; line endings follow the destination; imports and references are not updated). Delete, move and move_lines handle single files only, not directories or symlinks, and can be undone with `revert_task`.
- Checklist: `todo_write` (the model's own list of steps, replaced as a whole; it changes no files and verifies nothing).
- **It has no shell.** The server runs the verify and `check` commands from your configuration and the [named commands](#configuration) (the model can trigger `check` and the named ones but cannot change them); on timeout the whole process tree is killed.
- Each task has limits on tool calls, verify attempts and total time. Whatever the outcome, changes are kept and nothing is committed automatically.

## Installing and updating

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

## Troubleshooting

- Call `handdown_status` first to confirm the server is reachable.
- The log is `logs/handdown.log` in the data directory. Each task also has `logs/<task_id>.jsonl`, which records every turn's tool calls, token counts and `cache_n`.
- For more detailed logs, set the environment variable `HANDDOWN_LOG=debug`.

## More

- [Optional features](optional-features.md): web search, screenshot check, codegraph
- [Reference](reference.md): configuration details, the tools the cloud agent gets, waiting for results, failures and stats, global client setup, upgrading from llm-bridge
