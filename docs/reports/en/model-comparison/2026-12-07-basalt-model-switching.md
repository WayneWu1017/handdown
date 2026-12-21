# Switching models on Basalt with the `model` parameter of `delegate_task`

**English** | [繁體中文](../../model-comparison/2026-12-07-basalt-model-switching.md)

> [Model comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

This controlled comparison keeps the task set fixed and varies the local model. A script called the delegation tool directly. The [field reports](../field/README.md) measure a different workflow and exclude these runs from their totals.

This is the first comparison that switches models using llm-bridge's `delegate_task` `model` parameter: both models run on the same Basalt, with no manual reload in the engine UI.

- **Test date**: `2026-12-07`
- **llm-bridge version**: `0.3.0` (the version with Basalt support and per-task model switching; release build)
- **Inference machine**: `win-5060ti` (single GPU, handles one request at a time)
- **Engine**: `basalt-0.7.1` (both models ran on it)
- **Cloud environment**: none. Delegation calls `delegate_task` directly via MCP (stdio) from a script, with no cloud agent involved, so cloud consumption cannot be measured here; only local performance is measured.
- **The two models compared**:

| Short name | Model ID | Name on the engine | Name | Parameters |
| --- | --- | --- | --- | --- |
| qwen4 | `qwen4-nvfp4` | `qwen4` | `Qwen4-35B-A3B NVFP4` | 35B (A3B, ~3B active per token) |
| flash-next | `flash-next-iq2xs` | `flash-next` | `Qwen3.8-Flash-Next IQ2_XS` (79.9 GB) | ~125B |

The two models differ in both size and quantization (the ~125B model paired with `IQ2_XS` vs. the 35B (A3B) model paired with `NVFP4`), so the results mix two factors that cannot be attributed separately. The name `IQ2_XS` sounds like a very low bit count, but Unsloth's dynamic quantization (`UD-`) keeps some layers at higher bits: this pack is 79.9 GB, only about 4% different from the `IQ3_S` used on Strata in the 12-05 report (`Qwen3.8-Flash-Next-GSQ-RCO-IQ3_S`, two shards totaling about 83.6 GB). So you cannot conclude from the name alone that this flash-next is a "much lower bit" version; the two files also use different quantization recipes (`UD-` vs. `GSQ-RCO`), and the difference in bit allocation was not measured.

## 1. Test Method

### Where the tasks come from

The same set of tasks and the same method as the [2026-12-05 comparison](2026-12-05-model-comparison-real-tasks.md): each task is taken from the project's real git history, with the version before a real commit as the starting point (`docs/` removed), that commit's tests added to the project, the task description written in English for the local model with the note "the tests are already in a certain file; make them pass, do not modify the tests," and the verification command being those tests (the Web project also adds `tsc --noEmit`). Verified in advance: the reference solution passes, the starting state fails.

### How it was run

- `delegate_task`, `reasoning: low`, `max_tool_calls` set to `30` or `40` depending on task size, `thinking_budget` left at the default (`4096`; Basalt receives it as `reasoning_budget_tokens`).
- Each task run `2` times per model, each time on a fresh copy of the project, executed sequentially (no parallelism), `24` runs in total.
- Results are taken from llm-bridge's report, and the script **independently re-runs the verification command**, while also checking whether test files were modified. The two agreed in all 24 runs; no test files were modified.
- **How the model was switched**: the whole batch used a single llm-bridge configuration (`server = "basalt"`, default model `qwen4`), with every task passing `model` in `delegate_task`. All 12 qwen4 runs were done first, then the 12 flash-next runs, so the whole batch reloaded only once (qwen4 → flash-next); the reload time (about 35 seconds) is included in the duration of flash-next's first task (A run 1). After everything finished, one additional qwen4 task confirmed switching back worked (success, 59 seconds; not counted in the tables below). Every task's report states the model actually used (`local model: <model> (basalt)`).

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

| Task | Run | qwen4 result | qwen4 duration | qwen4 calls | flash-next result | flash-next duration | flash-next calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A | 1 | `success` | 25s | 9 | `success`¹ | 432s | 31 |
| A | 2 | `success` | 34s | 13 | `gave_up` | 377s | 30 |
| B | 1 | `success` | 165s | 39 | `success` | 507s | 21 |
| B | 2 | `success` | 71s | 16 | `success` | 662s | 30 |
| C | 1 | `success` | 38s | 16 | `success`¹ | 621s | 40 |
| C | 2 | `success` | 50s | 18 | `success` | 384s | 36 |
| **Total** | | **6/6** | Avg 64s | Avg 18.5 | **5/6** | Avg 497s | Avg 31.3 |

¹ The model used up all its tool calls without calling `finish` itself; llm-bridge still ran one verify after the limit, which passed, so it is recorded as `success` (the report notes "the model did not call finish itself"). flash-next's A run 1 and C run 1 fall into this category.

| Local usage (6 runs) | qwen4 | flash-next |
| --- | --- | --- |
| Output tokens (average) | 6.7k | 34.3k |
| Passed on the first verify | 5/6 | 5/6 |
| Final pass | 6/6 | 5/6 |
| Prompt cache hit rate | 78%–96% | 90%–95% |

Basalt's responses do not break out reasoning tokens, so this report has no "of which reasoning" row (output tokens already include thinking).

### 3.2 Project Y (Next.js / React / TypeScript)

| Task | Run | qwen4 result | qwen4 duration | qwen4 calls | flash-next result | flash-next duration | flash-next calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Y1 | 1 | `success` | 18s | 11 | `success` | 65s | 28 |
| Y1 | 2 | `success` | 16s | 13 | `success` | 51s | 19 |
| Y2 | 1 | `success` | 17s | 7 | `success` | 66s | 17 |
| Y2 | 2 | `success` | 18s | 8 | `success` | 67s | 15 |
| Y3 | 1 | `success` | 33s | 18 | `success` | 211s | 36 |
| Y3 | 2 | `success` | 25s | 17 | `success` | 182s | 38 |
| **Total** | | **6/6** | Avg 21s | Avg 12.3 | **6/6** | Avg 107s | Avg 25.5 |

| Local usage (6 runs) | qwen4 | flash-next |
| --- | --- | --- |
| Output tokens (average) | 2.4k | 6.8k |
| Passed on the first verify | 6/6 | 6/6 |
| Final pass | 6/6 | 6/6 |
| Prompt cache hit rate | 75%–91% | 85%–95% |

### 3.3 Totals

| | qwen4 | flash-next |
| --- | --- | --- |
| Passed | **12/12** | **11/12** |
| llm-bridge (Rust) average duration | 64s | 497s (qwen4 time × 7.8, including one 35-second reload) |
| Project Y (TS) average duration | 21s | 107s (qwen4 time × 5.1) |

## 4. Observations

- **Per-task model switching works.** In the same llm-bridge process with the same configuration, passing `model: "flash-next"` in `delegate_task` made Basalt's console show `swap: qwen4 -> flash-next`, and the report's `local model:` line showed `flash-next (basalt)`; passing `qwen4` afterward switched back. During the reload, Basalt sent HTTP headers and a keep-alive every 10 seconds first; llm-bridge did not time out.
- **For simple, well-specified tasks, both models pass, and qwen4 is much faster.** For the three Project Y tasks, both models were `6/6` with passes on the first verify; qwen4 averaged `21s` vs. flash-next's `107s`, and tool calls and output tokens were also lower for qwen4 (`12.3` vs. `25.5` calls, `2.4k` vs. `6.8k`).
- **qwen4 passed all Rust tasks; flash-next failed once.** flash-next's A run 2 still failed verify when its `30/30` tool calls were exhausted; the compile errors were wrong API usage of `toml_edit` (calling the nonexistent `decor_mut`, confusing the types `Item` and `Value`).
- **Two of flash-next's passes came only from the post-limit verify.** A run 1 (`31/30` calls) and C run 1 (`40/40` calls): the model did not wrap up by itself in either, see footnote ¹ in the table.
- **flash-next's output volume is much larger.** Rust tasks averaged `34.3k` output tokens vs. qwen4's `6.7k`; the duration gap (`7.8`x) comes mainly from this, and both have high cache hit rates.
- **qwen4 passed both runs of task B, which had the most edge cases.** Both runs passed: run 1 used `39` tool calls and `20.6k` output tokens and passed on the 2nd verify; run 2 used only `16` tool calls and `7.7k` output tokens and passed on verification attempt 1.

## 5. Limitations

- **Small sample**: only `2` runs per cell, `6` tasks and `24` runs in total. `12/12` vs. `11/12` is a direction, not a statistical conclusion; flash-next's single failure may also just be randomness in this run.
- **Model and quantization both differ**: `qwen4-nvfp4` is 35B (A3B) with `NVFP4`, `flash-next-iq2xs` is ~125B with `IQ2_XS` (Unsloth dynamic quantization, file 79.9 GB); the differences cannot be attributed separately. These results do not let you conclude "Flash-Next is worse than Qwen4"; they only describe how these two model files perform on this machine with this engine.
- **Not directly comparable with the 2026-12-05 report**: that one used `iq3_s` (`Qwen3.8-Flash-Next IQ3_S`) and `qwen4-35b-a3b-ud-q4_k_xl` on `strata`; this one uses a different engine and different quantizations. Do not compute differences between the two reports' numbers together.
- **This report also cannot tell whether the difference comes from the engine, the quantization, or the tools.** Between the two reports, llm-bridge itself gained the `run_check`, `delete_file`/`move_file`, and `dep:` read-only path tools (all added after 12-05). In this report, all 12 qwen4 runs used `run_check`, while flash-next's two A runs used none at all (exactly the batch's two worst runs: one failure, one passing only via the post-limit verify) — this is correlation, not causation. From the tool call logs, the `dep:` paths were only used by flash-next, and only in A: the two runs used `18` and `14` calls respectively (out of `31` and `30` total), while qwen4 never used one. The follow-up tests in [§6](#6-follow-up) have partially separated these factors.
- **The task descriptions are very specific**: they list nearly every interface, behavior, and even the copy, and the tests are in the project. Vague descriptions or tasks without tests could produce different results.
- **No cloud agent**: cloud planning, review, and waiting/polling consumption cannot be measured, nor the cost of "the cloud taking over after a local failure," so net cloud quota savings cannot be computed.
- **Limited tech stacks**: only Rust and TypeScript.
- **Reload time mixed into durations**: flash-next's A run 1 duration includes one ~35-second reload; the other tasks had no reload. Running one model completely before switching was deliberate, to avoid back-and-forth reloads. In practice, if a cloud agent interleaves delegated tasks between the two models, every reload adds `27`–`35` seconds of waiting.
- **Basalt does not report reasoning tokens**: the thinking volume cannot be broken out; output tokens are the total.

## 6. Follow-up

The results in this report varied the engine, the quantization, and the llm-bridge version at the same time, so follow-up tests were run separately to disentangle these factors: re-running the two 12-05 models on Strata with the new llm-bridge version, `Qwen3.8-Flash-Next UD-IQ3_XXS` on Basalt, and converting Strata's `GSQ-RCO IQ3_S` to `.basalt` and putting it on Basalt. See the [2026-12-08 report](2026-12-08-isolating-version-engine-quant.md) for results. Key points: the new llm-bridge version alone took qwen4 on Strata from `9/12` to `12/12`, so qwen4's full pass here cannot be attributed to Basalt or `NVFP4`; flash-next on Basalt is wordier than Strata regardless of whether it is `IQ2_XS`, `IQ3_XXS`, or the same weights from Strata, so the difference lies in the engine or its configuration, not the quantization recipe; the replay experiments point to the position of the thinking-effort sentence in the prompt (Strata at the end, Basalt only at the front).
