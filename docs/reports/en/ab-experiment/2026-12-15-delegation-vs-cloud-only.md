# How does delegation change cloud usage? Qwen4-35B-A3B NVFP4 on 8 tasks × 2 runs × 2 arms

**English** | [繁體中文](../../ab-experiment/2026-12-15-delegation-vs-cloud-only.md)

> [Cloud comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

**How much does cloud usage change when an agent delegates work to a local model?** We compared the same cloud model on identical tasks from the same starting code. One workflow requested delegation through handdown. The other used the cloud agent alone. Earlier field reports lacked a control group, and local model tests ran without a cloud agent.

- **Test date**: `2026-12-15`
- **handdown version**: `0.11.0` (release build; the two issues mentioned in section 4 below were fixed in `0.11.1`)
- **Inference host**: `win-5060ti` (single GPU, one request at a time)
- **Engine**: `basalt` (version unconfirmed)
- **Local model**: `Qwen4-35B-A3B NVFP4` (`Qwen4-35B-A3B-NVFP4`, `reasoning_effort` chosen by the cloud assistant per task)
- **Cloud environment**: Claude Code `2.1.347`, model `claude-sonnet-5-5`, default reasoning effort, Pro subscription; `claude -p` non-interactive mode, a fresh session for every cell
- **Scale**: `8` tasks × `2` runs × `2` arms = `32` runs, all valid (no cells excluded for environment problems; `2` cells were voided and rerun after an error on our side, see §3)

## 1. Method

### The only difference between arms

| | Arm A (delegation) | Arm B (cloud-only) |
| --- | --- | --- |
| Project contains handdown (`.mcp.json`, guidance, `.handdown.toml`) | Yes | No |
| Task description ends with an extra sentence: "This project has handdown set up. Please use handdown's delegate_task to hand the implementation to the local model, then check the result and confirm verification passes." | Yes | No |
| Cloud model, reasoning effort, body of the task description, starting code, available tools (Bash, Read, Edit, Write, Glob, Grep), permission mode | Same | Same |

**Why request delegation explicitly?** In a pilot without that instruction, the cloud agent called `delegate_task` on `0/2` tasks (about `46` and `295` lines). Both arms would have used the same workflow. This experiment measures the effect of asking the agent to delegate. The pilot is too small to estimate how often it would delegate on its own.

### Tasks and starting points

Each task is taken from a real project's git history: use the parent of some real commit as the starting point, put in that commit's test files, so the starting point is fully red tests, and "done" is defined as the same verification command turning green. The task description states the goal, the files to add or modify, "the tests are the acceptance criteria, do not change the tests," and the verification command; it gives no implementation. The projects have been de-identified; only the tech stack and size remain:

| Code | Tech stack and task | Size | Local lines added (arm A both runs, excluding auto-generated files) |
| --- | --- | --- | --- |
| T1 | Go backend: route override decision | Small | 78 |
| T2 | C++ control program: add a motion-control phase | Small | about 84, about 67 |
| T3 | Go backend: database migration and cache logic | Medium | about 115 (for run 2, see §3) |
| T4 | TypeScript frontend: API client | Medium | about 264, about 238 |
| T5 | Desktop app frontend: themes and localization | Medium | about 355, about 293 |
| T6 | Desktop app frontend: metrics statistics module | Large | 374, 482 |
| T7 | Rust backend: multi-threaded process supervisor | Large | about 460, about 423 |
| T8 | Python service: multi-file API feature | Large | about 778, about 636 |

### Isolation and measurement

- Every cell runs in a fresh directory (code checked out from git, without the project's planning docs or answers), deleted after the run; the starting point is marked with `git`, and results are kept as the final `git diff`.
- The verification command is rerun by the experiment harness after each cell; **the cloud's report is not trusted**; the harness also checks whether test files were modified (`0` times out of `32`).
- Dependencies (`node_modules`, Python virtual environments, `cargo` target) use throwaway copies, so neither the cloud nor the local model writes into your original project.
- The order of the two arms is randomized, with A and B executed as adjacent pairs.
- **Cloud usage** comes from Claude Code's own session records (including sub-tasks), deduplicated by message id. Usage is measured in "weighted tokens," weighted by the Sonnet 5.5 price ratio: `input 1`, `output 5`, `cache write 1.25` (`2` for 1-hour cache), `cache read 0.05`. The amount computed with this weight set matches `total_cost_usd` reported by `claude` exactly (checked item by item during the pilot run). Net saving = `(B − A) / B`, taking the median of the two runs per task.

## 2. Results

### Per task

| Task | A weighted median | B weighted median | Net saving | A delegations | A / B pass rate | A / B wall clock (seconds) |
| --- | ---: | ---: | ---: | --- | --- | ---: |
| T8 Python service (large) | 60,716 | 168,764 | **64.0%** | `2/2` | `100%` / `100%` | 122 / 61 |
| T5 themes and localization (medium) | 50,774 | 102,360 | **50.4%** | `2/2` | `100%` / `100%` | 100 / 46 |
| T2 C++ control (small) | 49,826 | 85,341 | **41.6%** | `2/2` | `100%` / `100%` | 41 / 32 |
| T3 Go cache (medium) | 50,889 | 80,471 | **36.8%** | `2/2` | `100%` / `100%` | 50 / 31 |
| T6 metrics statistics (large) | 64,857 | 88,689 | **26.9%** | `2/2` | `100%` / `100%` | 53 / 40 |
| T1 Go override (small) | 80,500 | 90,945 | 11.5% | `1/2` | `100%` / `100%` | 56 / 33 |
| T7 Rust supervisor (large) | 143,554 | 140,715 | −2.0% | `2/2` | **`50%`** / `100%` | 1,096 / 84 |
| T4 API client (medium) | 78,050 | 58,628 | **−33.1%** | `2/2` | `100%` / `100%` | 53 / 26 |

### Totals

- Median net saving across tasks: **`31.8%`**.
- Sum of weighted usage across all `32` runs: A `1,158,330`, B `1,631,829`, **net saving `29.0%`**.
- After excluding T7 (where the local program deadlocked), the other seven tasks total a net saving of `35.5%`.
- Amounts reported by `claude` (API prices): arm B's `16` runs about US$`3.26` total; arm A's `15` runs about US$`2.11` total (the `1` run I aborted reported no amount; it is included in the percentages above via the weighted values).
- Cloud output tokens: arm A `54,743` total, arm B `100,594`, about `46%` less, meaning the local model really did type on the cloud's behalf.

### Reading this table

- **Large tasks save more, small tasks save less.** The biggest saving was T8 (the cloud does not have to write about `640`–`780` lines itself, saving `64%`). T1 and T2, small tasks, vary: on T1 the cloud judged once that it "is not worth it" and did not delegate, and on another run it delegated and saved.
- **Two tasks were not savings but more expensive or flat**:
  - **T4**: doing it itself, the cloud only needed `5` calls and `58k` weighted (its lightest task); after delegation it has to write the task, wait, read the report, and check, so arm A's two runs are `61k` and `95k`. The second run delegated `2` times.
  - **T7**: see the next section. The pass rates differ, so `−2.0%` is not "flat" but "used about the same cloud usage and failed to finish once."
- **Arm A takes longer in wall-clock time**: arm A totals about `3,144` seconds, arm B about `702` seconds (T7's two runs account for `2,192` seconds). Excluding T7, A is about `1.8` times B. What is saved is cloud usage, not time.
- "Pass" on all tasks only means the verification command went green; **no one has read the quality of the code the local model wrote**.

## 3. Observations

**The local program deadlocked on T7.** Both arm A runs of the multi-threaded Rust task went badly:
- `A-1`: the local task was at round `61`, at `7` minutes `42` seconds, when the cloud assistant canceled it on its own, then wrote the program itself and passed verification. Total `9` minutes, weighted `182,802`, about `30%` more expensive than arm B.
- `A-2`: the code the local model wrote made `cargo test` hang (CPU used only `0.1` seconds; the test never receives events). handdown's final verification had no timeout of its own, limited only by "the remaining time of the whole task" (capped at `3600` seconds), so this run hung for over ten minutes. I manually killed the stuck test program twice; after the second time, the local model found and fixed a deadlock on its own (it described it as two locks acquired in opposite order), handdown's verification passed and reported `success`, but when the cloud reran `cargo test` itself it hung again (possibly another intermittent deadlock, unconfirmed). I aborted this cell about `2` minutes before its own `400`-second timeout, recorded as a failure. **This cell was cut short by hand**; its usage and result do not represent what it would have looked like running to completion naturally.
- While waiting for the local model, the cloud used `await_task`, but it can wait at most `50` seconds per call, so a full model call round is needed to "poll" every ~`50` seconds; `A-2` polled `6` times within `15` minutes, and weighted usage accumulated accordingly.

**An error on our side (excluded, rerun).** To keep the agent from writing into the original project's `node_modules`, I copied it into a throwaway copy; the copy folder was not named `node_modules`, Node could not find the packages, and both arms failed verification on T4's first round. This was unrelated to the model; those two cells' results were removed, and after the fix the original commit's implementation was confirmed to pass `4` tests, then the task was rerun. About US$`0.4` wasted. The starting-point check (tests are red) cannot catch this kind of problem, because a broken environment and unimplemented code both look like failures to the check; we now separately use the original commit's implementation to confirm in the new environment that T4 and T8 can turn green; the other tasks' arm B runs all passed in the new environment, which counts as confirmed.

**The local model changed many unrelated files (T3 run 2).** On this run the local model reported modifying `26` files, of which `23` had exactly the same number of added and deleted lines (e.g., `+441 -441`), suspected to be only line-ending changes; I did not verify each reason. Verification still passed, but the diff the cloud saw was therefore large; the cloud assistant needs to check this kind of change, and "local lines added" cannot be taken directly as output volume.

We found no changes to test files or leakage of local edits into cloud-only runs. The logs confirmed that every arm `A` run loaded handdown and every run used `claude-sonnet-5-5`.

## 4. Recommendations

This section is my judgment after reading the numbers, not measured facts.

1. **Treat task size as the delegation threshold.** Below about `40` lines, or tasks the cloud can finish in a few rounds itself (T4), the back-and-forth cost of delegation exceeds the savings; tasks of `300`+ lines, multi-file, with a clear verification command (T8, T5, T6) are stably worth it. This matches handdown's guidance, and the numbers support it.
2. **When the local model writes multi-threaded or synchronization code, someone must supervise.** T7 is the only task in this batch that produced a deadlock, and the only one whose pass rate dropped. For tasks involving threads, process management, locks, and channels, it is recommended that the cloud do them itself, or that after delegation you read the local code yourself before verifying; do not just trust `success`.
3. **The final verification needs its own timeout.** Otherwise a stuck test can hold up the task and the cloud assistant waiting on it for up to an hour. `v0.11.1` has the fix: a new `verify_timeout_secs`, default `600` seconds, and on timeout it tells the local model this is a hang rather than an ordinary failure.
4. **Do not let the cloud poll.** Every `await_task` is a full model call round. Clients that support background commands should use `handdown wait`; the same fix writes "the wait time requested by the cloud was shortened" and "recommend using a background command" into the returned text.

## 5. Limitations

- **The sample is small**: only `2` runs per cell, single-task percentages have noise, and overall trends are more reliable than individual tasks. Only `8` tasks and `5` tech stacks; no frontend screenshot verification, long-running tasks, or tasks requiring web search.
- **Arm A was explicitly asked to delegate.** See §1.
- **Only cloud usage was measured; local cost was not**: electricity, wait time, and the quality of the local model are not part of the net saving.
- **The cloud is a single model at default effort**: changing the cloud model or reasoning effort would change the delegation threshold.
- **Weighting is only an estimate**: how much real quota is deducted depends on the subscription plan; this uses price ratios.
- **No sandbox**: the cloud agent has unrestricted Bash and could in principle go read the finished code in the original project. Nothing in the directory, paths, or task description points there; the final `diff` was saved for every cell, so particularly cheap cells can be checked after the fact.
- This is a **single machine and a single local model**: `Qwen4-35B-A3B NVFP4` on `win-5060ti`.

## Appendix of individual runs

> **Data coverage.** The original report lists 32 runs in total. Its appendix contains 28 rows and omits the four T8 runs. The [published dataset](../../../benchmarks/data/ab-experiments.json) uses the reported group totals. Summing the visible rows alone gives different totals.

Usage is weighted tokens. "Delegations" is the number of `delegate_task` calls; "Local status" is the final status of the handdown task.

| Task | Arm | Run | Weighted usage | Verification | Delegations | Local status | Wall time (s) |
| --- | --- | ---: | ---: | --- | ---: | --- | ---: |
| T1 | A | 1 | 111,696 | Pass | 0 | — | 41 |
| T1 | A | 2 | 49,305 | Pass | 1 | `success` | 71 |
| T1 | B | 1 | 94,817 | Pass | — | — | 34 |
| T1 | B | 2 | 87,073 | Pass | — | — | 31 |
| T2 | A | 1 | 51,396 | Pass | 1 | `success` | 46 |
| T2 | A | 2 | 48,256 | Pass | 1 | `success` | 36 |
| T2 | B | 1 | 84,304 | Pass | — | — | 30 |
| T2 | B | 2 | 86,378 | Pass | — | — | 33 |
| T3 | A | 1 | 47,241 | Pass | 1 | `success` | 48 |
| T3 | A | 2 | 54,537 | Pass | 1 | `success` | 52 |
| T3 | B | 1 | 78,629 | Pass | — | — | 30 |
| T3 | B | 2 | 82,313 | Pass | — | — | 31 |
| T4 | A | 1 | 60,893 | Pass | 1 | `success` | 53 |
| T4 | A | 2 | 95,206 | Pass | 2 | `success` | 53 |
| T4 | B | 1 | 58,564 | Pass | — | — | 26 |
| T4 | B | 2 | 58,693 | Pass | — | — | 26 |
| T5 | A | 1 | 50,136 | Pass | 2 | `success` | 76 |
| T5 | A | 2 | 51,412 | Pass | 1 | `success` | 125 |
| T5 | B | 1 | 94,939 | Pass | — | — | 40 |
| T5 | B | 2 | 109,782 | Pass | — | — | 51 |
| T6 | A | 1 | 55,286 | Pass | 1 | `success` | 51 |
| T6 | A | 2 | 74,427 | Pass | 1 | `success` | 56 |
| T6 | B | 1 | 93,715 | Pass | — | — | 41 |
| T6 | B | 2 | 83,662 | Pass | — | — | 39 |
| T7 | A | 1 | 182,802 | Pass | 2 | `cancelled` (canceled by the cloud, which then took over) | 540 |
| T7 | A | 2 | 104,306 | **Fail (aborted by hand)** | 1 | `success` (the test rerun by the cloud hung) | 1,652 |
| T7 | B | 1 | 142,106 | Pass | — | — | 84 |
| T7 | B | 2 | 139,325 | Pass | — | — | 83 |
