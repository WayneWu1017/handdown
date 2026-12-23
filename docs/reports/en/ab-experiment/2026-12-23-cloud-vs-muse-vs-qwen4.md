# Delegation experiment: cloud only vs delegating to Muse vs delegating to Qwen4 (13 tasks, 60 runs)

**English** | [繁體中文](../../ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md)

> Back to [Delegation comparisons](README.md) | [All reports](../README.md) | [Hardware profiles](../hardware-profiles.md)

The same tasks, starting points and cloud model, done three ways: the cloud agent alone, or asked to delegate to one of two local models.

## Summary

- All three arms passed acceptance (`20/20` each).
- Cloud usage: delegating to Muse used `65.0%` less than cloud only, delegating to Qwen4 `66.5%` less (totals).
- Large tasks saved more: Muse `81.0%`, Qwen4 `80.4%`. Small and medium tasks saved `36.8%` and `42.0%`.
- It took longer: total wall time of 20 runs was `34.5` minutes for cloud only, `77.9` for Muse, `94.8` for Qwen4.
- Passing acceptance did not mean bug-free: on 6 hidden behavior tests for two large tasks, the original implementation passed all, cloud only passed `5`, Muse `4`, Qwen4 `5`.
- Both delegation arms ran with raised limits. Of `20` runs, `2` with Muse and `9` with Qwen4 went over the default limits.

- **Test date**: `2026-12-23`
- **handdown version**: `0.16.1`
- **Inference machine**: `win-5090` (single GPU)
- **Engine**: `basalt` (version not recorded)
- **Local models**: `muse-glimmer-nvfp4` (`Muse-Glimmer-1.5-30B NVFP4`), `qwen4-35b-a3b` (`Qwen4-35B-A3B`, weight quantization not confirmed)
- **Cloud**: Claude Code `2.1.355` (`2.1.356` for the last 8 runs), model `claude-sonnet-5-5`, non-interactive `claude -p`, a new session for every run

## 1. Method

| | B (cloud only) | A-M / A-Q (delegated) |
| --- | --- | --- |
| handdown set up in the project | no | yes |
| Extra sentence asking to hand the implementation to the local model with `delegate_task` | no | yes |
| Cloud model, task text, starting code, tools, permissions | same | same |
| Local model | — | Muse / Qwen4 (set in the handdown config) |

- **Local limits** (same for both models): `max_tool_calls` 600 (default 120), `max_verify_attempts` 10 (default 3), `max_check_calls` 60 (default 6), `max_command_calls` 120 (default 12).
- **Repetitions**: small and medium tasks twice per arm, large tasks once. The three arms of a task ran next to each other in random order: small round 1, then large, then small round 2.
- **Cloud usage**: from session records, price-weighted tokens (`input 1`, `output 5`, `cache write 1.25` / 1-hour `2`, `cache read 0.05`). US$ is what `claude` reported. "Saved" is `(B − A) / B`. "Totals" uses summed usage, "median" is the median of per-task savings.
- **Guarding against an invalid test**:
  - Every task was checked to fail at the start and pass with the original solution. One task without a reference solution was dropped.
  - For large tasks the verify command failed outright if any test was skipped or none ran.
  - After each run the tool verified again and checked that test files were unchanged, which cloud and local models were used, and whether the cloud read solution locations outside the work directory.
  - Result: `0` runs changed tests, `0` read outside solutions, `0` used a wrong model, and no run had to be discarded.
  - Three trial runs before the batch are not counted.

## 2. Tasks

T1–T8 are the small and medium tasks, W1–W6 the large ones. The T tasks come from the history of real projects, with the codes of the [first experiment](2026-12-15-delegation-vs-cloud-only.md) (T2 dropped this time). The W tasks are one full-stack feature of private project Z (ASP.NET Core, EF Core, SQL Server, Vue 3, TypeScript), the T1–T6 of the [model comparison](../model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md).

