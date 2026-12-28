# When does delegating to a local LLM save cloud tokens?

[All benchmarks](../benchmarks.md) · [Methodology](methodology.md) · [Run data](data/ab-experiments.json)

[handdown](../../README.md) lets a cloud coding agent hand implementation and testing to a local model. In a seven-task comparison, asking Claude Code to delegate cut **price-weighted cloud usage by 27.2%** and took **2.7× as long** as Claude Code working alone.

## Working from an implementation plan

On December 28, 2026, both workflows started from the same implementation plan. Delegating saved **75.0%** of price-weighted cloud usage with Sonnet 5.5, **27.9%** with Sonnet 5.6 at low effort and **24.8%** at default effort, and took 2.1× to 3.1× as long. The local model was Qwen4-35B-A3B NVFP4 on an RTX 5090 with raised limits; three large tasks from one project ran twice each. Hidden behaviour tests on two of the tasks gave the same results in both workflows, but a wider check later found a functional defect in 3 of 6 delegated runs with Sonnet 5.5 (none cloud only, none with Sonnet 5.6): its larger saving includes review it did not do. [Details](../reports/en/plan-flow/2026-12-28-plan-flow.md).

The biggest win was a multi-file Python API. Delegating it saved 67.4% of cloud usage. A TypeScript API client went the other way, using 12.0% more and taking almost twice as long.

## The cloud model matters

In the latest runs, the same 11 private-project tasks, handdown build and local model saved **45.5%** of price-weighted cloud usage with Claude Sonnet 5.5 and **7.0%** with Sonnet 5.6, which read much more and rewrote more of the local work. Delegating took 2.7× and 3.0× as long. Nobody measured whether the extra review produced better code. [Details](../reports/en/ab-experiment/2026-12-28-private-projects-sonnet-5-5.md).

