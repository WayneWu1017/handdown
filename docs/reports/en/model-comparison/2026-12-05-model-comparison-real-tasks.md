# Two local models on the same development tasks

**English** | [繁體中文](../../model-comparison/2026-12-05-model-comparison-real-tasks.md)

> [Model comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

This controlled comparison keeps the task set fixed and varies the local model. A script called the delegation tool directly. The [field reports](../field/README.md) measure a different workflow and exclude these runs from their totals.

- **Test date**: `2026-12-05`
- **llm-bridge version**: `0.1.1` (local install)
- **Inference machine**: `win-5060ti` (single GPU, handles one request at a time)
- **Engine**: `strata`
- **Cloud environment**: none. Delegation calls `delegate_task` directly via MCP (stdio) from a script, with no cloud agent involved, so cloud consumption cannot be measured here; only local performance is measured.
- **The two models compared**:

| Short name | Model ID | Strata model | Name | Parameters |
| --- | --- | --- | --- | --- |
| 3.8 | `flash-next-iq3s` | `iq3_s` | `Qwen3.8-Flash-Next IQ3_S` | ~125B |
| qwen4 | `qwen4-q4kxl` | `qwen4-35b-a3b-ud-q4_k_xl` | `Qwen4-35B-A3B UD-Q4_K_XL` (`n_ctx 262144`) | 35B (A3B, ~3B active per token) |

The two models differ in both size and quantization level (the larger model paired with a lower-bit quantization vs. the smaller model with a higher-bit quantization), so these results mix two factors that cannot be attributed separately.

## 1. Test Method

### Where the tasks come from

Each task is taken from the project's real git history:

1. Take the **previous version** of a real commit as the starting point, with `docs/` removed (to keep the planning documents from leaking the answers).
2. Add that commit's tests to the project; these tests fail in the starting state.
3. Write the task description in English for the local model, listing what to do and the interfaces, with the note: "the tests are already in a certain file; make them pass, do not modify the tests."
4. The verification command is those tests (the Web project also adds `tsc --noEmit`).
5. Verified in advance: with the reference solution (the real commit) in place, the tests must pass; the starting state must fail. Three tasks in total, `6` tasks across the projects, each satisfied.

### How it was run

- `delegate_task`, `reasoning: low`, `max_tool_calls` set to `30` or `40` depending on task size, `thinking_budget` left at the default (`4096`).
- Each task run `2` times per model, each time on a fresh copy of the project, executed sequentially (no parallelism).
- Results are taken from llm-bridge's report, and the script **independently re-runs the verification command**, while also checking whether test files were modified or unexpected extra files appeared. The two agreed in all 24 runs; no test files were modified.
- The models were swapped manually in Strata; each model completed the whole batch before switching. No other delegated tasks ran during the swap.

### The two project batches

| Project | Tech stack | Public status | Number of tasks |
| --- | --- | --- | --- |
| llm-bridge itself | Rust | Public | 3 |
| Project Y | Next.js / React / TypeScript Web frontend | Private (de-identified; no names, file names, commits, or copy listed) | 3 |

## 2. Tasks

### llm-bridge (Rust)

| Task | Taken from | Content | Difficulty highlights |
| --- | --- | --- | --- |
| A | `cdaa651` | Add a `[llm]` config editing module (~76 lines, plus 2 other files changed) | Single module, clear spec |
| B | `2fa1de6` | Add a `.git/info/exclude` block handling module (~180 lines, 13 tests) | Many edge cases: restoring the original bytes, paired and unpaired markers, CRLF, no trailing newline |
| C | `a498ef2` | Fix several behaviors of the `config` command (validating flag values, 401/403 messages) | Spans 2 files, requires understanding existing code |

### Project Y (Next.js / React / TypeScript)

| Task | Content | Difficulty highlights |
| --- | --- | --- |
| Y1 | Add a pure-logic query module plus one API route (3 new files) | Clear spec, with tests |
| Y2 | Add one React component (1 new file) | Copy and state are already written in the description |
| Y3 | Fix two BFF issues: response data normalization, environment variable validation and error handling (2 files modified) | Spans files, must satisfy multiple tests |

## 3. Results

### 3.1 llm-bridge (Rust)

| Task | Run | 3.8 result | 3.8 duration | 3.8 calls | qwen4 result | qwen4 duration | qwen4 calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A | 1 | `success` | 271s | 22 | `success` | 45s | 12 |
| A | 2 | `success` | 284s | 16 | `success` | 55s | 16 |
| B | 1 | `success` | 622s | 21 | `verify_failed` | 216s | 21 |
| B | 2 | `success` | 428s | 19 | `verify_failed` | 179s | 26 |
| C | 1 | `success` | 299s | 37 | `verify_failed` | 61s | 23 |
| C | 2 | `success` | 307s | 35 | `success` | 105s | 39 |
| **Total** | | **6/6** | Avg 369s | Avg 25 | **3/6** | Avg 110s | Avg 23 |

| Local usage (average of 6 runs) | 3.8 | qwen4 |
| --- | --- | --- |
| Output tokens | 19.0k | 10.0k |
| Of which reasoning | 15.4k | 5.7k |
| Passed on the first verify | 5/6 | 1/6 |
| Final pass | 6/6 | 3/6 (2 runs passed only on the 2nd verify; 3 runs exhausted all 3 attempts and still failed) |
| Prompt cache hit rate | 88%–95% | 79%–96% |

### 3.2 Project Y (Next.js / React / TypeScript)

| Task | Run | 3.8 result | 3.8 duration | 3.8 calls | qwen4 result | qwen4 duration | qwen4 calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Y1 | 1 | `success` | 81s | 28 | `success` | 20s | 16 |
| Y1 | 2 | `success` | 75s | 29 | `success` | 18s | 11 |
| Y2 | 1 | `success` | 54s | 12 | `success` | 21s | 7 |
| Y2 | 2 | `success` | 66s | 12 | `success` | 17s | 7 |
| Y3 | 1 | `success` | 153s | 30 | `success` | 46s | 20 |
| Y3 | 2 | `success` | 133s | 24 | `success` | 39s | 18 |
| **Total** | | **6/6** | Avg 94s | Avg 22.5 | **6/6** | Avg 27s | Avg 13 |

| Local usage (average of 6 runs) | 3.8 | qwen4 |
| --- | --- | --- |
| Output tokens | 4.1k | 2.4k |
| Of which reasoning | ~1.6k | ~0.3k |
| Passed on the first verify | 6/6 | 6/6 |

### 3.3 Totals

| | 3.8 | qwen4 |
| --- | --- | --- |
| Passed | **12/12** | **9/12** |
| llm-bridge (Rust) average duration | 369s | 110s (~3.4x faster) |
| Project Y (TS) average duration | 94s | 27s (~3.5x faster) |

## 4. Observations

- **Both models passed the simple, well-specified tasks, and qwen4 finished faster.** For task A and the three Project Y tasks, qwen4 passed all of them (all 6 Y runs passed on the first verify; 1 run of A needed a 2nd verification attempt), taking about `1/6`–`1/3` of 3.8's time, with far fewer tool calls and output tokens as well.
- **For logic with many edge cases, qwen4 fails more easily.** Task B failed twice on the same class of rules: "restoring the original bytes after removing the block" and "unpaired markers do not count as our block" (`3`–`4` of the 13 tests failed). Both runs spent `18k`–`21k` output tokens (reasoning `10k`–`17k`), yet failed all three verifies. Investing more thinking did not translate into correctness.
- **The first failure of task C missed one condition.** A base URL without a host (`http://`) was not rejected, and the exit code was 0 instead of 1; the other 10 tests passed. The second run fixed it, but used 39 tool calls, close to the limit of 40.
- **3.8's speed varies a lot by task type.** On Rust tasks it averaged 369 seconds and 19k output tokens (15k of them reasoning); on TypeScript tasks it averaged 94 seconds and 4k output. So "3.8 is slower" is not a fixed multiplier.
- **The tool-call limit depends on the task.** Project Y's task Y1 used `28`–`29` calls on 3.8 (limit `30`); setting the limit too low can cut off a task that is being done correctly.
- **Prompt cache hit rates were steadily high for both models**, with no noticeable difference.

## 5. Limitations

- **Small sample**: only `2` runs per cell, `6` tasks and `24` runs in total. 3.8's `12/12` vs. qwen4's `9/12` is a direction, not a statistical conclusion.
- **The task descriptions are very specific**: they list nearly every interface, behavior, and even the copy, and the tests are in the project. Vague descriptions or tasks without tests could produce different results.
- **No cloud agent**: this test cannot measure cloud planning, review, or waiting/polling consumption, nor the cost of "the cloud taking over after a local failure," so it cannot be converted into net cloud quota savings.
- **Limited tech stacks**: only Rust and TypeScript; no Python, Go, Flutter, etc.
- **The models were switched manually**: Strata's state should have been identical between the two loads, but other server-side parameters were not checked item by item.

## 6. Usage recommendations (inferred from these results, not broadly verified)

- For ordinary, well-described tasks with tests in place (adding components, query functions, data normalization, config validation), qwen4 can be the default, saving about `70%` of the time.
- For tasks with intricate logic and many edge cases (parsers, text processing requiring byte-exact output, rule combinations), 3.8 is recommended, or use qwen4 but keep strict oversight by the cloud or by tests afterward.
- llm-bridge currently has no "automatically switch models on failure"; model switching must be done manually in Strata, so in practice you pick one as the default.

## Appendix: Pure algorithm problem test (a different method, for reference only)

Two additional independent problems (a parser and an expression evaluator, with `250` and about `392` random test cases respectively, not going through llm-bridge's tool loop) were used to compare qwen4 with the earlier (`2026-12-01`) 3.8 results. Same setup, `3` runs per cell:

| Setting | 3.8 (2026-12-01) all correct | qwen4 all correct |
| --- | --- | --- |
| Default (equivalent to high) | 6/6 | 4/6 |
| `reasoning_effort: medium` | 6/6 | 4/6 |
| `reasoning_effort: low` | 6/6 | 5/6 |
| `thinking_budget: 1024` | 4/6 | 3/6 |
| `reasoning_effort: none` | 4/6 | 3/6 |

The direction matches the above: qwen4 is much faster (default ~`40`–`80` seconds vs. 3.8's ~`430` seconds), but more error-prone on edge cases. The conditions of this test differ from the real tasks above; do not combine the two.