| ID | Size | Content |
| --- | ---: | ---: |
| T1 | small/medium | Go backend: route override logic |
| T3 | small/medium | Go backend: database migration and cache logic |
| T4 | small/medium | TypeScript frontend: API client |
| T5 | small/medium | Desktop app frontend: theming and localization |
| T6 | small/medium | Desktop app frontend: metrics module |
| T7 | small/medium | Rust backend: multithreaded process supervisor |
| T8 | small/medium | Python service: multi-file API feature |
| W1 | large | Data model and database constraints (2 database tests) |
| W2 | large | Services and API to create, claim and authorize records (9 database tests) |
| W3 | large | Detail writes and conflict handling (15 database tests) |
| W4 | large | Transaction logic that applies an approval (53 database tests) |
| W5 | large | Operator screens and printing (frontend build, 65 logic tests) |
| W6 | large | Management screens (frontend build, 70 logic tests) |

## 3. Results

### 3.1 Totals

| Arm | Passed | Price-weighted usage | US$ | Saved vs cloud only | Cloud output tokens | Total wall time (min) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B cloud only | 20/20 | 4,158,457 | 8.32 | — | 290,136 | 34.5 |
| A-M delegate to Muse | 20/20 | 1,456,063 | 2.91 | 65.0% | 53,392 | 77.9 |
| A-Q delegate to Qwen4 | 20/20 | 1,393,634 | 2.79 | 66.5% | 51,963 | 94.8 |

### 3.2 By task size

| Scope | Muse, totals | Muse, median | Qwen4, totals | Qwen4, median |
| --- | ---: | ---: | ---: | ---: |
| 7 small and medium tasks (14 runs per arm) | 36.8% | 35.8% | 42.0% | 33.9% |
| 6 large tasks (6 runs per arm) | 81.0% | 81.7% | 80.4% | 83.4% |
| All 13 tasks (20 runs per arm) | 65.0% | 40.1% | 66.5% | 54.5% |

### 3.3 Per task

Price-weighted usage is the mean over attempts.

| Task | Size | B usage | A-M | A-Q | Muse saved | Qwen4 saved | Wall s, B / A-M / A-Q |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| T1 | small/medium | 89,458 | 56,938 | 69,337 | 36% | 22% | 31 / 69 / 73 |
| T3 | small/medium | 81,743 | 66,275 | 51,582 | 19% | 37% | 31 / 76 / 40 |
| T4 | small/medium | 60,685 | 65,200 | 69,119 | -7% | -14% | 27 / 48 / 54 |
| T5 | small/medium | 109,726 | 67,720 | 72,515 | 38% | 34% | 50 / 93 / 45 |
| T6 | small/medium | 92,073 | 77,519 | 67,056 | 16% | 27% | 43 / 109 / 47 |
| T7 | small/medium | 129,165 | 82,905 | 58,785 | 36% | 54% | 79 / 394 / 1465 |
| T8 | small/medium | 190,879 | 60,056 | 48,994 | 69% | 74% | 79 / 413 / 65 |
| W1 | large | 181,885 | 108,870 | 166,241 | 40% | 9% | 111 / 184 / 243 |
| W2 | large | 601,317 | 55,582 | 72,340 | 91% | 88% | 341 / 376 / 428 |
| W3 | large | 361,962 | 111,282 | 68,516 | 69% | 81% | 214 / 510 / 556 |
| W4 | large | 595,867 | 111,837 | 84,676 | 81% | 86% | 275 / 462 / 528 |
| W5 | large | 597,738 | 59,337 | 55,424 | 90% | 91% | 279 / 499 / 185 |
| W6 | large | 312,229 | 55,930 | 71,662 | 82% | 77% | 171 / 240 / 170 |

T4 is the only task where both delegation arms cost more than cloud only.

### 3.4 Local behavior

| Arm | Delegated | Runs over default limits | Local tasks not successful | Runs where the cloud edited code | Total local time (min) |
| --- | ---: | ---: | ---: | ---: | ---: |
| A-M delegate to Muse | 20/20 | 2 | 1 | 2 | 60.3 |
| A-Q delegate to Qwen4 | 20/20 | 9 | 1 | 3 | 85.9 |

