# When does delegating to a local LLM save cloud tokens?

[handdown](../README.md) lets a cloud coding agent hand implementation and testing to a local model. In a seven-task comparison, asking Claude Code to delegate cut **price-weighted cloud usage by 27.2%** and took **2.7× as long** as Claude Code working alone.

The biggest win was a multi-file Python API. Delegating it saved 67.4% of cloud usage. A TypeScript API client went the other way, using 12.0% more and taking almost twice as long.

## Which tasks benefited?

On December 18, 2026, we ran each task twice per workflow, pairing delegated and cloud-only runs close together in time. Each row totals both attempts per workflow. The time column shows **delegated / cloud-only** seconds. Both usage columns count weighted cloud tokens, including cloud review and fixes.

| Task | Delegated | Cloud only | Cloud usage | Time (s) |
| --- | ---: | ---: | ---: | ---: |
| T8 · Python API across multiple files | 107,079 | 328,228 | **67.4% less** | 280 / 124 |
| T5 · Themes and localization | 136,707 | 220,753 | 38.1% less | 131 / 91 |
| T3 · Go database migration and cache | 122,304 | 166,628 | 26.6% less | 104 / 67 |
| T6 · Metrics module | 131,896 | 172,300 | 23.4% less | 175 / 81 |
| T1 · Go route overrides | 159,235 | 177,633 | 10.4% less | 415 / 62 |
| T7 · Multithreaded Rust process supervisor | 218,870 | 203,658 | 7.5% more | 444 / 137 |
| T4 · TypeScript API client | 136,967 | 122,332 | **12.0% more** | 109 / 55 |
| **Total** | **1,013,058** | **1,391,532** | **27.2% less** | **1,658 / 617** |

**Task mix matters.** The Python API alone accounted for 58.4% of the net savings. Excluding it brings the savings across the other six tasks to 14.8%. For a first try, pick a feature that requires reading several files and already has a clear acceptance test. If the cloud agent can finish in a few turns, the handoff may cost more than it saves.

All 28 runs passed the final verification command. In one Go route run, the local model failed verification and Claude Code took over. The runner confirmed that the test files stayed unchanged. The experiment did not include an independent code review.

The table uses the integers in the [run-by-run appendix](reports/ab-experiment/2026-12-18-rerun-adjacent-ab.md). Summing those values gives 617 seconds for cloud-only runs and 23.4% savings for T6. The original summary reports 616 seconds and 23.5%, respectively.

## How we measured usage

- **Setup.** Claude Code 2.1.351 ran Sonnet 5.5. Basalt served Qwen4-35B-A3B NVFP4 on one [RTX 5060 Ti with 16 GB of VRAM](reports/hardware-profiles.md). We used a local build of handdown 0.12.1 with [longer inline diffs](https://github.com/WayneWu1017/handdown/pull/63) and [background process cleanup](https://github.com/WayneWu1017/handdown/pull/64).
- **Comparison.** Each run started in a fresh session with the same pre-change code and failing tests from a real commit. The delegated workflow included handdown and an explicit instruction to delegate, then check the result. The other workflow used Claude Code alone. A separate runner repeated the verification command after each run.
- **Accounting.** We counted cloud session messages, including subtasks, once per message ID. The [original method](reports/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) weights tokens by relative API prices. Input counts as 1, output as 5, cache reads as 0.05 and one-hour cache writes as 2. All cache writes in this comparison used the one-hour rate. Savings equal `1 − delegated usage / cloud-only usage`.

This measures cloud usage. Subscription limits, local electricity costs and the value of waiting time are outside the calculation. Two runs per task give limited evidence about any single task. We have not measured savings from automatic delegation, Codex, Antigravity or other local models.

## What the other runs tell us

| Comparison | Total savings | What changed |
| --- | ---: | --- |
| [0.11.0](reports/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) | 29.0% | Eight tasks, twice per workflow. The totals include a Rust run stopped manually. The later seven-task comparison omitted a C++ task that failed an environment check. |
| [0.11.1 rerun](reports/ab-experiment/2026-12-15-rerun-v0.11.1.md) | 33.6% | We repeated only the 16 runs that requested delegation. This figure uses the original cloud-only baseline and applies the same one-hour cache rate to both workflows. |
| [Two private projects](reports/ab-experiment/2026-12-18-pilot-private-projects.md) | 50.1% | Same 0.12.1 local build, Claude Code 2.1.352. Eleven hand-picked, generally larger tasks, once per workflow. Two tasks tested only authorization rules. |

The first report lists T8 in its summary but omits its four individual runs from the appendix. The 29.0% figure uses the published totals of 1,158,330 delegated and 1,631,829 cloud-only weighted tokens. The seven-task table above uses a separate, complete set of runs.

## How often did teams keep the local model’s code?

Separately, [20 field reports through v0.10.0](reports/field/README.md) covered **131 tasks** and roughly **43,400 lines** of local code and tests. handdown reported success on 93 tasks. Local code made it into 130 final deliveries, sometimes after substantial cloud fixes. Those projects had no cloud-only baseline, so their line counts cannot establish savings.

[Install handdown](../README.md#installation) · [All reports in Traditional Chinese](reports/README.md)
