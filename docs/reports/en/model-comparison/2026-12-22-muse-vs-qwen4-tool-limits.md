# Model comparison: Muse-Glimmer 30B vs Qwen4 35B, and the effect of higher tool limits (controlled test)

**English** | [繁體中文](../../model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md)

> Back to [Model comparisons](README.md) | [All reports](../README.md) | [Hardware profiles](../hardware-profiles.md)

This is a controlled A/B comparison, separate from the [field reports](../field/README.md): the same tasks and settings with only the local model changed, followed by a rerun with higher limits for the tasks that failed. The two kinds of data cannot be combined, so these runs are not counted in the field totals.

## Summary

- Default limits (120 tool calls): `muse-glimmer-nvfp4` passed `6/6`, `qwen4-35b-a3b` passed `2/6`.
- The 4 tasks Qwen4 failed were redone from the start with higher limits and passed `4/4`. They took `171`–`317` tool calls.
- Local time summed over the passing run of each of the six tasks: Muse `57.2` minutes, Qwen4 `45.6` minutes. The limits differed, and the Qwen4 figure leaves out its earlier failed attempts.
- **Passing acceptance does not mean the feature works.** Six behavior tests added afterwards against the T3 and T4 output passed on the original implementation, while Muse failed 4 and Qwen4 failed 3 ([section 4](#4-quality-check-after-the-runs)).
- Each cell ran once, so the results only indicate a direction.

- **Test date**: `2026-12-22`
- **handdown version**: `0.16.1`
- **Inference machine**: `win-5090`
- **Engine**: `basalt` (version not recorded), the same for both models
- **Cloud agent**: none (a script called `delegate_task` over MCP), so only local behavior was measured.
- **Models compared**:

| Short name | Model code | Name on the engine | Name | Parameters |
| --- | --- | --- | --- | --- |
| Muse | `muse-glimmer-nvfp4` | `Muse-Glimmer-1.5-30B-NVFP4` | `Muse-Glimmer-1.5-30B NVFP4` | 30B |
| Qwen4 | `qwen4-35b-a3b` | `Qwen4-35B-A3B` | `Qwen4-35B-A3B` (weight quantization not confirmed, KV `int8`) | 35B (A3B) |

The models differ in size, architecture and quantization, so a difference cannot be attributed to any one of them.

## 1. Method

- **Tasks**: one finished full-stack feature of a private project (project Z: ASP.NET Core, EF Core, SQL Server, Vue 3, TypeScript), split into 6 tasks along its original commits.
- **Starting point**: each task started from the content of the preceding commit, in a new git repository with a single commit, so the later history was not visible to the model.
- **Acceptance**: the final tests of the original feature were placed in the starting point and the model wrote only the implementation. The verify command built the project and ran the chosen tests; each backend run used a new database.
- **Pre-check**: all six starting points failed, and all six passed with the original solution applied.
- **Independent verification**: after each run the test files were restored and the verify command ran again. "Passed" below refers to this run. No run changed a test file.
- **Delegation settings**: `reasoning = high` (a level both models support; handdown sends no thinking budget at `high`). The model was switched with the `model` parameter of `delegate_task`.
- **Limits**:

| Limit | Default | Raised (only for the 4 tasks Qwen4 failed) |
| --- | ---: | ---: |
| `max_tool_calls` | 120 | 600 |
| `max_verify_attempts` | 3 | 10 |
| `max_check_calls` | 6 | 60 |
| `max_command_calls` | 12 | 120 |

## 2. Tasks

| Task | Content | Acceptance |
| --- | --- | --- |
| T1 | Data model and database constraints | 2 database tests |
| T2 | Services and API to create, claim and authorize records | 9 database tests |
| T3 | Detail writes and conflict handling | 15 database tests |
| T4 | Transaction logic that applies an approval | 53 database tests (including existing regressions) |
| T5 | Operator screens and printing | frontend build, 65 logic tests |
| T6 | Management screens | frontend build, 70 logic tests |

## 3. Results

### 3.1 Default limits

| Task | Muse | Time | Tool calls | Verify attempts | Qwen4 | Time | Tool calls | Verify attempts |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| T1 | passed | 471s | 110 | 1 | passed | 155s | 86 | 3 |
| T2 | passed | 701s | 101 | 1 | failed (tool limit) | 231s | 120 | 1 |
| T3 | passed | 513s | 70 | 1 | failed (tool limit) | 230s | 120 | 1 |
| T4 | passed | 1171s | 104 | 1 | failed (tool limit) | 84s | 120 | 1 |
| T5 | passed | 302s | 110 | 1 | failed (tool limit) | 89s | 121 | 1 |
| T6 | passed | 274s | 110 | 1 | passed | 79s | 108 | 1 |

Muse passed all six tasks on the first verify.

### 3.2 Qwen4 with higher limits (redone from the start)

| Task | Result | Time | Tool calls | Verify attempts | Test command calls | `run_check` | Time in checks and tests |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| T2 | passed | 1383s | 317 | 3 | 85 | 14 | 60% |
| T3 | passed | 607s | 171 | 1 | 34 | 7 | 65% |
| T4 | passed | 391s | 173 | 1 | 21 | 14 | 69% |
| T5 | passed | 119s | 181 | 1 | 13 | 2 | 31% |

All four tasks went over the default tool call limit and over the 12 test command calls. T2, T3 and T4 went over the 6 `run_check` calls.

### 3.3 Local usage

Output tokens (of which reasoning) and prompt cache hit rate:

| Task | Muse | Cache | Qwen4 (default) | Cache | Qwen4 (raised) | Cache |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| T1 | 62.0k (39.8k) | 99% | 23.0k (6.3k) | 98% | — | — |
| T2 | 104.6k (81.9k) | 99% | 77.4k (42.7k) | 97% | 249.3k (185.7k) | 100% |
| T3 | 69.0k (55.9k) | 98% | 48.1k (24.2k) | 97% | 96.6k (62.2k) | 99% |
| T4 | 124.0k (110.1k) | 98% | 37.2k (13.4k) | 96% | 46.0k (16.4k) | 99% |
| T5 | 42.8k (15.3k) | 99% | 32.4k (2.1k) | 97% | 41.8k (0.2k) | 99% |
| T6 | 43.1k (14.3k) | 99% | 25.1k (0.5k) | 98% | — | — |

## 4. Quality check after the runs

The generated code was checked afterwards in three ways, which differ in how much they establish.

### 4.1 Full test suites

- Frontend (T5, T6): the original implementation, Muse and Qwen4 all passed everything (`160` tests for T5, `174` for T6).
- Backend (T1–T4): the original implementation already had `2`–`7` failing tests in this environment. The extra failures in the model output appear to be unstable tests unrelated to their changes (an inference); the one related to this feature passed when run alone.

So the existing tests did not tell the three apart.

### 4.2 Added behavior tests

After reading the T3 and T4 output, 6 tests were written for the suspect spots and run once each on the original implementation and both models. The Qwen4 output is the one that passed under the raised limits.

| Case | Original | Muse | Qwen4 |
| --- | --- | --- | --- |
| An item can be recorded again in a later document (T3) | passed | failed (rejected) | passed |
| An item can take effect again in a later document (T4) | passed | failed (sent back for rework) | passed |
| Data outside the document's scope is rejected (T3) | passed | failed (accepted) | passed |
| Editing a line without its version number is rejected (T3) | passed | passed | failed (overwritten) |
| Rework clears the "needs rework" flag (T3) | passed | failed | failed |
| A document with a skipped line can be submitted (T4) | passed | passed | failed (unhandled exception) |
| Passed | `6/6` | `2/6` | `3/6` |

- Muse's first two failures share a cause: the "already recorded elsewhere" lookup is not limited to documents in progress, so history counts too. An item handled once would very likely be impossible to handle again. This only shows up on the second use.
- Qwen4's skipped-line and overwrite failures would be hit in ordinary use.

### 4.3 Found by reading the code only

On the T6 management screen Qwen4 reads a list API response in the wrong shape and swallows the error, so the people picker stays empty and a document cannot be created. This was **not tried in a browser**. The T6 build and logic tests passed.

## 5. Observations

- Muse used `70`–`110` tool calls per task and never reached the tool call limit. Qwen4 needed `171`–`317` once the limit was raised.
- On T2 Qwen4 took `23` minutes, longer than Muse's `11.7`; on T4 it took `6.5` minutes against Muse's `19.5`.
- In the raised-limit runs of T2, T3 and T4, Qwen4 spent most of its time rerunning checks and tests (`60%`–`69%`). Muse spent most of its time generating.
- Qwen4's reasoning volume varied widely (`0.2k`–`185.7k`); it passed T5 with almost none.
- **Passing does not mean equal quality.** Besides section 4, T1 has a unique index whose scope differs between the original implementation, Muse and Qwen4, and the two T1 tests do not catch it.
- Higher limits got Qwen4 through acceptance, but section 4 shows its passing output still has bugs. The bugs of both models fall in cases the acceptance tests do not cover.

### What happened along the way

The whole first round was discarded. The test command the models could call had no database connection, so the database tests were all skipped while reporting success, and the models finished believing they were right. The command was changed to use a real database and the round was rerun. This report uses only the rerun.

## 6. Limitations

- Each cell ran once. The passes under higher limits also happened once, so the share due to chance is unknown.
- The higher-limit comparison uses different settings for the two models. Muse was not rerun with higher limits because it passed everything under the defaults.
- The acceptance tests were given in advance, which is easier than writing them.
- The screen tasks were checked by build and logic tests only, with no browser acceptance.
- The quality check concentrated on T3 and T4; T1, T2 and T5 were not reviewed line by line. No concurrency stress test.
- The added behavior tests were written for suspect spots after reading the model code. The original implementation was not searched for defects with the same effort, so it can only be said to pass these 6 cases, not to be free of problems.
- One project and one technology stack.
- With no cloud agent, neither cloud usage nor the cost of cloud takeover was measured.

## 7. Suggestions (drawn from these runs, not widely verified)

- For multi-file tasks with Qwen4, `120` tool calls may be too few. These tasks needed about `350`, and `max_command_calls` and `max_check_calls` need raising too.
- With Muse, the default limits were enough for these tasks.
- Review the output of either model before using it. Before delegating, write the easily missed cases as tests in the verify command, such as later documents, out-of-scope data, version conflicts, skipping and rework. Whether the models get these right when given the tests was not measured.