- "Over default limits" means more than 120 tool calls or more than 3 verify attempts. With default settings those runs would have stopped at the limit and the cloud would have had to take over or continue, changing the usage shown here.
- Qwen4 tool calls per run: of `20` runs, `12` stayed within `120`, `17` within `200`, `19` within `300`; the most was `330`. The most verify attempts was `4`, `run_check` `28` (default `6`), `run_command` `45` (default `12`). The same maxima for Muse were `147`, `10` (the run where the cloud passed a wrong verify command), `5` and `12`.
- To cover the Qwen4 runs in this batch, `max_tool_calls` `400`, `max_verify_attempts` `5`, `max_check_calls` `30` and `max_command_calls` `50` are enough. These were measured with raised limits; the model may behave differently under lower ones.
- The longest run was `T7` (`Qwen4`) at `44` minutes, and it passed.

### 3.5 Hidden behavior tests (large tasks W3 and W4)

The agents could not see these tests. One output per arm.

| Case | Original | B | A-M | A-Q |
| --- | ---: | ---: | ---: | ---: |
| An item can be recorded again in a later document (W3) | passed | passed | **failed** | passed |
| An item can take effect again in a later document (W4) | passed | passed | passed | passed |
| Data outside the document's scope is rejected (W3) | passed | passed | passed | passed |
| Editing a line without its version number is rejected (W3) | passed | passed | passed | passed |
| Rework clears the "needs rework" flag (W3) | passed | **failed** | **failed** | **failed** |
| A document with a skipped line can be submitted (W4) | passed | passed | passed | passed |
| Passed | 6/6 | 5/6 | 4/6 | 5/6 |

## 4. What happened along the way

- In one run the cloud passed its own verify command when delegating and left out the change of subdirectory, so the local model could not pass whatever it did (reported failure after 10 verify attempts). The cloud noticed and verified by itself. This is the cloud's mistake and is counted as it happened.
- In 5 of the 40 delegation runs the cloud edited code itself through shell commands (in one the local model had asked for help).
- The first version of a hidden test read a field of a return value and did not compile against one output. It was changed to read the database, every output was rebuilt from its diff, and all were tested again. The table shows the rerun.
- While rebuilding, one existing W4 test that counts across the whole system failed now and then (1 of 3 reruns of the same code) because tests run in parallel. Any arm could hit it.
- Claude Code updated itself during the batch, affecting the last 8 runs (cloud only 3, Qwen4 3, Muse 2).

## 5. Suggestions (drawn from these runs)

- To save cloud quota, delegate large tasks that tests can check. Tasks of a few dozen lines save little and some cost more.
- Raise `[limits]` when using Qwen4 for multi-file tasks (figures in 3.4).
- Delegate when time is not pressing: wall time was about 2–3 times cloud only.
- Behavior outside the acceptance tests still needs review. Part of the saving may come from the cloud reading less code (a guess, not measured).

## 6. Limitations

- Large tasks ran once per arm, small and medium twice. This shows a direction only.
- "Saved" counts cloud session usage only, not later review and bug fixing.
- It measures delegation when asked to, not whether the cloud would delegate on its own.
- Acceptance tests were given in advance. Screen tasks had no browser acceptance.
- The hidden tests cover two large tasks and were written for suspect spots found in earlier model output, so they are not an overall defect rate.
- Only Sonnet 5.5 was used as the cloud model; savings with others may differ.
- handdown version, machine and limits differ from earlier experiments, so figures are not directly comparable.

## Appendix: every run

