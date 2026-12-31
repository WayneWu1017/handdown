# Changelog

What changed in each release. Up to v0.10.0 handdown was called llm-bridge, and the
entries for those versions use the names of that time.

## Unreleased

## v0.21.9 - 2026-12-31

### Added

- `handdown models` now includes reviewed benchmark records for Muse-Glimmer 30B and Qwen4-35B-A3B on an RTX 5090.

## v0.21.8 - 2026-12-30

### Changed

- `handdown stats --export` writes a compact file, one group per line, so larger records still fit in the "Share model records" issue form.

### Fixed

- `handdown models` no longer counts six small test tasks that were in the first shared export.

## v0.21.7 - 2026-12-29

### Added

- You can share your records with the public model database: send `handdown stats --export` through the "Share model records" issue form or a pull request. `handdown models` includes the first shared export.

## v0.21.6 - 2026-12-29

### Changed

- The delegation guidance asks the cloud agent to delegate by pointing at an agreed plan instead of rereading and restating it, and not to reopen files just to see changes already in the report.

## v0.21.5 - 2026-12-28

### Fixed

- A named command that runs with `--fix` or `--write` (for example `lint` as `eslint . --fix`)
  no longer leaves changes in files the task did not touch: they are put back, as for `format`.

## v0.21.4 - 2026-12-28

### Changed

- The delegation guidance now tells the cloud agent to review the parts of a change that write,
  delete or query data before reporting success, and to send larger fixes back to the local model.
  Run `handdown init` again to update a project’s copy.

## v0.21.3 - 2026-12-28

### Changed

- A timed-out `run_check` or `run_command` now shows the last lines the command printed
  before it was stopped, so the model can tell where it hung, and says what usually keeps
  a command from exiting; a timed-out verification includes what the command printed as
  well. The same command may not run a third time on unchanged files: after its second
  timeout it is refused until a file changes, and a run that finishes resets its count.

## v0.21.2 - 2026-12-27

### Fixed

- With Ollama, handdown now learns the context window the model is served with, so a task
  wraps up before the window is full.
- A task no longer fails with `invalid message content type` after the local model answers
  nothing (seen with Ollama).
- A server's "prompt is longer than the context length" refusal is reported as
  `context_full`, not as `model_server`.

## v0.21.1 - 2026-12-26

### Fixed

- With `protected_tests` set, the local model is told from the start not to bend the code to
  a test that contradicts the task, but to ask or to say so. Before, it only heard this after
  trying to change a protected test.
- `repeated on unchanged files` now counts a check or verify that a continued task runs
  again on files unchanged since its previous run.

## v0.21.0 - 2026-12-25

### Added

- `handdown models` shows the tested records of the models on this computer's GPU: public
  submissions from other users next to this computer's own runs, with `--all` and `--by-size`.
  `handdown_status` appends the same records for the configured model, and the delegation
  guidance now points to them. Run `handdown init` again to get the new guidance.
- The run record gains `check_runs`, `check_repeats` and `verify_repeats`, and `handdown
  stats` gains a `repeated on unchanged files:` line (and the same numbers in `--json`):
  how often a check or verify command ran again while the task's touched files still held
  what they held before the previous one ran. Old records load without them.

### Changed

- A saved `ask_cloud` question is now marked in the conversation instead of being recognised
  by its wording; tasks paused by earlier versions are still recognised.

### Fixed

- A command running while the cloud client rewrites `.claude/scheduled_tasks.lock` no longer
  puts that file back or reports a protected-file `WARNING`.

## v0.20.0 - 2026-12-25

### Added

