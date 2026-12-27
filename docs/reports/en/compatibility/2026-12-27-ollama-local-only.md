# Engine compatibility | Ollama: the local model on its own (no cloud agent)

**English** | [繁體中文](../../compatibility/2026-12-27-ollama-local-only.md)

> Back to [compatibility tests](README.md) | [all reports](../README.md) | [hardware profiles](../hardware-profiles.md)

The question: does handdown work with Ollama? A script called the delegation tool directly. **No cloud agent wrote, reviewed or continued the tasks**, and the local model received the task text unchanged. The pass counts here are therefore not comparable with the [delegation experiments](../ab-experiment/README.md). The follow-up with a cloud agent is [a separate report](2026-12-27-ollama-cloud-delegation.md).

## Summary

- With default settings, small tasks passed and larger ones failed outright: Ollama served only `4,096` tokens of context on this machine.
- With the context raised to `65,536`, `3` of 11 real tasks passed and `7` stopped on HTTP 400.
- Rerunning the 8 failures at `131,072` passed `3` more, `6/11` in total.
- Three handdown problems were found, all fixed (section 4).

- **Date**: `2026-12-27`
- **handdown version**: `0.21.1` (released build, before the fixes)
- **Inference host**: `win-5060ti` (16 GB VRAM)
- **Engine**: `ollama` (`0.40.26`)
- **Local model**: `qwen4-ollama-q4km` (`qwen4:35b-a3b-q4_K_M`), default reasoning

## 1. Method

- Small checks: a minimal task, 5 small puzzles (3 of them with acceptance tests that contradict each other, where the right behavior is to ask), and a task that has to read a large file.
- Real tasks: 11 tasks from two private projects (C#, TypeScript front end), the same set and labels as the [private-project pilot](../ab-experiment/2026-12-18-pilot-private-projects.md). Tests were all failing at the start; afterwards the harness ran verification again and checked that no test file changed. One run per task per setting.
- Context size was set with the `OLLAMA_CONTEXT_LENGTH` environment variable. The `131,072` round also set `context_length = 131072` in the handdown config.

## 2. Small checks

| Check | context 4,096 | context 65,536 |
| --- | --- | --- |
| Minimal task | pass (115 s including model load) | pass (26 s), `revert_task` works |
| Small puzzles (normal) | 1 passed | 2 passed, `continue_task` works |
| Small puzzles (contradicting tests, 3) | not run | all 3 returned `needs_input` with the right question; no test edits or workarounds |
| Large-file task | failed (HTTP 400: prompt longer than the context) | pass (146 s, peak 29.1k) |

The 4,096 failure was reported as `model_server` with advice to call `continue_task`, which could only fail again.

## 3. Real tasks

| Task | 65,536 | s | Peak context | Rerun at 131,072 | s | Peak context |
| --- | --- | ---: | ---: | --- | ---: | ---: |
| W1 back-end API: settings and read-only query (large) | HTTP 400 | 248 | 65.5k | stopped, context full | 700 | 122.5k |
| W2 back end: two file parsers and an API (large) | verify failed | 687 | 65.5k | **pass** | 464 | 56.1k |
| W3 back end: extra field in an import flow (medium) | HTTP 400 | 290 | 65.4k | stopped, context full | 669 | 118.5k |
| W4 background service: state transition (medium) | HTTP 400 | 390 | 65.3k | **pass** | 392 | 86.4k |
| W5 back end: parser keeps more markers (small) | **pass** | 147 | 34.7k | — | | |
| W6 back end: batch settings API (medium) | HTTP 400 | 686 | 65.4k | stopped, context full | 751 | 118.3k |
| W7 background service: claim condition (small) | HTTP 400 | 447 | 65.2k | verify failed | 347 | 62.1k |
| W8 back end: statistics API and authorization (medium) | **pass** | 290 | 54.8k | — | | |
| W9 front end: pure logic and components (medium) | HTTP 400 | 2116 | 65.5k | verify failed | 727 | 91.2k |
| W10 back end: queries and authorization (medium) | **pass** | 99 | 17.9k | — | | |
| W11 background service: flow refactor (medium) | HTTP 400 | 395 | 65.5k | **pass** | 519 | 82.3k |

- `65,536`: `3/11` passed. `131,072`: of the 8 reruns, `3` passed, `3` stopped with the context full and `2` failed verification. No test file was changed.
- W2 passed at `131,072` using only 56.1k, so its earlier failure was not necessarily caused by the context; with one run per cell it cannot be told.

### Speed

| Context | Prompt (tok/s, median) | Output (tok/s, median) | Model on CPU / GPU |
| --- | ---: | ---: | --- |
| 65,536 | about 775 | about 55 | 67% / 33% |
| 131,072 | about 710 | about 51 | 71% / 29% |

The model does not fit in 16 GB of VRAM and runs mostly on the CPU. Puzzles took 8–30 s, real tasks mostly 2–12 minutes, the longest 35 minutes. Other engines were not timed on the same tasks on this machine, so this report does not compare engine speed.

## 4. What handdown had to change

| Problem | What the user saw | Fix |
| --- | --- | --- |
| Context size not detected (Ollama's `/v1/models` does not report it) | the 75% / 90% wrap-up guard never ran, so tasks ran until full | read Ollama's `/api/ps`; if the model is not loaded yet, ask again after the first reply |
| Ollama rejects an assistant message with neither content nor tool calls | HTTP 400 `invalid message content type: <nil>` ended the task (7 tasks here) | send `content: ""` for such a message |
| The 400 for a prompt longer than the context was treated as a model server fault | advice to `continue_task`, which would fail again | report it as `context_full` and suggest a new, smaller task |

The setup guide now also says that Ollama serves only 4,096 tokens by default under 24 GB of VRAM (set `OLLAMA_CONTEXT_LENGTH`), and that tags such as `-nvfp4` and `-mlx` did not run on Windows (`-nvfp4` reported MLX unavailable here); pick `-q4_K_M`.

## 5. Limitations

- One machine, one model, one quantization, one run per cell.
- No cloud agent: the task text was not rewritten for the local model, and nothing was continued or taken over.
- The over-length error wording for llama.cpp and vLLM is matched from their documentation and was not tested.
- The `131,072` round reran only the failures, so the combined `6/11` gave failed tasks a second chance.
