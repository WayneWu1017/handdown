# Which local model should I try?

[Benchmarks](../benchmarks.md) · [Hardware and settings](hardware.md) · [Model data](data/model-comparisons.json)

For a first run on the tested RTX 5060 Ti, **Qwen4-35B-A3B** is a good starting point. In the Strata rerun, both models passed every check. Qwen4 averaged 78 seconds per Rust run and 29 seconds per TypeScript run. Qwen3.8-Flash-Next averaged 267 and 80 seconds respectively. An earlier build produced a different trade-off.

## Three studies on the same six tasks

A script called `delegate_task` with low reasoning effort. Each configuration ran three Rust tasks and three TypeScript web tasks twice each. The Rust tasks came from handdown itself, then called llm-bridge. The web work included a query API, a React component and a pair of backend fixes. There was no cloud agent, so these tests measure local execution alone.

Each pair of numbers gives the mean per run for **Rust / TypeScript**. Output includes reasoning. Dates refer to the December 2026 reports. The last report reproduces earlier columns, counted only once here.

| Report · build | Engine | Model and quantization | Passed | Seconds | Output tokens |
| --- | --- | --- | ---: | ---: | ---: |
| [Dec 5](../reports/en/model-comparison/2026-12-05-model-comparison-real-tasks.md) · 0.1.1 | Strata | Qwen4 UD-Q4_K_XL | 9/12 | 110 / 27 | 10.0k / 2.4k |
| [Dec 5](../reports/en/model-comparison/2026-12-05-model-comparison-real-tasks.md) · 0.1.1 | Strata | Flash-Next IQ3_S | 12/12 | 369 / 94 | 19.0k / 4.1k |
| [Dec 7](../reports/en/model-comparison/2026-12-07-basalt-model-switching.md) · 0.3.0 | Basalt | Qwen4 NVFP4 | 12/12 | 64 / 21 | 6.7k / 2.4k |
| [Dec 7](../reports/en/model-comparison/2026-12-07-basalt-model-switching.md) · 0.3.0 | Basalt | Flash-Next IQ2_XS | 11/12 | 497 / 107 | 34.3k / 6.8k |
| [Dec 8](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) · 0.3.0 | Strata | Qwen4 UD-Q4_K_XL | 12/12 | 78 / 29 | 6.9k / 2.2k |
| [Dec 8](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) · 0.3.0 | Strata | Flash-Next IQ3_S | 12/12 | 267 / 80 | 14.3k / 3.5k |
| [Dec 8](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) · 0.3.0 | Basalt | Flash-Next UD-IQ3_XXS | 11/12 | 451 / 102 | 30.3k / 5.6k |
| [Dec 8](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) · 0.3.0 | Basalt | Flash-Next GSQ-RCO IQ3_S | 10/12 | 461 / 120 | 29.6k / 6.8k |

All eight configurations passed all six web runs. The differences in pass rate came from Rust. The December 7 Flash-Next Rust timing includes one 35-second model reload. The December 8 Basalt runs preloaded the models.

## What changed the results?

**The tools available to the model changed.** On Strata with the same Qwen4 weights, Rust passes went from 3/6 to 6/6 between 0.1.1 and 0.3.0. First-attempt passes rose from 1/6 to 6/6. The newer version added `run_check` along with file and dependency tools. The comparison cannot isolate any one change.

**The same weights produced different amounts of text.** The December 8 study verified 1,224 tensors after converting the Strata Flash-Next weights for Basalt. On Rust, mean output rose from 14.3k to 29.6k tokens and mean tool calls rose from 23.2 to 30.5. The model often wrote longer responses per turn. Strata reported 11.2k reasoning tokens within that 14.3k average. Basalt did not report a separate reasoning count.

**Prompt placement is one possible explanation.** Moving the reasoning instruction from the beginning to the end of the prompt on Basalt reduced mean output from 2,735 to 1,603 tokens in a replay of four requests, three times each, from one history. A locally patched build then passed four out of four repeats of a single Rust task. See [the replay and follow-up, sections 2.6–2.7](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md). The study did not repeat the full suite with the patch.

## A later trial: tool limits matter

A [December 22 study](../reports/en/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md) used six tasks from a different project on an RTX 5090, so its numbers do not belong in the table above. With the default 120 tool calls, Muse-Glimmer 30B passed 6/6 and Qwen4-35B-A3B NVFP4 passed 2/6. The four Qwen4 failures passed when redone with higher limits, using 171 to 317 tool calls. Passing acceptance did not mean the code was right: on six behavior tests added afterwards, the original implementation passed all, Muse 2 and Qwen4 3. Each cell ran once.

## Passing tests is not the same as usable

A [December 31 study](../reports/en/model-comparison/2026-12-31-muse-vs-qwen4-reviewed.md) ran 18 tasks from five private projects on an RTX 5090 with handdown 0.21.6, once per model, then had a cloud model review each diff. These tasks and this machine differ from the tables above. Muse-Glimmer 30B passed verification on 18 of 18, with 7 usable as is. Qwen4-35B-A3B NVFP4 passed 15 of 18, with 4 usable as is and 4 unfinished or unusable.

## Why a high cache hit rate can still mean a long wait

On the December 7 Rust tasks, Flash-Next had a 90–95% prompt cache hit rate but generated 34.3k tokens on average. Qwen4 had a 78–96% hit rate and generated 6.7k. Prompt reuse helps with the input side of a turn. The model still has to generate the output.

For a local comparison, hold the handdown version, verification command and machine fixed. Record model load time separately and check whether both engines expose the same [metrics](methodology.md).