- `[hardware] ram_gb` records the inference machine's system RAM in GiB (`handdown config
  --ram-gb`, `--show`, and asked for in interactive `handdown config`). A local server
  detects it when unset (Windows `GlobalMemoryStatusEx`, Linux `/proc/meminfo`, rounded to
  the nearest GiB); a remote server only uses the configured value. The run record gains
  `ram_gb` (record `v` stays 1); old records load as unknown.
- `report_outcome` and `handdown stats mark` take two more after-the-fact judgements:
  `shortfall_cause` (why the task was not done right the first time) and `delegate_again`
  (whether a similar task would be delegated again). At least one of the five fields is
  required. They never change `task_type` or `size`.
- The export (`format` 2) gains a `ram_gb` group key and table column, and per group two
  count objects, `shortfall_cause` and `delegate_again` (JSON only), each with an
  `unreported` count.

### Changed

- The delegation guidance picks tasks by the work, not only its size: much unread code or much
  to write goes to the local model; what the cloud agent has already read and can finish in a
  few steps stays with it. It also covers layered front ends, non-ASCII input and `verify`
  commands. Run `handdown init` again in a project to get the new text.

### Fixed

- The MCP instructions gave the default tool-call limit as 120; it is 160.

## v0.19.0 - 2026-12-24

### Added

- `protected_tests` in `.handdown.toml` lists acceptance tests the local model may not change;
  changes by commands, verify included, are put back and reported.
- The report has a `tests:` line: whether existing tests were changed, and whether tests and
  implementation were written together.

### Changed

- When verify or check output is too long to show in full and four or more tests fail for the
  same cause, the excerpt shows the first failure, how many there are and a few test names,
  and leaves more room for the other failures. Recognised: `cargo test`, pytest, `go test`
  without `-v`, and Jest. Other output is excerpted as before.

### Fixed

- On Windows, a verify or check command that starts with `gradlew` or `mvnw` now runs when
  `NoDefaultCurrentDirectoryInExePath` is set (as it is under Claude Code).
- `handdown config` clears the recorded GPU and VRAM when the server address moves to another
  computer, so a remote server's values no longer override detection after you switch back.
  Values given with `--gpu` / `--vram-gb` in the same command are kept.

## v0.18.0 - 2026-12-23

### Added

- `handdown config` now also asks for the optional Exa key for the local model's web search;
  press Enter to skip it.
- `handdown stats --export [FILE]` writes your results as grouped JSON without project names,
  paths or task text, ready to share.
- Record how a delegated task turned out with the `report_outcome` tool or `handdown stats mark`;
  `handdown stats --tasks` lists the ids. `handdown config` can note the GPU and VRAM.
- `handdown init` writes a Rust quick `check = "cargo check --all-targets"` beside `verify`
  when it creates a new `.handdown.toml`; existing files are left unchanged.

### Fixed

- On Windows, creating a new file that would shadow a program used by a verify or check command is refused.

## v0.17.0 - 2026-12-23

### Added

- `handdown init --local` now sets up new git worktrees automatically: a `post-checkout` hook
  covers `git worktree add`, and `.worktreeinclude` covers Claude Code's own worktrees. Existing worktrees can run `handdown init --from-main`; foreign hooks and a custom
  `core.hooksPath` are left untouched.

## v0.16.2 - 2026-12-23

### Changed

- A task may now make 160 tool calls by default (was 120), so large multi-file tasks stop at
  the limit less often. A `max_tool_calls` set in your config still applies.

## v0.16.1 - 2026-12-22

### Fixed

- When `handdown init` keeps an existing `.handdown.toml` that has no `verify`, it now says
  to run it again with `--force` and shows the command it found, instead of reporting that
  none was detected.
- `handdown init --force` writes `verify` below the comments of a settings file that holds
  only comments, so `uninit` can still remove the file `init` created.

## v0.16.0 - 2026-12-22

### Added

- `handdown init` detects a verify command for projects that keep their code in subfolders
  (such as `backend` and `frontend`) and have no build file in the root.
- Git repositories that sit directly under the project root but are hidden by its
  `.gitignore` (a workspace of separate `backend/` and `frontend/` repos) are now
  searched, offer their commands, and have command changes inside them tracked.
- The local model has a `move_lines` tool that moves a block of lines from one file to
  another without retyping it, so splitting a file is faster and cannot mistype the code.

### Changed

- The `format` command now keeps only its changes to files the task changed; other files
  it reformatted are put back, with a copy of what was replaced.

## v0.15.0 - 2026-12-22

### Added

- A task that did not succeed now says why on a `failure:` line, with what to do next.
- `handdown stats` shows success rate, failure kinds and where the time went, from a local
  record of every run (no task text or code). Each run's report is also kept.

## v0.14.0 - 2026-12-21

### Added

- The report names files of the task that someone else also changed while it ran
  (`also changed by someone else`), and `revert_task` leaves them unless `force=true`.
- The report shows where the time of a run went: a `time:` line after `work:` lists the model,
  tools, snapshots, checks, verify and screenshots with the share of the total each took.

### Changed

- `revert_task` now leaves files that only changed while a command ran (a formatter's work, or
  someone else's edits); `force=true` undoes them too. The report lists them apart, under
  `changed while commands ran`.

### Fixed

- A protected file (such as `CLAUDE.md` or anything under `.claude/`) that someone else changed
  while a command ran is no longer lost: handdown still puts it back, but keeps a copy of the
  replaced content and warns about it in the report.
- The instructions handdown sends to the cloud agent state the current diff limits.

## v0.13.1 - 2026-12-20

### Changed

- The report attaches the `diff:` section only when the whole diff is also small in bytes
  (600 lines and 48000 bytes), so a minified one-line file cannot bloat it. It says so with a
  `diff omitted:` line when it left the diff out, and names the files missing from the attached
  diff on a `not in the diff:` line, each marked binary or too large.

### Fixed

- A verify or check command that prints a huge amount of output no longer makes handdown hold
  all of it in memory: only the start and the end of the output are kept, and the middle is
  replaced with a note saying how many bytes were left out.

## v0.13.0 - 2026-12-18

### Changed

- The report now includes the whole diff when it is 600 lines or fewer (it was 40), so the
  cloud agent need not run `git diff` for it.

### Fixed

- A command that leaves a background process running no longer holds up the verify or check:
  handdown stops those processes when the command ends, so later builds no longer fail on
  locked files, and handdown no longer waits for them until the timeout.

## v0.12.1 - 2026-12-16

### Fixed

- On Windows, a formatter such as `gofmt -w .` no longer turns a CRLF checkout into LF. Files
  it left alone apart from line endings are no longer listed as changed in the report, and the
  files the task did change keep CRLF and show their real line counts.

## v0.12.0 - 2026-12-16

### Added

- `handdown init` installs a `handdown` skill, to delegate a task when you ask for it:
  `/handdown` in Claude Code and Antigravity, `$handdown` in Codex. `uninit` removes it, and
  a `handdown` skill you wrote yourself is left alone.
- `delegate_task` works without `project_root` when the server runs in a folder that has a
  `.handdown.toml`. The report says which folder was used.

## v0.11.1 - 2026-12-15

### Fixed

- The final verify has its own timeout, `verify_timeout_secs` under `[limits]` (default 600
  seconds), so a test that hangs no longer holds the task for up to an hour.
- `await_task` says when it shortened a wait, and a running task no longer invites the cloud
  agent to poll it over and over.

## v0.11.0 - 2026-12-15

### Changed

- **Breaking:** llm-bridge is now handdown: the package, the commands, the MCP server and
  tool names, the project files and the environment variables. Nothing is migrated
  automatically; follow
  [Upgrading from llm-bridge](https://github.com/WayneWu1017/handdown/blob/main/docs/reference.md#upgrading-from-llm-bridge).
- Licensed under MIT or Apache-2.0.

### Fixed

- In a project with no ignore rule for them, build output such as `node_modules`,
  `__pycache__` and Cargo's `target` is no longer listed in reports as changed files, and no
  longer causes `run_command` to be withheld.

## v0.10.0 - 2026-12-14

### Added

- Named commands: the local model can format, lint, test and build by name (`run_command`).
  They are detected from the project (Cargo, Go, Flutter, Python, .NET, Maven, Gradle,
  `package.json`); `[commands]` in `.llm-bridge.toml` overrides or turns them off.
- Files that `run_command` and `run_check` change are recorded, so `revert_task` undoes them.
- `init` also detects a verify command for .NET, Maven and Gradle projects.

## v0.9.0 - 2026-12-14

### Added

- One `edit_file` call can change several files, all or nothing, and `replace_all` changes
  every occurrence.

### Fixed

- A failed verify or check shows the errors, not just the last lines of the output.
- Calling `finish` again after a failed verify without changing anything is refused once and
  does not use up a verify attempt.

## v0.8.0 - 2026-12-13

### Added

- Screenshot check: set `screenshot` in the project settings and llm-bridge compares the
  screens before and after a task, and sends broken layouts back to the local model. It needs
  a model and server that accept images; so far it has only been tested with Basalt.

## v0.7.0 - 2026-12-12

### Added

- Web search for the local model, limited to trusted sites (`web_search`, `web_fetch`). Set
  an Exa key with `llm-bridge config --exa-key`. Reports list everything that was sent.

### Changed

- The local model can no longer change files that run commands or instruct agents, such as
  `.llm-bridge.toml`, `.mcp.json`, `.claude/`, `.vscode/`, `CLAUDE.md` and `AGENTS.md`.

### Fixed

- On Windows, a verify command that starts with a quoted path runs correctly.

## v0.6.0 - 2026-12-11

### Added

- The local model can pause a task to ask a question; answer it with `continue_task`.
- A task wraps up before the model's context is full. The size comes from the config or the
  server's model list.
- A task that keeps repeating the same call is nudged, then stopped.

### Changed

- The default limits are now 120 tool calls and 60 minutes.
- Cloud agents are told to delegate anything a command can check, and to keep small edits and
  decisions that are yours.

## v0.5.1 - 2026-12-11

### Added

- `glob` tool to find files by name.
- `edit_file` takes a list of edits for one file.
- `todo_write` keeps a checklist, shown in the report and kept when a task is continued.

## v0.5.0 - 2026-12-11

Documentation only: English is now the default, with Traditional Chinese alongside. The tools
planned for this release are in v0.5.1.

## v0.4.0 - 2026-12-09

### Added

- [Basalt](https://github.com/jesdga95/basalt) server type.
- Choose the model per task with `delegate_task`'s `model`, on servers that can switch.
  `bridge_status` says whether yours can.
- A task that runs out of tool calls reports what it finished and what it did not.
- `--version` shows which commit was built.

## v0.3.0 - 2026-12-07

### Added

- The local model can read the source of your Rust dependencies (read-only `dep:` paths).
- `delete_file` and `move_file`, undone by `revert_task` like other changes.
- `run_check`: the local model can run a quick build or type check in the middle of a task.

## v0.2.0 - 2026-12-04

### Added

- Servers other than Strata: pick a server type with `llm-bridge config` (Ollama, llama.cpp,
  LM Studio, vLLM, or another OpenAI-compatible one; only Strata is tested).

### Changed

- Cloud agents are told to delegate big tasks, not small edits.

## v0.1.1 - 2026-12-03

### Fixed

- The API key prompt is no longer garbled on Traditional Chinese Windows.

## v0.1.0 - 2026-12-03

First release.

- An MCP server that lets a cloud agent hand coding work to a local model: `delegate_task`,
  `await_task`, `continue_task`, `cancel_task`, `revert_task` and `bridge_status`.
- The local model reads, searches and edits inside the project, then a verify command checks
  the result.
- `llm-bridge init` sets up Claude Code, Codex and Antigravity per project (`--local` keeps
  it out of git), `llm-bridge config` sets the model server, and `llm-bridge wait` waits for
  tasks in the background.
- Installers for Windows and Linux.
