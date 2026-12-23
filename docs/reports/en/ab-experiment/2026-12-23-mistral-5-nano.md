# Delegation experiment: adding Mistral 5 Nano (13 tasks, 20 runs, cloud-only results reused)

**English** | [繁體中文](../../ab-experiment/2026-12-23-mistral-5-nano.md)

> Back to [Delegation comparisons](README.md) | [All reports](../README.md) | [Hardware profiles](../hardware-profiles.md)

One more arm on the tasks of the [three-arm comparison](2026-12-23-cloud-vs-muse-vs-qwen4.md): the cloud agent asked to delegate to Mistral 5 Nano. The cloud-only, Muse and Qwen4 numbers come from that batch and were not rerun.

## Summary

- `19/20` runs passed acceptance. The failed run hit a test already known to be flaky; the same code passed 4 of 5 reruns (section 4).
- Cloud usage was `66.0%` lower than cloud only (totals). On the same tasks Muse was `65.0%` and Qwen4 `66.5%`.
- Large tasks saved `82.7%`, small and medium tasks `36.7%`.
- It was the slowest: total wall time of 20 runs was `126.4` minutes, against `34.5` for cloud only, `77.9` for Muse and `94.8` for Qwen4. One run alone took `34` minutes.
- The cloud agent did not edit code itself in any of the 20 runs.
- It passed `5` of 6 hidden behavior tests on two large tasks. The original implementation passed `6`, cloud only `5`, Muse `4`, Qwen4 `5`.
- This is a comparison across batches: the handdown and Claude Code versions differ from the three-arm batch (section 6).

- **Test date**: `2026-12-23`
- **handdown version**: `0.17.0`
- **Inference machine**: `win-5090` (single GPU)
- **Engine**: `basalt` (version not recorded)
- **Local model**: `mistral-5-nano-preview-mxfp4` (`Mistral-5-Nano-Preview MXFP4`)
- **Cloud**: Claude Code `2.1.357`, model `claude-sonnet-5-5`, non-interactive `claude -p`, a new session for every run

## 1. Method