**The larger saving cost quality.** All runs passed their tests, but the delegated Sonnet 5.5 run had defects on four tasks that the cloud-only run of the same batch did not, such as a missing transaction and a soft-deleted row that is not revived. Most of what Sonnet 5.6 rewrote fixed real defects. This comes from reading the code, not running it ([details](../reports/en/ab-experiment/2026-12-28-private-projects-sonnet-5-5.md#4-quality-check-after-the-run)).

Since 0.21.4 the delegation guidance asks the cloud agent to review data changes before reporting. A rerun of the delegated arm saved **40.8%** (5.5) and **0.8%** (5.6) against the same cloud-only results, and most of the defects found on 5.5 were gone; one query still did not exclude deleted rows.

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

The table uses the integers in the [run-by-run appendix](../reports/en/ab-experiment/2026-12-18-rerun-adjacent-ab.md). Summing those values gives 617 seconds for cloud-only runs and 23.4% savings for T6. The original summary reports 616 seconds and 23.5%, respectively.

## How we measured usage

- **Setup.** Claude Code 2.1.351 ran Sonnet 5.5. Basalt served Qwen4-35B-A3B NVFP4 on one [RTX 5060 Ti with 16 GB of VRAM](../reports/en/hardware-profiles.md). We used a local build of handdown 0.12.1 with [longer inline diffs](https://github.com/WayneWu1017/handdown/pull/63) and [background process cleanup](https://github.com/WayneWu1017/handdown/pull/64).
- **Comparison.** Each run started in a fresh session with the same pre-change code and failing tests from a real commit. The delegated workflow included handdown and an explicit instruction to delegate, then check the result. The other workflow used Claude Code alone. A separate runner repeated the verification command after each run.
- **Accounting.** We counted cloud session messages, including subtasks, once per message ID. The [original method](../reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) weights tokens by relative API prices. Input counts as 1, output as 5, cache reads as 0.05 and one-hour cache writes as 2. All cache writes in this comparison used the one-hour rate. Savings equal `1 − delegated usage / cloud-only usage`.

This measures cloud usage. Subscription limits, local electricity costs and the value of waiting time are outside the calculation. Two runs per task give limited evidence about any single task. We have not measured savings from automatic delegation, Codex, Antigravity or other local models.

## Six comparisons at a glance

| Comparison | Total savings | What changed |
| --- | ---: | --- |
| [0.11.0](../reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) | 29.0% | Eight tasks, twice per workflow. The totals include a Rust run stopped manually. The later seven-task comparison omitted a C++ task that failed an environment check. |
| [0.11.1 rerun](../reports/en/ab-experiment/2026-12-15-rerun-v0.11.1.md) | 33.6% | We repeated only the 16 runs that requested delegation. This figure uses the original cloud-only baseline and applies the same one-hour cache rate to both workflows. |
| [0.12.1 local build](../reports/en/ab-experiment/2026-12-18-rerun-adjacent-ab.md) | 27.2% | Seven tasks, twice per workflow. We reran both workflows and kept each pair close together in time. |
| [Two private projects](../reports/en/ab-experiment/2026-12-18-pilot-private-projects.md) | 50.1% | Same 0.12.1 local build, Claude Code 2.1.352. Eleven hand-picked, generally larger tasks, once per workflow. Two tasks tested only authorization rules. |
| [Same 11 tasks, Sonnet 5.6](../reports/en/ab-experiment/2026-12-27-private-projects-sonnet-5-6.md) | 7.0% | handdown 0.21.2, Claude Code 2.1.358. The cloud agent changed code itself on 10 of 11 tasks. |
| [Same 11 tasks, Sonnet 5.5](../reports/en/ab-experiment/2026-12-28-private-projects-sonnet-5-5.md) | 45.5% | handdown 0.21.2, Claude Code 2.1.358, a day later. The cloud agent changed code on 6 of 11 tasks. |

The first report lists T8 in its summary but omits its four individual runs from the appendix. The 29.0% figure uses the published totals of 1,158,330 delegated and 1,631,829 cloud-only weighted tokens. The seven-task table above uses a separate, complete set of runs.

### Did the same tasks save tokens each time?

Positive values mean lower cloud usage with delegation. These are the published per-task percentages for the first two comparisons and the appendix calculations above for the third.

| Task | 0.11.0 | 0.11.1 rerun | Paired rerun |
| --- | ---: | ---: | ---: |
| T1 · Go overrides | 11.5% | 31.8% | 10.4% |
| T2 · C++ motion control | 41.6% | 28.9% | Excluded |
| T3 · Go migration and cache | 36.8% | 17.6% | 26.6% |
| T4 · TypeScript API client | −33.1% | −5.6% | −12.0% |
| T5 · Themes and localization | 50.4% | 17.8% | 38.1% |
| T6 · Metrics | 26.9% | 39.0% | 23.4% |
| T7 · Rust process supervisor | −2.0% | 30.5% | −7.5% |
| T8 · Python API | 64.0% | 67.8% | 67.4% |

The Python API saved usage in every comparison. The TypeScript client cost more every time. The Rust supervisor changed direction twice. With two attempts per workflow and a shared baseline for the first two columns, small differences give little evidence about version improvements.

The December 18 recap lists −29.9% for the first T7 comparison. The [original appendix](../reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md) gives 287,108 delegated tokens and 281,431 cloud-only tokens across two attempts each. Those totals yield **−2.0%**, which agrees with both December 15 reports.

### What changed on larger projects?

The [private pilot](../reports/en/ab-experiment/2026-12-18-pilot-private-projects.md) used the same local build with Claude Code 2.1.352. Total time was about 2.3× the cloud-only time. All 22 runs passed the final checks. The median saving across tasks was 38.0%, below the 50.1% saving by total usage. The largest API task had an unusually expensive cloud-only run.

| Pilot task | Cloud usage | Time in seconds (delegated / cloud only) |
| --- | ---: | ---: |
| W1 · Settings and read-only API | 85.3% less | 295 / 210 |
| W2 · Two file parsers and an API | 69.3% less | 158 / 86 |
| W3 · Import field handling | 68.5% less | 324 / 104 |
| W4 · Conditional writes in a background service | 56.1% less | 219 / 79 |
| W5 · Preserve parser markers | 38.3% less | 76 / 52 |
| W6 · Batch settings API | 38.0% less | 154 / 65 |
| W7 · Work-claim condition | 32.2% less | 113 / 36 |
| W8 · Statistics API and authorization | 24.8% less | 112 / 45 |
| W9 · Frontend logic and components | 22.7% less | 160 / 51 |
| W10 · Three queries and authorization | 20.7% less | 61 / 45 |
| W11 · Refactor processing and writes | 28.7% more | 215 / 54 |

W8 and W10 only exercised authorization. W11 needed cloud repairs after local verification failed, taking 14 cloud turns versus 7 in the cloud-only run. These selected tasks all had tests before implementation. For projects with less coverage, see [what slipped through verification](failure-analysis.md).

[Install handdown](../../README.md#installation) · [All reports](../reports/en/README.md)

## Three-way trial: two local models

A [December 23 experiment](../reports/en/ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md) ran 13 tasks cloud only, delegated to Muse-Glimmer 30B and delegated to Qwen4-35B-A3B NVFP4 (60 runs, RTX 5090, raised local limits). Its design differs, so it is not part of the figures above. Totals: delegating used 65.0% (Muse) and 66.5% (Qwen4) less cloud usage, over 80% less on the six large tasks, at about two to three times the wall time. All runs passed acceptance, but hidden behavior tests on two large tasks found bugs in all three arms. A [follow-up](../reports/en/ab-experiment/2026-12-23-mistral-5-nano.md) added Mistral 5 Nano against the same cloud-only runs: 66.0% less cloud usage, 19 of 20 runs passing (the failure was a known flaky test), and the longest wall time.