| Task | Arm | Attempt | Price-weighted usage | Verification | Delegations | Local status | Wall time (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| T1 | B | 1 | 82779 | passed | — | — | 28 |
| T1 | B | 2 | 96138 | passed | — | — | 34 |
| T1 | A-M | 1 | 58752 | passed | 1 | success | 76 |
| T1 | A-M | 2 | 55123 | passed | 1 | success | 63 |
| T1 | A-Q | 1 | 86381 | passed | 1 | success | 88 |
| T1 | A-Q | 2 | 52292 | passed | 1 | success | 59 |
| T3 | B | 1 | 81158 | passed | — | — | 31 |
| T3 | B | 2 | 82328 | passed | — | — | 32 |
| T3 | A-M | 1 | 56801 | passed | 1 | success | 71 |
| T3 | A-M | 2 | 75748 | passed | 1 | success | 82 |
| T3 | A-Q | 1 | 55456 | passed | 1 | success | 55 |
| T3 | A-Q | 2 | 47708 | passed | 1 | success | 25 |
| T4 | B | 1 | 60384 | passed | — | — | 26 |
| T4 | B | 2 | 60986 | passed | — | — | 28 |
| T4 | A-M | 1 | 67570 | passed | 1 | success | 52 |
| T4 | A-M | 2 | 62829 | passed | 1 | success | 44 |
| T4 | A-Q | 1 | 50593 | passed | 1 | success | 54 |
| T4 | A-Q | 2 | 87645 | passed | 1 | success | 53 |
| T5 | B | 1 | 106497 | passed | — | — | 45 |
| T5 | B | 2 | 112955 | passed | — | — | 54 |
| T5 | A-M | 1 | 81719 | passed | 1 | success | 79 |
| T5 | A-M | 2 | 53720 | passed | 1 | success | 107 |
| T5 | A-Q | 1 | 89774 | passed | 1 | success | 38 |
| T5 | A-Q | 2 | 55255 | passed | 1 | success | 52 |
| T6 | B | 1 | 85598 | passed | — | — | 40 |
| T6 | B | 2 | 98549 | passed | — | — | 46 |
| T6 | A-M | 1 | 80066 | passed | 1 | success | 120 |
| T6 | A-M | 2 | 74973 | passed | 1 | success | 98 |
| T6 | A-Q | 1 | 70695 | passed | 1 | success | 51 |
| T6 | A-Q | 2 | 63418 | passed | 1 | success | 43 |
| T7 | B | 1 | 119230 | passed | — | — | 74 |
| T7 | B | 2 | 139099 | passed | — | — | 83 |
| T7 | A-M | 1 | 119926 | passed | 1 | success | 612 |
| T7 | A-M | 2 | 45884 | passed | 1 | success | 175 |
| T7 | A-Q | 1 | 53386 | passed | 1 | success | 268 |
| T7 | A-Q | 2 | 64185 | passed | 1 | success | 2662 |
| T8 | B | 1 | 210992 | passed | — | — | 87 |
| T8 | B | 2 | 170767 | passed | — | — | 71 |
| T8 | A-M | 1 | 58540 | passed | 1 | success | 115 |
| T8 | A-M | 2 | 61572 | passed | 1 | verify_failed | 710 |
| T8 | A-Q | 1 | 50439 | passed | 1 | success | 72 |
| T8 | A-Q | 2 | 47549 | passed | 1 | success | 59 |
| W1 | B | 1 | 181885 | passed | — | — | 111 |
| W1 | A-M | 1 | 108870 | passed | 1 | success | 184 |
| W1 | A-Q | 1 | 166241 | passed | 1 | needs_input | 243 |
| W2 | B | 1 | 601317 | passed | — | — | 341 |
| W2 | A-M | 1 | 55582 | passed | 1 | success | 376 |
| W2 | A-Q | 1 | 72340 | passed | 1 | success | 428 |
| W3 | B | 1 | 361962 | passed | — | — | 214 |
| W3 | A-M | 1 | 111282 | passed | 1 | success | 510 |
| W3 | A-Q | 1 | 68516 | passed | 1 | success | 556 |
| W4 | B | 1 | 595867 | passed | — | — | 275 |
| W4 | A-M | 1 | 111837 | passed | 1 | success | 462 |
| W4 | A-Q | 1 | 84676 | passed | 1 | success | 528 |
| W5 | B | 1 | 597738 | passed | — | — | 279 |
| W5 | A-M | 1 | 59337 | passed | 1 | success | 499 |
| W5 | A-Q | 1 | 55424 | passed | 1 | success | 185 |
| W6 | B | 1 | 312229 | passed | — | — | 171 |
| W6 | A-M | 1 | 55930 | passed | 1 | success | 240 |
| W6 | A-Q | 1 | 71662 | passed | 1 | success | 170 |