The same as the three-arm comparison: task prompts, starting code, acceptance tests, cloud model and the sentence asking for delegation were unchanged, and the hashes of all 13 prompts matched. See [section 1 there](2026-12-23-cloud-vs-muse-vs-qwen4.md#1-method).

- **One arm only**: A-MI (delegated to Mistral). "Saved" is `(B − A-MI) / B`, with B taken from the three-arm batch and attempts matched per task (two for small and medium tasks, one for large ones).
- **Local limits**: the same as for the other two models, `max_tool_calls` 600, `max_verify_attempts` 10, `max_check_calls` 60, `max_command_calls` 120.
- **Reasoning level**: of the 20 delegations, the cloud agent left it unset in 12 (handdown default), asked for `medium` in 5, `high` in 2 and `low` in 1. The model lists `low` / `high` / `max`; `medium` is accepted, but which level it maps to was not checked.
- **Validity checks**: as in the three-arm comparison. No run changed the tests, read an outside copy of the solution or used the wrong model.

## 2. Tasks

The same 13 tasks: T1 and T3–T8 are small or medium, W1–W6 are large. See [section 2 of the three-arm comparison](2026-12-23-cloud-vs-muse-vs-qwen4.md#2-tasks).

## 3. Results

Rows B, A-M and A-Q come from the three-arm comparison.

### 3.1 Totals

| Arm | Passed | Total weighted usage | US$ | Saved vs cloud only | Cloud output tokens | Total wall time (min) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B cloud only (reused) | 20/20 | 4,158,457 | 8.32 | — | 290,136 | 34.5 |
| A-M delegated to Muse (reused) | 20/20 | 1,456,063 | 2.91 | 65.0% | 53,392 | 77.9 |
| A-Q delegated to Qwen4 (reused) | 20/20 | 1,393,634 | 2.79 | 66.5% | 51,963 | 94.8 |
| A-MI delegated to Mistral (new) | 19/20 | 1,413,820 | 2.83 | 66.0% | 51,274 | 126.4 |

### 3.2 By task size

| Scope | Muse total | Qwen4 total | Mistral total | Muse median | Qwen4 median | Mistral median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 7 small and medium tasks (14 runs) | 36.8% | 42.0% | 36.7% | 35.8% | 33.9% | 22.4% |
| 6 large tasks (6 runs) | 81.0% | 80.4% | 82.7% | 81.7% | 83.4% | 83.5% |
| All 13 tasks (20 runs) | 65.0% | 66.5% | 66.0% | 40.1% | 54.5% | 61.3% |

### 3.3 Per task

Weighted usage is the mean over attempts.

| Task | Size | B usage | A-MI | Muse saved | Qwen4 saved | Mistral saved | Wall seconds B / A-M / A-Q / A-MI |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| T1 | small/medium | 89,458 | 69,389 | 36% | 22% | 22% | 31 / 69 / 73 / 154 |
| T3 | small/medium | 81,743 | 77,057 | 19% | 37% | 6% | 31 / 76 / 40 / 91 |
| T4 | small/medium | 60,685 | 67,108 | -7% | -14% | -11% | 27 / 48 / 54 / 84 |
| T5 | small/medium | 109,726 | 75,777 | 38% | 34% | 31% | 50 / 93 / 45 / 201 |
| T6 | small/medium | 92,073 | 77,831 | 16% | 27% | 15% | 43 / 109 / 47 / 210 |
| T7 | small/medium | 129,165 | 50,015 | 36% | 54% | 61% | 79 / 394 / 1465 / 1203 |
| T8 | small/medium | 190,879 | 60,098 | 69% | 74% | 69% | 79 / 413 / 65 / 258 |
| W1 | large | 181,885 | 122,982 | 40% | 9% | 32% | 111 / 184 / 243 / 537 |
| W2 | large | 601,317 | 57,807 | 91% | 88% | 90% | 341 / 376 / 428 / 620 |
| W3 | large | 361,962 | 73,600 | 69% | 81% | 80% | 214 / 510 / 556 / 681 |
| W4 | large | 595,867 | 75,438 | 81% | 86% | 87% | 275 / 462 / 528 / 626 |
| W5 | large | 597,738 | 55,843 | 90% | 91% | 91% | 279 / 499 / 185 / 308 |
| W6 | large | 312,229 | 73,598 | 82% | 77% | 76% | 171 / 240 / 170 / 408 |

### 3.4 Local model behavior

| Arm | Delegated | Runs over 120 tool calls or 3 verifies | Local task not successful | Runs where the cloud agent edited code | Total local time (min) |
| --- | ---: | ---: | ---: | ---: | ---: |
| A-M delegated to Muse | 20/20 | 2 | 1 | 2 | 60.3 |
| A-Q delegated to Qwen4 | 20/20 | 9 | 1 | 3 | 85.9 |
| A-MI delegated to Mistral | 20/20 | 6 | 3 | 0 | 113.7 |

- handdown `0.17.0` raised the default `max_tool_calls` from `120` to `160`. The table keeps the old threshold for comparison. Under the new default only `1` Mistral run went over (W2, `191` calls).
- Mistral never needed more than `2` verify attempts.
- All 3 "not successful" runs stopped to ask a question (`needs_input`); 2 of them succeeded after the cloud agent answered.
- The longest run was the second attempt of T7: `34` minutes, passed in the end, with `16` minutes in `check` and `10` in `verify`.

### 3.5 Hidden behavior tests (large tasks W3 and W4)

The agents never saw these tests. Each arm has a single output.

| Scenario | Original implementation | B | A-M | A-Q | A-MI |
| --- | ---: | ---: | ---: | ---: | ---: |
| After an item is processed, the next document can record it again (W3) | pass | pass | **fail** | pass | pass |
| After an item is processed, the next document can still take effect (W4) | pass | pass | pass | pass | pass |
| Rejects data outside the document's scope (W3) | pass | pass | pass | pass | pass |
| Rejects a line update without a version number (W3) | pass | pass | pass | pass | pass |
| Redoing a line clears the "needs redo" flag (W3) | pass | **fail** | **fail** | **fail** | **fail** |
| A document with skipped lines can be submitted (W4) | pass | pass | pass | pass | pass |
| Passed | 6/6 | 5/6 | 4/6 | 5/6 | 5/6 |

## 4. What happened along the way

- **Why W4 failed**: an existing test that counts quantities across the whole system interferes with tests running in parallel; the three-arm batch had already recorded it. Rebuilt from this run's diff, acceptance passed 4 of 5 times and failed once on that same test. The tables keep the run as failed.
- **Both T3 runs stopped to ask**: the types the task needs are not described in the project's documents, so the local model asked for exact names and fields. The cloud agent decided them and continued; both passed.
- **T8, first attempt**: the cloud agent passed its own verify command without changing into the subdirectory, the local model could not run it and stopped to ask. The cloud agent did not answer and ran the tests in the right directory itself. The three-arm batch had the same kind of mistake. It is the cloud agent's error and is counted as is.
- **Two runs left out**: before the batch, one trial run failed because the verify script was not at the path the prompt names (an environment fault); after fixing it the trial passed. During the batch the system stopped the harness process when this machine ran low on memory, and the run in progress was discarded and repeated.
- **Late runs**: the second attempt of three small tasks was not scheduled at first and ran at the end of the batch with the same settings.

## 5. Recommendations (from these results)

- On cloud usage alone, Mistral, Muse and Qwen4 are within `1.5` points of each other on these tasks; the sample is too small to rank them.
- If time matters, this model is a poor fit: its wall time was the longest of the three, especially on small and medium tasks.
- Behavior outside the acceptance tests still needs review. Neither the cloud agent nor any of the three local models got "redoing clears the flag" right.

## 6. Limitations

- **Across batches**: cloud only, Muse and Qwen4 were not rerun. That batch used handdown `0.16.1` and Claude Code `2.1.355` / `2.1.356`; this one used `0.17.0` and `2.1.357`. A few points of difference in cloud usage may come from the versions rather than the model.
- This batch ran through the harness's `matrix` command, the earlier one through a one-off script. Prompts, tasks and weights are the same.
- Large tasks ran once per arm, small and medium ones twice. Only the direction can be read.
- Wall time depends on the load on the inference machine and on this machine, which was short of memory during the batch.
- "Saved" counts cloud session usage only, not later review or bug fixing.
- This measures what happens when delegation is asked for.
- The hidden tests cover only two large tasks and say nothing about the overall defect rate.

## Appendix: per run

The B, A-M and A-Q runs are listed in the [appendix of the three-arm comparison](2026-12-23-cloud-vs-muse-vs-qwen4.md).

| Task | Arm | Attempt | Weighted usage | Verify | Delegations | Local status | Wall (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| T1 | A-MI | 1 | 71558 | pass | 1 | success | 154 |
| T1 | A-MI | 2 | 67220 | pass | 1 | success | 155 |
| T3 | A-MI | 1 | 93120 | pass | 1 | needs_input → success | 100 |
| T3 | A-MI | 2 | 60995 | pass | 1 | needs_input → success | 82 |
| T4 | A-MI | 1 | 67199 | pass | 1 | success | 50 |
| T4 | A-MI | 2 | 67017 | pass | 1 | success | 119 |
| T5 | A-MI | 1 | 60240 | pass | 1 | success | 85 |
| T5 | A-MI | 2 | 91315 | pass | 1 | success | 317 |
| T6 | A-MI | 1 | 73624 | pass | 1 | success | 196 |
| T6 | A-MI | 2 | 82039 | pass | 1 | success | 225 |
| T7 | A-MI | 1 | 50856 | pass | 1 | success | 362 |
| T7 | A-MI | 2 | 49174 | pass | 1 | success | 2044 |
| T8 | A-MI | 1 | 55093 | pass | 1 | needs_input | 326 |
| T8 | A-MI | 2 | 65103 | pass | 1 | success | 190 |
| W1 | A-MI | 1 | 122982 | pass | 1 | success | 537 |
| W2 | A-MI | 1 | 57807 | pass | 1 | success | 620 |
| W3 | A-MI | 1 | 73600 | pass | 1 | success | 681 |
| W4 | A-MI | 1 | 75438 | fail | 1 | success | 626 |
| W5 | A-MI | 1 | 55843 | pass | 1 | success | 308 |
| W6 | A-MI | 1 | 73598 | pass | 1 | success | 408 |
