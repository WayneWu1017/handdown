# handdown usage guide

English | [繁體中文](usage.zh-TW.md)

For installation and a quick start, see the [README](../README.md). This guide covers configuration, servers, clients and tools in full.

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

It changes only those four keys under `[llm]` in the global config file, plus `[web] exa_api_key` if you give an Exa key (see [Web search](#web-search-optional)), and `[hardware]` if you give a GPU, VRAM or RAM (asked before the Exa key, only when the server is remote or detection finds nothing), and keeps comments and other settings. In interactive mode it first fetches the server's model list as a hint before asking for the model. After writing, it tries `<base_url>/models` once; if the server is unreachable you get a warning and the values are still saved. Other settings such as `limits` and `reasoning_effort` are edited by hand (see the example file below). **After switching servers, restart any open Claude Code / Codex session so it picks up the new settings.**

`[hardware]` in the global config records the GPU name, the total VRAM and the system RAM in GiB used by the server. Set them with `handdown config --gpu/--vram-gb/--ram-gb` rather than editing TOML; an empty GPU name, `vram_gb = 0` or `ram_gb = 0` means unknown. These values are attached to each new run record and are used to group the `stats --export` output. For a local server handdown can also detect the GPU and VRAM with `nvidia-smi` and the RAM from the system (Windows `GlobalMemoryStatusEx`, Linux `/proc/meminfo`; other systems unknown), rounded to the nearest GiB and never up to a power of two; RAM detection does not depend on nvidia-smi. Configured values win, and a remote server never triggers detection of the computer running the CLI (its RAM is only ever the configured value). When `handdown config` moves the address to another computer (all local addresses count as this one), all three values are cleared unless the same command gives new ones.

| | Windows | Linux |
|---|---|---|
| Global config | `%APPDATA%\handdown\config\config.toml` | `~/.config/handdown/config.toml` |
| Logs, task index | `%LOCALAPPDATA%\handdown\data\` | `~/.local/share/handdown/` |

A complete global config example is in [`examples/config.toml`](../examples/config.toml). To use Strata on another computer from a Linux machine, just change `base_url`, for example to a Tailscale address.

Each project can have a `.handdown.toml` in its root to set the verify command (example: [`examples/handdown.toml`](../examples/handdown.toml)):

```toml
verify = "cargo check && cargo test --quiet"
```

**Task records live in the project.** Each task's status, conversation history (used by `continue_task`) and pre-change snapshots (used by `revert_task`) are in `<project>/.handdown/tasks/<task_id>/`. The folder contains its own `.gitignore` with `*`, so it never enters git and your `.gitignore` needs no change. The local model cannot read or modify it. It is not the same thing as `.handdown.toml`, the config file. `handdown uninit` keeps `.handdown/` because the snapshots may still be useful; delete it yourself when you no longer need it.

The verify command is chosen in this order: the `verify` parameter of `delegate_task` → `.handdown.toml` → none (the report says unverified).

**Quick checks during a task (optional).** The local model has a `run_check` tool that runs a check at any time before `finish`, so it sees compile or type errors right away. The command is `check` from `.handdown.toml`; if unset, it falls back to the task's verify command, and with neither the tool is not offered. The model cannot choose the command. `check` should only compile or type-check and is not meant to modify files (if it does, the change is tracked like that of a named command, see below); put the full test suite in `verify`:

```toml
verify = "cargo check && cargo test --quiet"
check = "cargo check --message-format short"
```

When `init` creates a new file for a Rust project and detects its verify command, it also writes `check = "cargo check --all-targets"` (including all-Rust chained subprojects); an existing file is not changed.

`run_check` does not count as a verify attempt, and verify still runs after `finish`. A task can call it at most `max_check_calls` times (default 6), each limited to `check_timeout_secs` (default 300 seconds); both are under `[limits]` in the global config. Each call counts as one tool call. If the model used it, the report gains a line such as `checks: 3 (last: passed)`.

**Named commands.** Besides `run_check`, the local model has a `run_command` tool that runs fixed commands by name, so it can format, lint, run one test or build while it works. Nothing needs to be configured: the commands are detected from the project root and one directory below it (ignored and hidden directories are skipped) when a task starts. A folder directly under the root that holds its own `.git` is included even when the root's `.gitignore` hides it: it is searched and its commands detected, with its own `.gitignore` applying inside it.

| Marker file | `format` | `lint` | `test` (with `filter`) | `build` |
|---|---|---|---|---|
| `Cargo.toml` | `cargo fmt` | `cargo clippy --all-targets -- -D warnings` | `cargo test` (`cargo test {filter}`) | `cargo build` |
| `go.mod` | `gofmt -w .` | `go vet ./...` | `go test ./...` (`go test ./... -run {filter}`) | `go build ./...` |
| `pubspec.yaml` with `sdk: flutter` | `dart format .` | `flutter analyze` | `flutter test` (`flutter test --name {filter}`) | — |
| `pyproject.toml`, `setup.py`, `pytest.ini` | `ruff format .`\* | `ruff check .`\* | `pytest -q` (`pytest -q -k {filter}`) | — |
| `*.sln`, `*.slnx`, `*.csproj` | `dotnet format` | `dotnet format --verify-no-changes` | `dotnet test` (`dotnet test --filter {filter}`) | `dotnet build` |
| `pom.xml` | — | — | `mvn test` (`mvn test -Dtest={filter}`) | `mvn compile` |
| `build.gradle`, `build.gradle.kts` | — | — | `gradle test` (`gradle test --tests {filter}`) | `gradle build` |
| `package.json` | the `format`, `lint`, `test`, `build`, `check`, `typecheck` scripts it has: `<pm> run <name>`; `test` also takes a filter (`<pm> run test -- {filter}`) ||||

\* only when `pyproject.toml` has a `[tool.ruff` section. `<pm>` is pnpm, yarn or bun according to the lock file, otherwise npm. A Maven or Gradle wrapper (`mvnw`, `gradlew`) is used when there is one. Other languages (C/C++, PHP, Ruby, Swift …) are not detected; add them under `[commands]`.

The model can only pick a name, a directory and, where the command has one, a `filter`: 1–100 characters, starting with an ASCII letter, digit or `_`, followed by those and `_ : . / -`. To change or add commands, use `.handdown.toml`:

```toml
[commands]
test = "cargo test --workspace"
gen-types = "node scripts/gen.mjs"                            # your own name
e2e = { run = "npm run e2e", filter = "npm run e2e -- {filter}" }
lint = ""                                                     # turns this name off
```

A name set here replaces the detected command of that name in every directory and runs in the project root. `commands = false` (at the top of the file, not inside a table) turns `run_command` off.

A command runs like verify (same shell, same `[env]`), in its own directory, limited by `check_timeout_secs`. A task can run at most `max_command_calls` commands (default 12, under `[limits]`, counted apart from `run_check`). A `package.json` command is refused if the task changed that script (or its `pre…` / `post…` scripts). The report lists what ran, e.g. `commands: format (passed), test parser (failed)`.

**Files a command changes.** `run_command` and `run_check` compare the project's files before and after. Changed, new and deleted files that no editing tool wrote are listed apart, under `changed while commands ran`: handdown cannot tell whether the command or someone else working in the project changed them, so `revert_task` leaves them unless `force` is true. A file the editing tools also wrote stays under `changed`; a revert takes back the edits, and only `force` also takes back what had changed before them. A text file whose lines all ended in CRLF keeps CRLF when a command rewrites it with LF (`gofmt -w` does this on Windows), so a file that changed in nothing else is not counted. Files that run commands or instruct agents are put back, ignored ones included (the inside of ignored directories is not looked at). Because someone else may have made that change, the replaced content is kept first as a `.bak` file in the task's folder, and the report names it in a `WARNING` line; if no copy can be saved the file is left as it is. The `format` command keeps its result only for files the task changed; other files the formatter touched are put back to their content before the command, the replaced content is kept first in the task's folder, and the report names them in a `WARNING` line. A file someone else changed while format ran is put back too, so restore it from the saved copy. Ignored files are otherwise not tracked, with one exception: a command that runs inside one of those folders (a working directory at it or below it) has its changes there tracked too, and `revert_task` can undo them; a command run from the project root does not track changes inside these folders. Build output is not tracked either, with or without an ignore rule: `node_modules`, `__pycache__` and folders that carry a standard `CACHEDIR.TAG` (such as Cargo's `target`). If a command changes what is ignored, new files are not recorded, so that `revert_task` never deletes a file that was already there. When the files that are not ignored are over 100 MB, `run_command` is not offered and `run_check` runs without this tracking. A file you or another client edits while a command runs still appears in the report (under `changed while commands ran`, and in the diff); use a separate git worktree when two agents work at once. A file of the task that someone else changed between two of its steps is named on an `also changed by someone else` line, and `revert_task` leaves it unless `force` is true; a change made while a command runs cannot be told apart.

Named commands are not a security boundary: they run code the model may have written (build scripts, tests, `package.json` scripts) with your permissions.

The final verify after `finish` has its own time limit, `verify_timeout_secs` under `[limits]` (default 600 seconds, also capped by the time the task has left). A verify that hangs (for example a test that deadlocks) is stopped when it runs out, counts as a failed attempt, and the model is told it was stopped for hanging so it looks for a deadlock or a wait that never ends instead of running the same command again.

When verify or a check fails, what the model and the report get is an excerpt of the output, not the last lines: ANSI colour codes are stripped, the blocks around each error line (a line such as `FAIL`, `error:`, `--- FAIL`, `panicked at`, `✕` …, with 8 lines on either side) come first, then the end of the output; gaps are marked `… (N lines omitted)` and every line is cut at 300 characters. Before that, in output too long to show in full, four or more test failures with the same cause are folded: the first one stays whole, with a line before it saying how many there are and naming a few (`cargo test`, pytest, `go test` without `-v`, Jest). Only failures whose message matches exactly are folded, so assertions that differ in their values stay separate. The model gets up to 120 lines, the report to the cloud a compact 40. When the command leaves background processes running, handdown stops them when the command ends and says so at the end of the output (`note: handdown stopped processes the command left running.`).

After a failed verification, calling `finish` again without any successful file change since that verify (`edit_file` / `create_file` / `delete_file` / `move_file`) does not run verify and does not count an attempt: the answer tells the model that nothing changed since the failed verification, to edit the files the errors point at, and that calling finish again will run verify anyway. The refusal happens once per failed verify; the next `finish` runs verify even with no change (the failure may be a flaky test).

**Protected acceptance tests (optional).** A passing verify means little if the model may rewrite the tests it runs. List the tests it must leave alone:

```toml
protected_tests = ["tests/acceptance/", "tests/api_contract.rs", "*.golden"]
```

These are `.gitignore`-style patterns relative to the project root, written with `/`: a pattern without a `/` matches at any depth, `!` excludes, and Windows and macOS ignore case. A pattern that cannot work (a backslash, a drive letter) stops the delegation with an error. The model is told the list; the editing tools refuse to change, delete or move a matching file, and also to create one under a matching path. What `run_command` or `run_check` changes there is put back with a `WARNING` line, and so is what verify or the screenshot command changes; when verify did it, the report says to run verify again yourself, because its result came from the changed content. As with other protected files, a change someone else makes while a command runs is put back too, and the replaced content is kept in the task's folder. Build output (`node_modules`, `__pycache__`, folders with a `CACHEDIR.TAG`) is never protected.

This protects whole files only: not a test module inside a source file, and not against changes around the tests (the build configuration, a new `conftest.py` in a parent folder, code that detects the test run), so still read the diff. Older versions of handdown ignore the setting.

**The `tests:` line.** When a task changed files, the report says whether tests that already existed were changed, which tests are new, and whether tests and implementation were written together, for example `tests: existing tests changed: tests/api.rs; new tests: src/lib.rs (inline); tests and implementation written together`. Test files are recognized by folder and file name (and `protected_tests`); in Rust files the inline `#[cfg(test)] mod` counts too.

If the client was started before a tool was installed, verify may see a stale PATH. Add `[env]` to `.handdown.toml`; these variables apply to the verify command only. `${NAME}` is replaced with the value handdown itself sees, or an empty string if the variable does not exist:

```toml
verify = "cd mobile && flutter test"

[env]
PATH = 'C:\Users\me\flutter\bin;${PATH}'   # single quotes: backslashes stay literal
```

## Web search (optional)

With an [Exa](https://exa.ai) API key the local model gets two more tools, so it can look up an error message or a library's documentation while it works:

- `web_search`: searches the trusted sites and returns titles, addresses and short extracts.
- `web_fetch`: reads one page of a trusted site from Exa's cache.

```bash
handdown config --exa-key KEY         # "" clears it; note: a key on the command line stays in shell history
handdown config --show                # says whether a key is set, never the key
```

Restart any open Claude Code / Codex session afterwards. `handdown_status` shows `web search: on (Exa)`, or why it is off. Without a key nothing changes.

**What leaves your computer.** handdown contacts only Exa (`[web] base_url`), never the addresses the model names. Exa receives the search words (at most 300 characters) and the page addresses, with everything after `?` and `#` removed. The model is told to send only error messages, package names and API names, never code, paths or secrets, but that is an instruction to a model, not a guarantee. The report lists every query and address that was sent:

```
web: 1 search, 1 page
  search: tokio spawn_blocking panic
  fetch: https://docs.rs/tokio/latest/tokio/
```

A call that handdown refuses (an untrusted address, a query over 300 characters, a limit already reached) is listed too, as `(refused, not sent)`. An address outside the trusted sites can mean that text the model read is steering it, so check the diff. At most 5 refused calls are listed.

**Trusted sites.** By default `doc.rust-lang.org`, `docs.rs`, `developer.mozilla.org`, `docs.python.org`, `nodejs.org`, `typescriptlang.org`, `react.dev`, `go.dev`, `learn.microsoft.com`, `stackoverflow.com` and `github.com`, including their subdomains. Pages must be `https`, and only pages Exa already has cached can be read. In the global config you can replace the list and change the limits:

```toml
[web]
sites = ["docs.rs", "github.com/tokio-rs"]   # replaces the built-in list; [] turns web search off

[limits]
max_web_searches = 5   # per run of a task; 0 = no search tool
max_web_fetches = 5    # per run of a task; 0 = no page tool
```

To turn it off for one project, put `web = false` in that project's `.handdown.toml`. A project file cannot add a key or a site. Each run of a task counts its own searches and pages, so `continue_task` starts again from zero; a refused call is not counted. Exa bills each request: at the default limits one task costs a few US cents at most, and Exa gives free credits every month (check [their pricing](https://exa.ai/pricing)).

**The risk that stays.** Anyone can post on Stack Overflow and GitHub, and text there can try to steer the model (prompt injection). handdown marks everything from the web as untrusted and keeps the model away from files that run commands or instruct agents, but code the model writes is still run by `verify` and `check` (build scripts and tests included) with your own permissions. Turn web search off for projects where that is not acceptable.

## Screenshot check (optional)

For front-end work handdown can notice that a change broke a screen. Give the project a command that takes screenshots:

```toml
screenshot = "node scripts/shot.mjs"
```

handdown runs it before the local model starts and again when the task is about to succeed (after verify passes). Screens whose picture changed are shown to the local model, before and after, together with the task, in a separate request. If it finds something broken, the model gets one chance to fix it; if the second check still finds it, the task still succeeds and the report starts with a warning:

```
status: success
WARNING: screenshot check still reports broken screens (1 of 10); look before accepting
  library.png: the size column and download buttons are no longer visible
    before: .handdown/tasks/<task_id>/shots/before/library.png
    after: .handdown/tasks/<task_id>/shots/after/library.png
...
screens: 10 checked, 8 unchanged, 1 changed and look fine (ready.png), 1 broken (library.png)
```

It needs a model and server that accept images (for Basalt, turn vision on). Without that the report says `screens: not checked (...)` and the task is not affected. The screenshot check has only been tested with Basalt; another engine that cannot read images may list each changed screen as `not judged` instead.

What the command must do:

- Write `.png` files straight into the folder in the environment variable `HANDDOWN_SHOTS`. The same file name means the same screen.
- Fix the window size and the data. A screen with a clock, random content or animation counts as changed every time, which costs time and adds false alarms.
- Stop whatever it starts, such as a dev server.

It runs like verify (same shell, same `[env]`, project root) and is limited by `check_timeout_secs`. A screen can be anything the script can capture: a page, a dialog, a scrolled view, a desktop app with a fake backend. A minimal script for static pages:

```js
// scripts/shot.mjs: one PNG per page, into the folder handdown gives
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const out = process.env.HANDDOWN_SHOTS;
if (!out) throw new Error("HANDDOWN_SHOTS is not set");
const browser = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].find(existsSync);
if (!browser) throw new Error("no Edge or Chrome found");

const pages = { home: "index.html" }; // screenshot name -> page
const profile = mkdtempSync(join(tmpdir(), "shot-"));
for (const [name, page] of Object.entries(pages)) {
  const png = join(out, `${name}.png`);
  spawnSync(browser, [
    "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
    `--user-data-dir=${profile}`, "--window-size=1280,800",
    `--screenshot=${png}`, pathToFileURL(resolve(page)).href,
  ], { timeout: 60000 });
  if (!existsSync(png)) throw new Error(`no screenshot of ${page}`);
}
try { rmSync(profile, { recursive: true, force: true }); } catch {}
```

Good to know:

- It catches obvious breakage (missing content, overlaps, cut-off text, lost styling), not differences from a design. In tests with Qwen4-35B it caught 8 to 10 of 10 planted defects and raised at most 1 false alarm per 10 good screens.
- A screen that is new in this change has nothing to compare with: the report lists it without judging it.
- The command runs code the local model may have edited, like verify, and the model can edit the script too. Check the changed files in the report.
- If the command already fails before the change, the screens are not checked. If it fails only after the change, that counts as a broken screen.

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

## Connecting a client globally (not recommended)

Use the global setup below only if you want handdown available in every project. Otherwise prefer `handdown init` above.

**Claude Code**

```bash
# Windows
claude mcp add --scope user handdown -- "%USERPROFILE%\.cargo\bin\handdown.exe"
# Linux
claude mcp add --scope user handdown -- ~/.cargo/bin/handdown
```

**Codex:** add to `~/.codex/config.toml`

```toml
[mcp_servers.handdown]
command = 'C:\Users\<you>\.cargo\bin\handdown.exe'   # Linux: "/home/<you>/.cargo/bin/handdown"
tool_timeout_sec = 120
```

**Antigravity:** add to `mcp_config.json` in the MCP settings (Manage MCP Servers → View raw config)

```json
{
  "mcpServers": {
    "handdown": { "command": "C:\\Users\\<you>\\.cargo\\bin\\handdown.exe" }
  }
}
```

## Tools offered to the cloud agent

| Tool | Purpose |
|---|---|
| `delegate_task` | Hand over a task. Parameters: `project_root`, `task`; optional `files`, `verify`, `wait_secs`, `reasoning` (`none`/`low`/`medium`/`high`), `max_tool_calls`, `timeout_secs`, `task_type` (`single_file`/`cross_file`/`ui`/`tests`/`refactor_fix`/`data_script`) and `size` (`small`/`medium`/`large`). `task_type` and `size` describe the work and are recorded for the export; `size` is the estimate before the work. `max_tool_calls` and `timeout_secs` cannot exceed the global limits. When the server runs in a project that has a `.handdown.toml`, a call without `project_root` uses that directory and the report says so. If it finishes within 45 seconds the report is returned directly; otherwise you get `status: running`, the task id and the current progress |
| `continue_task` | Resume a finished task: same task id, keeping the files already changed and what the local model has read. Parameters: `task_id`; optional `instruction`, `extra_tool_calls`, `wait_secs`. Use it on `gave_up` or `verify_failed` when the direction is right, instead of starting over; it also works for a small addition after `success`, and for answering a task that ended `needs_input` (then `instruction` carries your answer and is required). `revert_task` reverts the whole task, including every continuation |
| `await_task` | Keep waiting for a task, by long polling (up to 50 seconds) |
| `cancel_task` | Stop a task, waiting up to 10 seconds for it to wrap up; changes already made are kept. If the task has already ended, its actual status is returned |
| `revert_task` | Restore the files a task changed. Files modified by someone else after the task ended are skipped, and files that only changed while the task's commands ran are left; add `force=true` to undo those too |
| `handdown_status` | Check that the model server is reachable, list running tasks with their progress, and list this session's tasks that wait for an answer (`needs_input`) |
| `report_outcome` | After reviewing a delegated task, record how it turned out. Parameters: `task_id`; at least one of `delivery` (`independent`/`assisted`/`partial`/`failed`), `task_type`, `size`, `shortfall_cause` (`unclear_task`/`model_limit`/`task_too_large`/`verify_or_env`/`other`, the main reason the task was not done right the first time; leave it out when it was done right the first time) and `delegate_again` (`yes`/`split` = split it smaller first/`no`, whether you would delegate a similar task again). Delivery describes how the final result came about; type and size can correct the earlier classification, but should not change because of how the task turned out. The correction is kept separately in `corrections.jsonl` and is used by `stats --tasks` and `stats --export` |

While a task is running, the returned text includes its progress:

```
task: 01a2...
status: running
now: model thinking (2.1k tokens this turn)
progress: turn 18, tool calls 23/160, verify 1/3, 6m12s of 60m00s
context: 46.3k tokens
last tool: edit_file src/parser.rs
To wait without polling, run `handdown wait 01a2...` as a background command ...
```

Example report:

```
task: 019ad3...
status: success
changed: src/lib.rs (+18 -3)
verify: `cargo test --quiet` passed
work: 8 model turns, 9/160 tool calls, 1/3 verify attempts, 1m05s
time: model 47s (72%), verify 11s (17%), tools 5s (8%), other 2s (3%)
local model: iq3_s (strata), reasoning medium, peak context 7.2k tokens, output 2.4k tokens (reasoning 1.1k)
note: parse_percent now returns Result ...
```

- The `time:` line right after `work:` shows where the run's time went: model, tools, snapshots, checks, verify and screenshots, each with its share of the total time; a phase under 1 second is left out.
- `changed:` in the report marks new and deleted files: `src/new.rs (new, +40)`, `src/old.rs (deleted, -30)`. A moved file appears as one `deleted` plus one `new`.
- When few tool calls or little time remain, the local model gets one reminder to stop exploring and wrap up.
- If the tool calls run out and files were changed, handdown still runs verify once, and the report says `(run after the tool-call limit)`. If verify passes, the status is `success` and the `note` says the model did not call finish itself, so the work may be incomplete and should be checked against the diff; if it fails, the status stays `gave_up`. Verify is not run when the task stops because time ran out.
- A failed verify shows an excerpt that keeps the errors (see the verify section): the model gets up to 120 lines, the report's `verify: … FAILED` block up to 40. A `finish` that repeats after a failed verification without any file change is refused once, without counting an attempt.
- The model can also pause a task with a question (its `ask_cloud` tool): the task then ends `needs_input`, and the report carries the question as a `question:` line. Answer it with `continue_task`, passing the answer as `instruction` (required then); the answer is sent to the model and the task keeps the files it already changed. A task gets at most `[limits] max_questions` questions over all its runs (default 1, `0` = the model never gets the tool). Older versions cannot read a task in this status, so upgrade every handdown on the machine together.
- The 3rd identical call (same tool, same arguments and same result, with no file changed in between) gets one reminder to do something different; the 5th stops the task as `gave_up`.
- At 75% of the model's context window the model gets one reminder to wrap up; at 90% the task stops as `gave_up` and should not be continued (delegate the remaining work as a new task). The window comes from `[llm] context_length`, else from the server's `/models`; without it there is no such guard. The report shows it as `peak context X of Y tokens`. If your server reports one total shared by several slots (llama.cpp `--parallel`), set `context_length` yourself.
- `prompt computed … (cache hit …%)` at the end of the `local model:` line is how much prompt the local GPU actually computed and the prefix cache hit rate. It is omitted if any turn reported no cache information.
- For files over 256 KiB, `read_file` refuses a call without `start_line` / `end_line` and tells the model to locate the spot with `grep` first. `grep` truncates matching lines longer than 300 characters. `node_modules` is not blocked (some frameworks keep their documentation there).

## Waiting for results without polling

Every `await_task` makes the cloud agent re-read the whole conversation, so polling a long task is expensive. Use `handdown wait <task_id>` instead: it waits until the task ends, then prints the same report as `await_task`. It prints nothing while waiting. Run it as a background command and no polling is needed:

| Client | How | Cloud calls |
|---|---|---|
| Claude Code | Bash tool with `run_in_background: true`; you are notified when the command exits | no polling |
| Antigravity CLI | `run_command` with `WaitMsBeforeAsync: 500` (run in the project directory), then end the turn; you are woken when the command exits | no polling |
| Codex CLI | `exec_command`, then wait with `write_stdin` (empty `chars`, `yield_time_ms: 300000`); it returns as soon as the command exits | at most 1 per 5 minutes |
| Other | `await_task` | 1 per 50 seconds |

- Exit codes: 0 means the task has ended (successfully or not; see the report); 2 means the task id was not found; 3 means `--timeout-secs` expired first.
- The guidance `handdown init` writes into CLAUDE.md / AGENTS.md already includes this table, so the cloud agent follows it on its own.
- `wait` searches upward from the current directory for `<project>/.handdown/tasks/<task_id>/`, so running it inside the project is enough, even if a sandbox cannot see the global data directory. Only when that fails does it consult the index in the global data directory (if you set `HANDDOWN_DATA_DIR` only in the MCP client's settings, give `wait` the same variable).
- When you delegate several independent tasks, wait for all of them with one command: `handdown wait <id1> <id2> ...`. It returns once all have ended and prints the reports in command-line order, separated by a blank line. Any unknown id exits with 2 immediately; when `--timeout-secs` expires it exits with 3, printing reports for finished tasks and progress for the rest. Tasks in the same project queue and run one at a time anyway, so this saves cloud wake-ups, not run time.

## Why a task did not succeed, and stats

When a delegated task did not end in `success`, its report carries a `failure:` line that names the reason from what handdown knows for sure (the final status, why the model was stopped, how the verify command ended) and says what to do next: `failure: <kind> — <next step>`. `success` and `needs_input` have no such line. The ten kinds and what each one suggests:

| Kind | What happened | What to do next |
|---|---|---|
| `verify_failed` | the verify command exited non-zero | read the error below; if the change heads the right way, call continue_task |
| `verify_timeout` | verify ran past `verify_timeout_secs` | make it faster or raise `verify_timeout_secs`, then call continue_task |
| `verify_command_not_found` | the verify command never started (it does not exist) | fix `verify` in `.handdown.toml` or pass a working one; the code may be fine |
| `tool_limit` | the model stopped at `max_tool_calls` | call continue_task with extra_tool_calls, or split the task |
| `time_limit` | the task ran out of time | call continue_task to go on, or split the task |
| `repeated_call` | the model kept repeating one call | call continue_task with an instruction that unblocks it, or fix it yourself |
| `context_full` | the context window filled up | delegate the remaining work as a new task; do not continue_task |
| `model_server` | the model server could not answer | check the model server with handdown_status, then call continue_task |
| `cancelled` | the task was cancelled | call continue_task to resume, or revert_task to undo |
| `other` | none of the above (for example interrupted) | read the note below |

**Every run is kept.** When a run ends, handdown appends one line of numbers to `<data>/stats.jsonl` and saves the report of that run as `report-<run>.txt` in the task's folder (`<project>/.handdown/tasks/<task_id>/`). A record holds only numbers and identifiers: handdown's build id, the task id and project path, which run of the task, when it started and ended, the final status and failure kind, the model name, turns, tool calls, verify attempts, the time each phase took, and prompt / cached token counts. Newer records also hold the server, reasoning level, context window, peak context, completion tokens, maximum tool calls, task type and size, files changed, added and removed lines, language, and the GPU, VRAM and system RAM from `[hardware]`. **It holds no task text, no code, no commands and no command output.** A run whose process was killed leaves nothing behind, old tasks are not back-filled, and a record that cannot be written (for example a read-only data directory) never changes the task's result. Half-written last lines left by a killed process are skipped, never mixed into the next record.

`handdown stats` adds the records up:

```bash
handdown stats                   # everything recorded on this computer
handdown stats --last 30d        # only tasks whose last run ended within the window (30d or 12h)
handdown stats --project D:\repo # only tasks of that project (or its subfolders); a deleted project still matches its records
handdown stats --json            # the same numbers as JSON
handdown stats --tasks           # newest tasks first, with status, delivery and project
handdown stats mark TASK_ID --delivery independent --type cross_file --size medium
                                 # record the same reviewer judgements from the command line
handdown stats mark TASK_ID --shortfall-cause model_limit --delegate-again split
                                 # the two after-the-fact judgements; at least one of the five fields is required
handdown stats --export          # write handdown-export.json in the current directory
handdown stats --export results.json
                                 # choose the file; an existing file is overwritten
```

```
handdown stats: 12 tasks, 15 runs (last 30d)
success: 9/11 (82%), 2 of them unverified
waiting for an answer: 1
continued: 3 tasks
failures: tool_limit 1, verify_failed 1
time per task: median 4m10s, p90 12m30s
time: model 71%, verify 15%, tools 5%, other 9%
prompt cache hit: 83%
skipped 2 unreadable lines
```

- The success rate counts the tasks that were not waiting for an answer (`needs_input`), so it is `-` when every recorded task is still waiting. `unverified` counts successful tasks whose last run never ran verify.
- `continued` counts tasks with more than one run; each run is one record, so a continued task shows under both `runs` and `continued`.
- Failures are counted per task, from its last run, most first. `time per task` is the total time of each task's runs (median and P90 by nearest rank). `time:` lists the phases whose rounded share is at least 1%, most first, as in a run's report; `prompt cache hit` covers the runs whose server reported cache information.
- `skipped` counts lines that could not be read.

`stats --tasks` lists the newest tasks with their status, delivery and project. `stats mark` records the same delivery, task type, size, shortfall cause and delegate-again judgements as the `report_outcome` tool, in `<data>/corrections.jsonl`; the latest correction is used without changing the immutable run records. A judgement older than the task's last run is dropped, like delivery.

`stats --export [FILE]` writes grouped JSON and prints the same groups as a terminal table with counts only (no percentages), followed by the number of skipped tasks and the file path. Without `FILE` it overwrites `handdown-export.json` in the current directory. `--last` and `--project` select the same tasks as for the summary; `--export` cannot be combined with `--json` or `--tasks`.

The export format is 2 (from `ram_gb` and the two judgement count objects). Each group is identified by `server`, `gpu`, `vram_gb`, `ram_gb`, `model`, `reasoning`, `context_window`, `task_type`, `size` and `language`. It contains sorted, unique `handdown_versions` without build hashes, `tasks`, `continued`, verify counts (`success`, `unverified`, and only non-zero failure kinds), all five delivery counts (`independent`, `assisted`, `partial`, `failed`, `unconfirmed`), and, in the JSON only, two after-the-fact count objects with every key always present: `shortfall_cause` (`unclear_task`, `model_limit`, `task_too_large`, `verify_or_env`, `other`) and `delegate_again` (`yes`, `split`, `no`), each also with an `unreported` key for tasks with no (or a stale) judgement, and nearest-rank medians of `secs`, `turns`, `tool_calls`, `max_tool_calls`, `peak_context`, `completion_tokens`, `files` and `lines` (added + removed). Missing values are `null`; unknown task type and size are `unspecified`. Runs are merged by task id: seconds, turns, tool calls and completion tokens add up, files and lines come from the last run, `max_tool_calls` comes from the last run, and `peak_context` is the largest over runs. The file's `note` explains that verify is the result at the time of the task and that delivery, shortfall_cause and delegate_again were reported afterwards.

The export leaves out project names and paths, task text, task ids and times. A model name that looks like a path is reduced to its last component (`D:\m\x.gguf`, `/home/a/x.gguf`, `~/m/x`, `x.gguf`), while ids such as `Qwen/Qwen3-32B` are kept. Tasks with no run containing a `server` (older records) and tasks whose last status is `needs_input` are omitted and counted as skipped; the skipped count is printed but not serialized. If nothing can be exported, no file is written and the command says why. Group order is deterministic.

The data directory is `%LOCALAPPDATA%\handdown\data` on Windows and `~/.local/share/handdown/` on Linux (`HANDDOWN_DATA_DIR` overrides it). Exit codes: 0, also when no record matches; 1 when the record file cannot be read; 2 when `--last` is not a `30d` / `12h` window or when output flags conflict.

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
- With an Exa key configured it can also search and read trusted sites: see [Web search](#web-search-optional).
- Read dependency sources: these tools also accept `dep:<package>/<path>` (for example `dep:windows-sys/src/lib.rs`), so the model can confirm a package's real API instead of guessing module paths. `list_dir` on `dep:` lists the available packages; when a package has several versions, write `dep:package@version`. The scope is only Rust registry packages that are listed in the project's `Cargo.lock` and already present in `$CARGO_HOME/registry/src` (`~/.cargo` if unset): git and path dependencies are not listed, packages never built are not found, and nothing is downloaded. Searches under `dep:` ignore `.gitignore`, and a `grep` or `glob` running over 10 seconds is stopped with a hint to narrow the scope. All write tools refuse `dep:`.
- Edit: `edit_file` (exact search/replace; CRLF/LF line endings are preserved; `old_text` must occur exactly once, unless `replace_all` is set, which replaces every occurrence of it in that file, substrings included, and is an error on zero matches; it can also take `edits` to change several places in one or more files at once, each item may have its own `path` (without one the top-level `path` is used), up to 50 items, applied in order, all or nothing: nothing is written until every item matched), `create_file`, `delete_file` (deletes one file), `move_file` (moves or renames one file; the destination must not exist; imports and references are not updated), `move_lines` (cuts a range of lines from one file and pastes it into another, creating the destination when it is missing; the first and last line's text must be given so a stale line number is refused; line endings follow the destination; imports and references are not updated). Delete, move and move_lines handle single files only, not directories or symlinks, and can be undone with `revert_task`.
- Checklist: `todo_write` (the model's own list of steps, replaced as a whole; it changes no files and verifies nothing).
- **It has no shell.** The server runs the verify and `check` commands from your configuration and the [named commands](#configuration) (the model can trigger `check` and the named ones but cannot change them); on timeout the whole process tree is killed.
- Each task has limits on tool calls, verify attempts and total time. Whatever the outcome, changes are kept and nothing is committed automatically.

## codegraph (optional)

After you build an index with `codegraph init` in the project, handdown starts `codegraph serve --mcp` automatically and gives the local model 6 more query tools: `codegraph_node`, `callers`, `callees`, `impact`, `search`, `explore`. They query precisely by symbol name, so the model does not have to read whole files. Projects without `.codegraph/` fall back to `grep` plus `read_file`.

The codegraph executable is detected automatically: first on PATH, then `%LOCALAPPDATA%\codegraph\current\bin\codegraph.cmd` on Windows and `~/.local/share/codegraph/current/bin/codegraph` on Linux. If none is found, set the full path in `[codegraph] command` in the global config.

## Using several clients at once

Each client session starts its own handdown process. Strata handles one request at a time and the others queue. When several tasks run at once their requests take turns, and this does not flush Strata's prefix cache (tested). Within one session, tasks for the same project run one after another.

A running task writes a heartbeat to its status file every 15 seconds, so `await_task` and `handdown wait` from another client can wait for it. If the heartbeat has not updated for more than 60 seconds, the waiting side watches for 20 more seconds, and only if it still has not recovered does it conclude that the process running the task is gone and mark the task `interrupted`. This grace period keeps a task that is still alive from being misjudged after the computer wakes from sleep. A task can only be cancelled from the client that started it.

## Troubleshooting

- Call `handdown_status` first to confirm the server is reachable.
- The log is `logs/handdown.log` in the data directory. Each task also has `logs/<task_id>.jsonl`, which records every turn's tool calls, token counts and `cache_n`.
- For more detailed logs, set the environment variable `HANDDOWN_LOG=debug`.
