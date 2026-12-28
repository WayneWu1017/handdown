# handdown reference

English | [繁體中文](reference.zh-TW.md)

Details you look up when you need them; see the [usage guide](usage.md) for the basics.

## Configuration details

It changes only those four keys under `[llm]` in the global config file, plus `[web] exa_api_key` if you give an Exa key (see [Web search](optional-features.md#web-search-optional)), and `[hardware]` if you give a GPU, VRAM or RAM (asked before the Exa key, only when the server is remote or detection finds nothing), and keeps comments and other settings. In interactive mode it first fetches the server's model list as a hint before asking for the model. After writing, it tries `<base_url>/models` once; if the server is unreachable you get a warning and the values are still saved. Other settings such as `limits` and `reasoning_effort` are edited by hand (see the example file below). **After switching servers, restart any open Claude Code / Codex session so it picks up the new settings.**

`[hardware]` in the global config records the GPU name, the total VRAM and the system RAM in GiB used by the server. Set them with `handdown config --gpu/--vram-gb/--ram-gb` rather than editing TOML; an empty GPU name, `vram_gb = 0` or `ram_gb = 0` means unknown. These values are attached to each new run record and are used to group the `stats --export` output. For a local server handdown can also detect the GPU and VRAM with `nvidia-smi` and the RAM from the system (Windows `GlobalMemoryStatusEx`, Linux `/proc/meminfo`; other systems unknown), rounded to the nearest GiB and never up to a power of two; RAM detection does not depend on nvidia-smi. Configured values win, and a remote server never triggers detection of the computer running the CLI (its RAM is only ever the configured value). When `handdown config` moves the address to another computer (all local addresses count as this one), all three values are cleared unless the same command gives new ones.

**Task records live in the project.** Each task's status, conversation history (used by `continue_task`) and pre-change snapshots (used by `revert_task`) are in `<project>/.handdown/tasks/<task_id>/`. The folder contains its own `.gitignore` with `*`, so it never enters git and your `.gitignore` needs no change. The local model cannot read or modify it. It is not the same thing as `.handdown.toml`, the config file. `handdown uninit` keeps `.handdown/` because the snapshots may still be useful; delete it yourself when you no longer need it.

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

**Files a command changes.** `run_command` and `run_check` compare the project's files before and after. Changed, new and deleted files that no editing tool wrote are listed apart, under `changed while commands ran`: handdown cannot tell whether the command or someone else working in the project changed them, so `revert_task` leaves them unless `force` is true. A file the editing tools also wrote stays under `changed`; a revert takes back the edits, and only `force` also takes back what had changed before them. A text file whose lines all ended in CRLF keeps CRLF when a command rewrites it with LF (`gofmt -w` does this on Windows), so a file that changed in nothing else is not counted. Files that run commands or instruct agents are put back, ignored ones included (the inside of ignored directories is not looked at). Because someone else may have made that change, the replaced content is kept first as a `.bak` file in the task's folder, and the report names it in a `WARNING` line; if no copy can be saved the file is left as it is. The `format` command, and any named command whose line or `package.json` script passes `--fix` or `--write`, keeps its result only for files the task changed; other files it touched are put back to their content before the command, the replaced content is kept first in the task's folder, and the report names them in a `WARNING` line. A file someone else changed while it ran is put back too, so restore it from the saved copy. Ignored files are otherwise not tracked, with one exception: a command that runs inside one of those folders (a working directory at it or below it) has its changes there tracked too, and `revert_task` can undo them; a command run from the project root does not track changes inside these folders. Build output is not tracked either, with or without an ignore rule: `node_modules`, `__pycache__` and folders that carry a standard `CACHEDIR.TAG` (such as Cargo's `target`). If a command changes what is ignored, new files are not recorded, so that `revert_task` never deletes a file that was already there. When the files that are not ignored are over 100 MB, `run_command` is not offered and `run_check` runs without this tracking. A file you or another client edits while a command runs still appears in the report (under `changed while commands ran`, and in the diff); use a separate git worktree when two agents work at once. A file of the task that someone else changed between two of its steps is named on an `also changed by someone else` line, and `revert_task` leaves it unless `force` is true; a change made while a command runs cannot be told apart.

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
- At 75% of the model's context window the model gets one reminder to wrap up; at 90% the task stops as `gave_up` and should not be continued (delegate the remaining work as a new task). The window comes from `[llm] context_length`, else from the server's `/models` (for `ollama`, from `/api/ps` once the model is loaded); without it there is no such guard. A server that refuses a request because it no longer fits the window ends the task the same way. The report shows it as `peak context X of Y tokens`. If your server reports one total shared by several slots (llama.cpp `--parallel`), set `context_length` yourself.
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

**Every run is kept.** When a run ends, handdown appends one line of numbers to `<data>/stats.jsonl` and saves the report of that run as `report-<run>.txt` in the task's folder (`<project>/.handdown/tasks/<task_id>/`). A record holds only numbers and identifiers: handdown's build id, the task id and project path, which run of the task, when it started and ended, the final status and failure kind, the model name, turns, tool calls, verify attempts, the time each phase took, and prompt / cached token counts. Newer records also hold the server, reasoning level, context window, peak context, completion tokens, maximum tool calls, task type and size, files changed, added and removed lines, language, the GPU, VRAM and system RAM from `[hardware]`, and how often check and verify commands ran again on unchanged files (`check_runs`, `check_repeats`, `verify_repeats`; `verify_attempts` is the number of verify runs). **It holds no task text, no code, no commands and no command output.** A run whose process was killed leaves nothing behind, old tasks are not back-filled, and a record that cannot be written (for example a read-only data directory) never changes the task's result. Half-written last lines left by a killed process are skipped, never mixed into the next record.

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
repeated on unchanged files: check 3/20 (15%), verify 2/41 (5%)
skipped 2 unreadable lines
```

- The success rate counts the tasks that were not waiting for an answer (`needs_input`), so it is `-` when every recorded task is still waiting. `unverified` counts successful tasks whose last run never ran verify.
- `continued` counts tasks with more than one run; each run is one record, so a continued task shows under both `runs` and `continued`.
- Failures are counted per task, from its last run, most first. `time per task` is the total time of each task's runs (median and P90 by nearest rank). `time:` lists the phases whose rounded share is at least 1%, most first, as in a run's report; `prompt cache hit` covers the runs whose server reported cache information.
- `repeated on unchanged files` counts, over all runs of the selected tasks, how often a check command or the verify command ran again while the content of the task's touched files was still what it had been before the previous check (or verify) ran, in this run of the task or an earlier one: repeats / runs, with the same rounding as the other percentages. Only records that have the numbers count; a part with 0 runs is left out, and the whole line goes when both have 0 runs. `--json` carries the same raw numbers. Changes by others to files the task never touched are not detected.
- `skipped` counts lines that could not be read.

`stats --tasks` lists the newest tasks with their status, delivery and project. `stats mark` records the same delivery, task type, size, shortfall cause and delegate-again judgements as the `report_outcome` tool, in `<data>/corrections.jsonl`; the latest correction is used without changing the immutable run records. A judgement older than the task's last run is dropped, like delivery.

`stats --export [FILE]` writes grouped JSON and prints the same groups as a terminal table with counts only (no percentages), followed by the number of skipped tasks and the file path. Without `FILE` it overwrites `handdown-export.json` in the current directory. `--last` and `--project` select the same tasks as for the summary; `--export` cannot be combined with `--json` or `--tasks`.

The export format is 2 (from `ram_gb` and the two judgement count objects). Each group is identified by `server`, `gpu`, `vram_gb`, `ram_gb`, `model`, `reasoning`, `context_window`, `task_type`, `size` and `language`. It contains sorted, unique `handdown_versions` without build hashes, `tasks`, `continued`, verify counts (`success`, `unverified`, and only non-zero failure kinds), all five delivery counts (`independent`, `assisted`, `partial`, `failed`, `unconfirmed`), and, in the JSON only, two after-the-fact count objects with every key always present: `shortfall_cause` (`unclear_task`, `model_limit`, `task_too_large`, `verify_or_env`, `other`) and `delegate_again` (`yes`, `split`, `no`), each also with an `unreported` key for tasks with no (or a stale) judgement, and nearest-rank medians of `secs`, `turns`, `tool_calls`, `max_tool_calls`, `peak_context`, `completion_tokens`, `files` and `lines` (added + removed). Missing values are `null`; unknown task type and size are `unspecified`. Runs are merged by task id: seconds, turns, tool calls and completion tokens add up, files and lines come from the last run, `max_tool_calls` comes from the last run, and `peak_context` is the largest over runs. The file's `note` explains that verify is the result at the time of the task and that delivery, shortfall_cause and delegate_again were reported afterwards.

The export leaves out project names and paths, task text, task ids and times. A model name that looks like a path is reduced to its last component (`D:\m\x.gguf`, `/home/a/x.gguf`, `~/m/x`, `x.gguf`), while ids such as `Qwen/Qwen3-32B` are kept. Tasks with no run containing a `server` (older records) and tasks whose last status is `needs_input` are omitted and counted as skipped; the skipped count is printed but not serialized. If nothing can be exported, no file is written and the command says why. Group order is deterministic.

The data directory is `%LOCALAPPDATA%\handdown\data` on Windows and `~/.local/share/handdown/` on Linux (`HANDDOWN_DATA_DIR` overrides it). Exit codes: 0, also when no record matches; 1 when the record file cannot be read; 2 when `--last` is not a `30d` / `12h` window or when output flags conflict.

## Using several clients at once

Each client session starts its own handdown process. Strata handles one request at a time and the others queue. When several tasks run at once their requests take turns, and this does not flush Strata's prefix cache (tested). Within one session, tasks for the same project run one after another.

A running task writes a heartbeat to its status file every 15 seconds, so `await_task` and `handdown wait` from another client can wait for it. If the heartbeat has not updated for more than 60 seconds, the waiting side watches for 20 more seconds, and only if it still has not recovered does it conclude that the process running the task is gone and mark the task `interrupted`. This grace period keeps a task that is still alive from being misjudged after the computer wakes from sleep. A task can only be cancelled from the client that started it.

## Upgrading from llm-bridge

handdown was called llm-bridge up to v0.10.0. Nothing is migrated automatically.

1. The old install URL and `llm-bridge-update` do not give you the new versions. Install with the command in step 1 of the [README](../README.md#installation).
2. The global settings are not carried over: run `handdown config` again, or copy your old `config.toml` to where `handdown config --show` says the new one lives.
3. In each project:
   - rename `.llm-bridge.toml` to `.handdown.toml`;
   - in a screenshot command, change `LLM_BRIDGE_SHOTS` to `HANDDOWN_SHOTS`;
   - run `llm-bridge uninit`, then `handdown init` (add `--local` if you used it before).
4. Restart any open Claude Code, Codex or Antigravity session. Until then it keeps running the old server, which does not protect `.handdown.toml`.
5. Tasks started with llm-bridge cannot be continued or reverted with handdown.
6. Once everything works, you can delete the old `llm-bridge` and `llm-bridge-update` executables, the old `llm-bridge` settings and data folders, and each project's `.llm-bridge/`.
