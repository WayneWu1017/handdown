# Separating version, engine and quantization effects with Strata and Basalt (Flash-Next IQ3_XXS and GSQ-RCO IQ3_S)

**English** | [繁體中文](../../model-comparison/2026-12-08-isolating-version-engine-quant.md)

> [Model comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

This controlled comparison keeps the task set fixed and varies the llm-bridge version, engine or quantization. A script called the delegation tool directly. The [field reports](../field/README.md) measure a different workflow and exclude these runs from their totals.

Compared with each other, the [2026-12-07 Basalt report](2026-12-07-basalt-model-switching.md) and the [2026-12-05 Strata report](2026-12-05-model-comparison-real-tasks.md) changed three things at once: the engine (Strata → Basalt), the quantization (e.g., `GSQ-RCO-IQ3_S` → `UD-IQ2_XS`), and the llm-bridge version (tools such as `run_check`, `delete_file`/`move_file`, and `dep:` read-only paths were added afterwards). So in the Basalt report, qwen4 passed everything while flash-next got slower, and the cause cannot be attributed to any single one of them. This report adds three sets of new tests that partly disentangle these three things:

1. **Rerunning the two 12-05 models on Strata with the new llm-bridge version** (same model files, quantization, engine, and configuration as 12-05; only the llm-bridge version differs).
2. **Flash-Next `UD-IQ3_XXS` on Basalt** (larger than 12-07's `UD-IQ2_XS` and closer to Strata's `IQ3_S`), with all other settings identical to 12-07.
3. **Putting the same `GSQ-RCO-IQ3_S` weights used on Strata onto Basalt**: using Basalt's converter to turn Strata's GGUF into `.basalt`, with `--verify` comparing `1224` tensors one by one, `0` different. This set removes the "quantization recipe" as a variable, leaving the engine (and the engine's settings) as the remaining difference.

- **Test dates**: `2026-12-07` to `2026-12-08`
- **llm-bridge version**: `0.3.0` (the version with Basalt support; release build)
- **Inference machine**: `win-5060ti` (single GPU, handles one request at a time)
- **Engines**: `strata` (both models were reloaded manually by the user in the desktop app), `basalt-0.7.1`; the §2.7 task-A-only retest used `basalt-0.7.1-effortend` (`basalt-0.7.1` plus a local patch, see the [hardware profile table](../hardware-profiles.md)), model configuration ID `flash-next-gsq-effortend`
- **Cloud environment**: none. Delegation calls `delegate_task` directly via MCP (stdio) from a script, with no cloud agent involved, so cloud consumption cannot be measured here; only local performance is measured.
- **The four new sets tested in this report (`12` runs each)**:

| Short name | Model ID | Engine | Name on the engine | Name | Parameters |
| --- | --- | --- | --- | --- | --- |
| qwen4 (Strata) | `qwen4-q4kxl` | `strata` | `qwen4-35b-a3b-ud-q4_k_xl` | `Qwen4-35B-A3B UD-Q4_K_XL` | 35B (A3B, ~3B active per token) |
| flash-next (Strata) | `flash-next-iq3s` | `strata` | `iq3_s` | `Qwen3.8-Flash-Next IQ3_S` (`GSQ-RCO-IQ3_S`, ~83.6 GB) | ~125B |
| flash-next (Basalt) | `flash-next-iq3xxs` | `basalt-0.7.1` | `flash-next-xxs` | `Qwen3.8-Flash-Next UD-IQ3_XXS` (`Qwen3.8-FN-UD-IQ3_XXS.basalt`, 87.6 GB) | ~125B |
| flash-next (Basalt, Strata's weights) | `flash-next-gsq` | `basalt-0.7.1` | `flash-next-gsq` | `Qwen3.8-Flash-Next GSQ-RCO IQ3_S` (`Qwen3.8-FN-GSQ-RCO-IQ3_S.basalt`, 87.6 GB, converted from the GGUF used on Strata) | ~125B |

- **Existing data used for side-by-side comparison (not newly measured here; numbers taken from the original reports)**: `qwen4-nvfp4`, `flash-next-iq2xs` ([12-07](2026-12-07-basalt-model-switching.md), Basalt), and the 12-05 `qwen4-q4kxl`, `flash-next-iq3s` on Strata with the old llm-bridge version ([12-05](2026-12-05-model-comparison-real-tasks.md)).

The Flash-Next files are close in size (Basalt `IQ2_XS` 79.9 GB, Strata `IQ3_S` ~83.6 GB, Basalt `IQ3_XXS` 87.6 GB), but the quantization recipes differ: Strata's is `GSQ-RCO` (a GGUF from ISTA DASLab), while Basalt's official one is Unsloth's dynamic quantization (`UD-`). The bit number in the name cannot be taken directly as the quality gap. The fourth set (`GSQ-RCO IQ3_S` converted to `.basalt`) uses exactly Strata's weights.

## 1. Test Method

### Where the tasks come from

The same set of tasks and the same method as 12-05 and 12-07: each task is taken from the project's real git history, with the version before a real commit as the starting point (`docs/` removed), that commit's tests added to the project, the task description written in English for the local model with the note "the tests are already in a certain file; make them pass, do not modify the tests," and the verification command being those tests (the Web project also adds `tsc --noEmit`). Verified in advance: the reference solution passes, the starting state fails.

### How it was run

- `delegate_task`, `reasoning: low`, `max_tool_calls` set to `30` or `40` depending on task size, `thinking_budget` left at the default (`4096`; Strata sends it as `thinking_budget`, Basalt as `reasoning_budget_tokens`).
- Each task run `2` times per model, each time on a fresh copy of the project, executed sequentially (no parallelism). Four sets, `12` runs each, `48` runs in total.
- Results are taken from llm-bridge's report, and the script **independently re-runs the verification command**, while also checking whether test files were modified. The two agreed in all `48` runs; no test files were modified.
- **How the models were switched**: on Strata the user reloaded manually in the desktop app (load qwen4 and finish 12 runs, then load flash-next and run 12), with llm-bridge configured as `server = "strata"` and `model` set to the name on the engine; on Basalt, `model` in `delegate_task` carried `flash-next-xxs` and `flash-next-gsq`, with `POST /v1/load` used to preload before testing (each load took about `40` seconds and is not counted in any task's duration).
- **How the `.basalt` for `GSQ-RCO IQ3_S` was made**: using Basalt `v0.7.1`'s source, `tools/convert/convert.py --gguf <Strata's GGUF shard 1> --sections-from <UD-IQ3_XXS's .basalt>`, taking `226` seconds. `--sections-from` copies the drafter (MTP) and vision sections as-is from the `UD-IQ3_XXS` pack, so this pack's MTP drafter is not `GSQ-RCO`-specific; the experts (`50,292,326,400` bytes) and dense (`1,538,035,200` bytes) sizes are exactly the same as Strata's own pack. After conversion, `--verify` compared against the source GGUF: `1224` tensors, `0` different. The converter warns that self-converted packs are slower than official ones, so the speed numbers for this set are for reference only.

### The two project batches

| Project | Tech stack | Public status | Number of tasks |
| --- | --- | --- | --- |
| llm-bridge itself | Rust | Public | 3 (A, B, C; content same as 12-07 §2) |
| Project Y | Next.js / React / TypeScript Web frontend | Private (de-identified; no names, file names, commits, or copy listed) | 3 (Y1, Y2, Y3; content same as 12-07 §2) |

## 2. Results

### 2.1 Strata + new llm-bridge version (newly measured in this report)

| Task | Run | qwen4 result | qwen4 duration | qwen4 calls | flash-next result | flash-next duration | flash-next calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A | 1 | `success` | 40s | 15 | `success` | 132s | 21 |
| A | 2 | `success` | 31s | 10 | `success` | 284s | 28 |
| B | 1 | `success` | 94s | 16 | `success` | 293s | 19 |
| B | 2 | `success` | 179s | 20 | `success` | 450s | 25 |
| C | 1 | `success` | 60s | 22 | `success` | 233s | 23 |
| C | 2 | `success` | 61s | 19 | `success` | 210s | 23 |
| Y1 | 1 | `success` | 23s | 12 | `success` | 66s | 21 |
| Y1 | 2 | `success` | 19s | 11 | `success` | 78s | 27 |
| Y2 | 1 | `success` | 27s | 10 | `success` | 59s | 12 |
| Y2 | 2 | `success` | 24s | 8 | `success` | 46s | 9 |
| Y3 | 1 | `success` | 41s | 18 | `success` | 115s | 22 |
| Y3 | 2 | `success` | 38s | 18 | `success` | 117s | 25 |
| **Total** | | **12/12** | Rust avg 78s, Y avg 29s | Avg 14.9 | **12/12** | Rust avg 267s, Y avg 80s | Avg 21.3 |

Both models passed on the first verify in all 12 runs. Every run used `run_check` (`1`–`5` times). Reasoning makes up the bulk of flash-next's output: Rust tasks averaged `14.3k` output tokens, of which `11.2k` was reasoning.

### 2.2 Flash-Next `UD-IQ3_XXS` on Basalt (newly measured in this report)

| Task | Run | Result | Duration | calls |
| --- | --- | --- | --- | --- |
| A | 1 | `gave_up`¹ | 377s | 30 |
| A | 2 | `success`¹ | 313s | 31 |
| B | 1 | `success` | 443s | 18 |
| B | 2 | `success` | 857s | 25 |
| C | 1 | `success` | 306s | 28 |
| C | 2 | `success` | 412s | 23 |
| Y1 | 1 | `success` | 60s | 20 |
| Y1 | 2 | `success` | 71s | 25 |
| Y2 | 1 | `success` | 71s | 14 |
| Y2 | 2 | `success` | 55s | 10 |
| Y3 | 1 | `success` | 138s | 24 |
| Y3 | 2 | `success` | 217s | 36 |
| **Total** | | **11/12** (Rust `5/6`, Y `6/6`) | Rust avg 451s, Y avg 102s | Rust avg 25.8, Y avg 21.5 |

¹ The model used up all its tool calls without calling `finish` itself. llm-bridge still ran one verify after the limit: A run 1 failed (`gave_up`; the compile errors were that the `keep_eol` and `parse` functions are private and were not changed so the new module could use them), A run 2 passed, so it is recorded as `success` (the report notes "the model did not call finish itself").

| Local usage | Rust (6 runs) | Y (6 runs) |
| --- | --- | --- |
| Output tokens (average) | 30.3k | 5.6k |
| Passed on the first verify | 5/6 | 6/6 |
| Final pass | 5/6 | 6/6 |
| Prompt cache hit rate | 90%–94% | 85%–96% |

Basalt's responses do not break out reasoning tokens, so there is no "of which reasoning" row here (output tokens already include thinking).

### 2.3 Flash-Next `GSQ-RCO IQ3_S` on Basalt (the same weights as Strata, newly measured in this report)

| Task | Run | Result | Duration | calls |
| --- | --- | --- | --- | --- |
| A | 1 | `gave_up`² | 478s | 30 |
| A | 2 | `gave_up`² | 250s | 30 |
| B | 1 | `success` | 631s | 24 |
| B | 2 | `success` | 605s | 31 |
| C | 1 | `success` | 457s | 39 |
| C | 2 | `success` | 345s | 29 |
| Y1 | 1 | `success` | 65s | 27 |
| Y1 | 2 | `success` | 75s | 28 |
| Y2 | 1 | `success` | 92s | 23 |
| Y2 | 2 | `success` | 80s | 17 |
| Y3 | 1 | `success` | 195s | 37 |
| Y3 | 2 | `success` | 210s | 36 |
| **Total** | | **10/12** (Rust `4/6`, Y `6/6`) | Rust avg 461s, Y avg 120s | Rust avg 30.5, Y avg 28.0 |

² Both A runs used up all `30` tool calls without calling `finish` themselves, and both subsequent verification runs hit the same compile error. The `keep_eol` and `parse` functions are private (the same kind of error as A run 1 with `IQ3_XXS`). Neither run used `run_check`; the two runs used `18` and `21` calls respectively to read `dep:` paths, and file writing consisted of just `1` call each to `create_file` and `edit_file`.

| Local usage | Rust (6 runs) | Y (6 runs) |
| --- | --- | --- |
| Output tokens (average) | 29.6k | 6.8k |
| Passed on the first verify | 4/6 | 6/6 |
| Final pass | 4/6 | 6/6 |
| Prompt cache hit rate | 88%–95% | 88%–95% |

All `4` runs of B and C used `run_check` (`2`–`3` times each); neither of the `2` A runs did. Again, there is no reasoning-token breakdown.

### 2.4 Side-by-side comparison (6 runs per cell)

For columns marked "12-05" and "12-07", the numbers come from those reports, not from new measurements in this one.

| | qwen4: Strata old version (12-05) | qwen4: Strata new version | qwen4: Basalt (12-07) | flash-next: Strata old version (12-05) | flash-next: Strata new version | flash-next: Basalt `IQ2_XS` (12-07) | flash-next: Basalt `IQ3_XXS` | flash-next: Basalt `GSQ-RCO IQ3_S` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Quantization | `UD-Q4_K_XL` | `UD-Q4_K_XL` | `NVFP4` | `GSQ-RCO-IQ3_S` | `GSQ-RCO-IQ3_S` | `UD-IQ2_XS` | `UD-IQ3_XXS` | `GSQ-RCO-IQ3_S` (same file as Strata) |
| llm-bridge version | Old | New | New | Old | New | New | New | New |
| Rust passes | 3/6 | **6/6** | **6/6** | 6/6 | **6/6** | 5/6 | 5/6 | 4/6 |
| Rust passed on first verify | 1/6 | 6/6 | 5/6 | 5/6 | 6/6 | 5/6 | 5/6 | 4/6 |
| Rust average duration | 110s | 78s | 64s | 369s | 267s | 497s | 451s | 461s |
| Rust average calls | 23 | 17.0 | 18.5 | 25 | 23.2 | 31.3 | 25.8 | 30.5 |
| Rust average output tokens | 10.0k | 6.9k | 6.7k | 19.0k | 14.3k | 34.3k | 30.3k | 29.6k |
| Y passes | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |
| Y average duration | 27s | 29s | 21s | 94s | 80s | 107s | 102s | 120s |
| Y average output tokens | 2.4k | 2.2k | 2.4k | 4.1k | 3.5k | 6.8k | 5.6k | 6.8k |

### 2.5 Cross-checks: sampling, thinking effort level, and per-turn output volume

This section answers "could Basalt's doubled output be caused by different settings," in three parts.

**Sampling defaults (read from both sides' source code and config files, not measured).** llm-bridge sends no sampling parameters (`temperature`, `top_p`, `top_k` are absent from the source). Strata (currently active component version `0.1.76`; whether it was the same version at test time was not checked) uses the model card values for requests without specified sampling: `temperature 1.0`, `top_p 0.95`, `top_k 20`; only the `qwen35moe` family switches to greedy, and Flash-Next (`qwen4exp`) is not in it. The user's Strata config file has no `sampling` field. Basalt reads the same `1.0`/`0.95`/`20` from the pack's metadata. The sampling defaults on both sides are the same. Strata's desktop app has an additional "Chat settings" layer that might override this; that cannot be determined from the files.

**Single-turn probe of `reasoning_effort` (same prompt, hitting each engine's `/v1/chat/completions` directly, not through llm-bridge, `1` run per level, Strata with streaming):**

| Level | Strata output tokens | Strata thinking (characters) | Strata duration | Basalt output tokens | Basalt thinking (characters) | Basalt duration |
| --- | --- | --- | --- | --- | --- | --- |
| `none` | 658 | 0 | 9s | 542 | 0 | 6s |
| `low` | 3,654 | 9,761 | 56s | 1,378 | 856 | 17s |
| `medium` | 6,536 | 19,035 | 101s | 1,682 | 1,357 | 21s |
| `high` | 10,383 | 30,306 | 161s | 7,525 | 21,932 | 106s |

Both sides inject the same sentence from the template for `low` (`Reasoning effort is set to low. Keep your thinking brief and focused, moving directly to the conclusion without unnecessary elaboration.`). The results of this probe go in the **opposite direction** from the tool loop: in a single-turn exchange, Strata thinks more than Basalt at every level (`low` is `9,761` vs. `856` characters). So the `reasoning_effort` level cannot explain Basalt's higher output in the tool loop; the two engines also react differently to the same level, and the cause was not determined in this report.

**Per-turn output volume (Rust tasks, `6` runs per group, data from each run's per-turn `completion_tokens`):**

| | Strata `IQ3_S` (new version) | Basalt `IQ3_XXS` | Basalt `GSQ-RCO IQ3_S` |
| --- | --- | --- | --- |
| Total turns | 108 | 118 | 138 |
| Average turns per run | 18.0 | 19.7 | 23.0 |
| Per-turn output, median | 266 | 945 | 860 |
| Per-turn output, average | 794 | 1,542 | 1,286 |
| Share of turns with output over 2,000 tokens | 12% | 32% | 23% |

The turn counts differ by only `1.1`–`1.3`x, but the per-turn output medians differ by `3.2`–`3.6`x. That is, the higher output on Basalt is mainly because each turn is written longer, not because there are many more turns.

**The difference only appears after turn 4 (median per-turn output tokens, grouped by turn index within each run):**

| Turn | Strata `IQ3_S` (new version) | Basalt `IQ3_XXS` | Basalt `GSQ-RCO IQ3_S` |
| --- | --- | --- | --- |
| Turn 0 | 64 (n=6) | 66 (n=6) | 65 (n=6) |
| Turns 1–3 | 91 (n=18) | 80 (n=18) | 103 (n=18) |
| Turns 4–8 | 722 (n=30) | 2,013 (n=30) | 1,366 (n=30) |
| Turn 9 onwards | 328 (n=54) | 1,384 (n=64) | 970 (n=84) |

The first few turns (listing directories, reading files) are equally short in all three groups; the average number of tool calls per turn is also the same (`1.29`/`1.31`/`1.33`). The divergence happens in the phase where the context has grown to about `16k` tokens or more and the model starts planning and editing files.

**What is added is mostly thinking, not code.** Estimating roughly by dividing the parameter character counts of `edit_file`/`create_file` by `3.5`, the content written per run is about `2.0k` tokens on Strata and about `3.1k`–`3.3k` tokens on Basalt (edit counts `4.8` vs. `6.5`–`6.8`); this is only a small part of the output gap (about `15k` tokens). Strata's flash-next output of `14.3k` includes `11.2k` of reasoning; Basalt has no breakdown, but after subtracting written content, thinking amounts to about `26k` tokens (rough estimate, about `2.3`x Strata's).

### 2.6 Replay experiment: sending the same request to both engines

To avoid relying on the trajectories each engine generated on its own, I recorded the requests llm-bridge actually sent with a logging proxy (forwarding as-is, storing only requests), then replayed the same requests as-is to both engines, `3` times each. The requests were taken from one recorded execution of task B each (one on Strata, one on Basalt, both `success`), so there are two kinds of "history": ones Strata generated itself, and ones Basalt generated itself. Engine names and models: Strata used `iq3_s`, Basalt used `flash-next-gsq` (the same weights). Thinking budget `4096` on both sides (Strata via `thinking_budget`, Basalt via `reasoning_budget_tokens`).

**Replay output tokens (average of `3` runs per cell, parentheses list each run):**

| History source | Request (which turn) | Strata | Basalt |
| --- | --- | --- | --- |
| Strata-generated | Turn 3 | 3,985 (4,185/3,557/4,214) | 4,001 (4,213/4,214/3,577) |
| Strata-generated | Turn 4 | 5,385 (5,992/6,000/4,162) | 5,565 (6,377/6,150/4,168) |
| Strata-generated | Turn 8 | 48 (34/54/57) | 252 (224/395/138) |
| Strata-generated | Turn 12 | 510 (505/513/512) | 537 (564/509/537) |
| Basalt-generated | Turn 7 | 2,221 (2,961/234/3,468) | 4,222 (3,711/4,142/4,813) |
| Basalt-generated | Turn 8 | 2,031 (2,495/2,117/1,482) | 3,478 (2,706/3,439/4,290) |
| Basalt-generated | Turn 9 | 562 (1,501/93/93) | 2,707 (3,750/2,296/2,074) |
| Basalt-generated | Turn 11 | 41 (53/23/46) | 2,672 (2,611/1,703/3,703) |

On Strata-generated histories the two are about the same; on Basalt-generated histories Basalt thinks far more (later turns differ by up to about `60`x). So it cannot be said that Basalt's trajectory is harder: given the same history, Strata only produces a few dozen tokens on the later turns.

**The difference found: where the thinking-effort sentence is placed.** For every request, Strata's reported prompt tokens are exactly `42` more than Basalt's. Counting the rendered result of the same request with Basalt's tokenizer matches the number Basalt reports (`15,954`), and the text after both frontends apply the template is character-for-character identical (`44,700` characters), so the extra `42` are added by Strata after the template. Sending a very short message (`hi`) to Strata: default and `high` are `53` tokens, `medium` is `79`, `low` is `83`, `none` is `55`. `low` is `30` more than the default, exactly the length of one system turn (`<|im_start|>system\n` + `Reasoning effort is set to low. Keep your thinking brief and focused, moving directly to the conclusion without unnecessary elaboration.` + `<|im_end|>\n`, counting to `30` with the same tokenizer). This is Strata's `effort_position: end` mode (the `effort_end` branch of `render_prompt` in Strata's `server.py`): the history is rendered at the default level (`xhigh`), and the sentence for the non-default level is added as a separate final system turn, right where the model is to answer. `42 = 30 (the final turn) + 12 (the part where the leading xhigh sentence at 37 tokens is longer than the low sentence at 25 tokens)`. Basalt places the `low` sentence only once at the very front of the prompt; its code also has the `effort_end` flag, but in the release file `serve/service.py` it is only ever set to `False`, with no path turning it on.

**Verification: replaying on Basalt with Strata's layout.** Sending raw text via `/v1/completions` with the same layout as Strata (history rendered at the default level, the `low` sentence as the final system turn, followed by `<|im_start|>assistant\n<think>\n`); the prompt tokens assembled this way match Strata's reported numbers exactly (e.g., turn 11: `20,402`). The control group also goes through `/v1/completions`, but puts `low` at the front. Taking the same set of `4` requests from Basalt-generated histories, `3` runs each:

| Request | Strata (original) | Basalt chat (original layout) | Basalt completions, `low` at front (control) | Basalt completions, `low` at end (Strata layout) |
| --- | --- | --- | --- | --- |
| Turn 7 | 2,221 | 4,222 | 4,282 | 3,249 |
| Turn 8 | 2,031 | 3,478 | 3,440 | 1,634 |
| Turn 9 | 562 | 2,707 | 1,914 | 1,458 |
| Turn 11 | 41 | 2,672 | 1,304 | 72 |
| **Average of `12` runs** | **1,214** | **3,270** | **2,735** | **1,603** |
| Median of `12` runs | 858 | 3,571 | 3,013 | 1,146 |

The control group is close to the original chat results (the endpoint is not a variable). Just moving the sentence to the end, Basalt's average drops from `2,735` to `1,603` and its median from `3,013` to `1,146`, close to Strata. This is `4` requests × `3` runs, all from a single trajectory, so the noise in individual cells is large (e.g., the control group hit `3,559` once on turn 11); do not treat the numbers as exact values.

### 2.7 End-to-end: turning on `effort_end` on Basalt, retesting only task A (`4` runs)

The Basalt release has no setting to enable this feature, so the test installation (engine ID `basalt-0.7.1-effortend`) made two changes: `serve/service.py`'s `self.effort_end = False` changed to "true when the environment variable `BASALT_EFFORT_END=1` is set" (plus `import os`; nothing else changed), and adding `"tail-role-token": 8678` (the token id of the word `system`) to the `flash-next-gsq` entry. Started with `BASALT_EFFORT_END=1`. Verification method: prompt tokens for the same very short message (`hi`); Basalt at each level is `53` (default), `53` (`high`), `79` (`medium`), `83` (`low`), `55` (`none`), matching Strata item by item. All other settings are the same as §2.3's `GSQ-RCO IQ3_S`; only task A was rerun, `4` times (more than other groups, because A is the task that originally failed).

| Run | Result | Duration | calls | Called `finish` itself | `run_check` | `dep:` reads | Output tokens |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `success` | 143s | 15 | Yes | 1 | 0 | 8.8k |
| 2 | `success` | 125s | 19 | Yes | 1 | 2 | 6.7k |
| 3 | `success`³ | 223s | 30 | No | 2 | 11 | 13.5k |
| 4 | `success` | 189s | 29 | Yes | 1 | 10 | 11.3k |
| **Total** | **4/4**, passed on the first verify `4/4` | Avg 170s | Avg 23.2 | `3/4` | | | Avg 10.1k |

³ Used up all `30` tool calls without calling `finish` itself; the subsequent verify passed, recorded as `success` (the report notes the model did not call `finish`).

Comparison with the other combinations for the same task A:

| | Strata `IQ3_S` | Basalt (`low` at front, `6` runs total across the three quantizations) | Basalt `GSQ-RCO IQ3_S`, with `effort_end` on |
| --- | --- | --- | --- |
| Runs | 2 | 6 | 4 |
| Final pass | 2/2 | 2/6 | **4/4** |
| Called `finish` itself | 2/2 | 0/6 | 3/4 |
| Average duration | 208s | `GSQ-RCO IQ3_S` two-run average 364s (the other four runs are `377s`, `313s` and the two 12-07 `IQ2_XS` runs, not summed here) | 170s |
| Average output tokens | 10.3k | `GSQ-RCO IQ3_S` two-run average 21.9k | 10.1k |
| `dep:` reads (per run, within `30` calls) | `6`, `11` | `14`–`21` | `0`, `2`, `11`, `10` |

This is `4` runs, only task A, one task, one engine configuration; the Rust B and C tasks and the Web project were not retested, so it is unknown how much the overall output volume and duration drop. Task A's results are close to Strata (duration `170s` vs. `208s`, output `10.1k` vs. `10.3k`, same pass rate).

## 3. Observations

- **The new llm-bridge version alone has a clear effect.** Same engine, same model file, only the llm-bridge version swapped: qwen4's Rust passes went from `3/6` to `6/6`, and passes on the first verify from `1/6` to `6/6`; the two 12-05 failures on task B both passed this time. flash-next already passed everything, but output dropped from `19.0k` to `14.3k` and duration from `369s` to `267s`. This version gap includes `run_check`, `delete_file`/`move_file`, `dep:` paths and other changes; which one is responsible cannot be separated here. The new version's qwen4 used `run_check` in all `24` runs on Strata and Basalt, and never used a `dep:` path.
- **qwen4's performance is similar after changing engine and quantization.** `UD-Q4_K_XL` (Strata) vs. `NVFP4` (Basalt): Rust average `78s` vs. `64s`, output `6.9k` vs. `6.7k`, passes `6/6` both. So qwen4's full pass in 12-07 should be attributed to the new llm-bridge version, not to Basalt or NVFP4.
- **On Basalt, Flash-Next's `IQ2_XS` and `IQ3_XXS` are about the same, and both are wordier than Strata's `IQ3_S`.** `IQ2_XS` vs. `IQ3_XXS`: Rust average output `34.3k` vs. `30.3k`, duration `497s` vs. `451s`, passes `5/6` both; Y average output `6.8k` vs. `5.6k`. Strata `IQ3_S` (new version) is Rust output `14.3k`, duration `267s`. That is, within Basalt's `UD-` series, going from a 79.9 GB file to 87.6 GB only narrows the gap a little; it does not come close to Strata's numbers.
- **So flash-next's regression in 12-07 cannot be explained by "`IQ2_XS` bits are too low."**
- **The same weights on Basalt are still wordier than Strata, so it is not the quantization recipe.** The fourth set uses Strata's `GSQ-RCO IQ3_S` (`--verify` `0` tensors different); on Basalt it averages `29.6k` Rust output, `461s` duration, `4/6` passes — almost the same as Basalt's `UD-IQ3_XXS` (`30.3k`, `451s`, `5/6`), while Strata is `14.3k`, `267s`, `6/6`. The Web project is the same direction (duration `120s` vs. `80s`, output `6.8k` vs. `3.5k`, both `6/6`). Three different quantizations perform similarly on Basalt, while the same weights are clearly different on Strata; the remaining difference lies in the engine or the engine's settings.
- **The difference is in longer turns, not more turns.** See §2.5: average turns per run is Strata `18.0`, Basalt `19.7`–`23.0`; but the per-turn output median is `266` vs. `860`–`945` tokens. The sampling defaults (read from both sides' source and config) are the same, and the injected `reasoning_effort: low` sentence is the same too; in the single-turn probe it is Strata that thinks more (§2.5). So the difference is not caused by the sampling settings or the thinking-effort values. It appears only in the multi-turn tool loop, in the phase where the context has grown to about `16k` tokens or more, and it is mainly the thinking that gets longer. The replay and layout experiments in §2.6 point to one cause: Strata places the "thinking effort" sentence at the end of the prompt (`effort_position: end`), while Basalt only places it at the front.
- **The position of the thinking-effort sentence is currently the difference that looks most like the cause.** Replaying the same request to both engines: on Strata-generated histories the output volumes are close, while on Basalt-generated histories Basalt thinks far more (§2.6); for every request Strata's prompt is `42` tokens longer than Basalt's, because Strata has `effort_position: end` on. Replaying on Basalt with Strata's layout, the average over `12` runs drops from `2,735` to `1,603` (median from `3,013` to `1,146`), with Strata at `1,214` (`858`). This is a strong clue, but the replay is only `4` requests × `3` runs, one trajectory. The end-to-end verification is in §2.7: with Basalt's `effort_end` turned on, task A — which previously never wrapped up by itself — passed all `4` runs, with `3` calling `finish` themselves, and output and duration close to Strata; but only A was tested, so this cannot be called the whole cause, nor can it be said how much the other tasks would shrink.
- **Another unverified clue: the guard against thinking loops.** Strata's server layer checks the thinking content every `512` output tokens, and ends thinking if `25%` of the last `2000` characters fall in a `12`-character phrase repeated three times; Basalt by default only ends thinking when "the same token repeats `256` times consecutively" (`thinking-loop-tokens`). This might make Strata's thinking shorter, but I found no log record of this mechanism firing in Strata's logs, so it remains a candidate; the replay in §2.6 already explains most of the output difference via the layout difference, which makes this item less important.
- **Generation speed on Basalt is not slower.** Roughly estimating by dividing average output tokens by average duration (including tool execution time): Rust tasks — Strata `IQ3_S` ~`53` tok/s, Basalt `IQ3_XXS` ~`67` tok/s, Basalt `IQ2_XS` ~`69` tok/s, Basalt `GSQ-RCO IQ3_S` ~`64` tok/s (this group's pack was self-converted, and the converter states self-converted packs are slower than official ones). It is slow because it writes more: Rust output is about `2.1`x (`30.3k` vs. `14.3k`).
- **Flash-Next spends many tool calls on `dep:` paths (reading dependency package source) on task A, even more on Basalt.** Counting from the tool call logs per task, `dep:` was only used by flash-next, and only in A (which depends on `toml_edit`): Strata new version `6`, `11` calls (out of `21`, `28` total), Basalt `IQ2_XS` `18`, `14` (of `31`, `30`), Basalt `IQ3_XXS` `15`, `16` (of `30`, `31`), Basalt `GSQ-RCO IQ3_S` `18`, `21` (of `30`, `30`). qwen4 never used one in its `24` runs under the new llm-bridge (Strata and Basalt, `12` each).
- **flash-next on Basalt hit the tool-call limit on every run of task A.** For `IQ2_XS`, `IQ3_XXS`, and `GSQ-RCO IQ3_S`, `2` runs each — `6/6` A runs had not called `finish` when the limit hit (`2` still passed, `4` failed); Strata `IQ3_S`'s two A runs both wrapped up by themselves within `28` calls. Basalt's `6` runs also never used `run_check`, while Strata's two runs used it `2` and `3` times; qwen4 used `run_check` in Basalt's A runs (`1`, `3` times). The `dep:` reads for `GSQ-RCO IQ3_S` were `18`, `21` (of `30`, `30` total). Having the limit eaten by more than half on dependency source reading is a possible cause of this difference, but this is an observation from `6` vs. `2` runs, not a conclusion.
- **Of Flash-Next's `4` failures on Basalt, `3` are the same kind of error.** `IQ2_XS`'s A run 2 was wrong API usage of `toml_edit`; `IQ3_XXS`'s A run 1 and both `GSQ-RCO IQ3_S` A runs all missed changing the visibility of existing functions (`keep_eol`, `parse`), compile error `E0603`. All `4` were verified only after using up their tool calls, with no `run_check` run along the way.
- **For simple, well-specified tasks, every combination passed.** Project Y's `8` groups (`6` runs each) were all `6/6`; the differences are only in duration and output volume.

## 4. Limitations

- **Small sample**: only `2` runs per cell, `6`–`12` runs per group. The pass-rate differences (`5/6` vs. `6/6`) are a single run apart and cannot be treated as evidence; the duration and output differences are more believable because they are directionally consistent across the three Rust tasks, but still not statistical conclusions.
- **Quantization recipe and engine are separated; within the engine difference, one item has been found (the position of the thinking-effort sentence), the rest has not been unpacked.** The fourth set runs the same weights on two engines, so the difference is not in the quantization recipe. §2.6 found that Strata's and Basalt's prompt layouts differ (the thinking-effort sentence at the end or at the front) and verified via replay that this has a large effect; but "the engine" also includes MTP speculative decoding settings (Strata `--spec 4 --spec-min-p 0.5`, using its own drafter; Basalt `spec=8`, with this group's drafter taken from the `UD-IQ3_XXS` pack), expert cache and prefetch policies, thinking-loop guards, and the server layer's handling of prompts and tool calls; these were not turned off or aligned item by item.
- **End-to-end only verified task A (`4` runs).** With `effort_end` on, A passed all runs (§2.7); but only A was retested — B, C, and the Web project were not retested, so the overall drop in output volume and duration is unknown. The Basalt installation used for testing has two local modifications (§2.7), so this is not the release build's behavior.
- **Sampling defaults, KV type, context size, and the thinking-effort wording are the same on both sides; `effort_position` differs.** This is the only user-visible setting currently known to be definitively different (Strata is `end`; Basalt does not have this setting).
- **The llm-bridge version gap cannot be subdivided.** There are multiple changes between the old and new versions; this report can only say "the new version is better than the old," not which change is responsible.
- **The side-by-side table mixes data from different dates.** Columns marked 12-05 and 12-07 come from the original reports; their execution times and environments (Strata's settings at the time, Basalt's load state) were not the same session; only "Strata new version," "Basalt `IQ3_XXS`," and "Basalt `GSQ-RCO IQ3_S`" are newly measured here, and they share the same llm-bridge version and the same configuration set as 12-07's `IQ2_XS`.
- **The task descriptions are very specific**: they list nearly every interface, behavior, and even the copy, and the tests are in the project. Vague descriptions or tasks without tests could produce different results.
- **No cloud agent**: cloud planning, review, and waiting/polling consumption cannot be measured, nor the cost of "the cloud taking over after a local failure," so net cloud quota savings cannot be computed.
- **Limited tech stacks**: only Rust and TypeScript.
- **Model reloading**: Strata was reloaded manually, and reload time is not counted in any task; Basalt `IQ3_XXS` and `GSQ-RCO IQ3_S` were preloaded before testing. Shortly after `GSQ-RCO IQ3_S` was loaded, another client once requested `qwen4` and swapped the model out (not a request from this test); after I reloaded, it was not swapped again during the test period, but which model was loaded during each task's execution was not checked run by run.
- **Self-converted pack**: the `.basalt` for `GSQ-RCO IQ3_S` was converted by me with the converter, with the drafter taken from another pack; the converter states self-converted packs are slower than official ones, so this group's speed is for reference only. The weights themselves were confirmed identical to the source by `--verify`.
- **Basalt does not report reasoning tokens**: the thinking volume on Basalt cannot be broken out; only total output volume can be compared.
