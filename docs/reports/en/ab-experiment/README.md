# Delegation vs. cloud only

**English** | [繁體中文](../../ab-experiment/README.md)

[All reports](../README.md) · [Hardware profiles](../hardware-profiles.md) · [Cloud usage and time](../../../benchmarks/cloud-savings.md)

How much cloud usage changes when a coding agent delegates part of a task depends on the work and the cost of reviewing it. Each report below includes the task set, verification method, limitations and available run records. The first appendix omits the four T8 rows, so its overall savings use the published group totals.

We reconstructed tasks from real commits. Both workflows started from the parent revision with the target commit’s tests added and failing. We asked the agent to delegate in arm A and to work alone in arm B. We kept the other conditions the same and measured usage from Claude Code sessions. The harness is private. Each report describes how to reconstruct the experiment.

[Field reports](../field/README.md) have no control group. [Local model comparisons](../model-comparison/README.md) have no cloud agent. Neither provides a baseline for these experiments.

## Experiments

The first percentage is the median saving across tasks. The second uses total price-weighted cloud usage. These experiments share some tasks or controls, so their results are listed separately.

| Date and report | Local model | Tasks × attempts × arms | Median / total savings | Findings |
| --- | --- | --- | --- | --- |
| [2026-12-15 · Initial comparison](2026-12-15-delegation-vs-cloud-only.md) | `Qwen4-35B-A3B NVFP4` on `win-5060ti`, `basalt` | 8 × 2 × 2 = 32 | 31.8% / 29.0% | Large tasks saved 27%–64%. Small and simpler medium tasks sometimes cost more. A deadlock in the multithreaded Rust task left it with a 50% pass rate in the delegated arm. |
| [2026-12-15 · Delegation rerun](2026-12-15-rerun-v0.11.1.md) | Same setup | A only, 8 × 2 = 16, with the original B runs | 29.7% / 33.6% | With `0.11.1`, polling stopped and T7 passed twice. The verification timeout never fired. Changes by task ranged from −32% to +66%, with no clear reduction attributable to the fixes. The 2026-12-16 correction replaced a cheaper cache rate. |
| [2026-12-18 · Paired rerun](2026-12-18-rerun-adjacent-ab.md) | Same setup | 7 × 2 × 2 = 28, adjacent A/B runs, T2 omitted | 23.5% / 27.2% | All 28 runs passed without hanging on `0.12.1` plus two unmerged changes. The same seven tasks showed no clear shift across trials. #63 reduced `git diff` calls without a measurable usage saving. |
| [2026-12-18 · Private project pilot](2026-12-18-pilot-private-projects.md) | Same setup | 11 × 1 × 2 = 22, two private C# / TypeScript projects | 38.0% / 50.1% | All runs passed without hanging. Large tasks saved over 50%. One task cost more with delegation. Each workflow ran just once per task, limiting comparison with the earlier trials. |
| [2026-12-23 three arms](2026-12-23-cloud-vs-muse-vs-qwen4.md) | `Muse-Glimmer-1.5-30B NVFP4`, `Qwen4-35B-A3B NVFP4` (`win-5090`, `basalt`) | `13` tasks, `60` runs (large tasks once per arm) | Totals: Muse `65.0%`, Qwen4 `66.5%` | All arms passed acceptance; large tasks saved over `80%` at about `2`–`3` times the time; hidden behavior tests found bugs in all three arms |
| [2026-12-23 Mistral follow-up](2026-12-23-mistral-5-nano.md) | `Mistral-5-Nano-Preview MXFP4` (`win-5090`, `basalt`) | `13` tasks, `20` runs (cloud-only runs reused from the three arms) | Total: `66.0%` | `19/20` passed acceptance (the failure is a known flaky test); savings close to the other two models, longest wall time; a different batch with a newer handdown |
| [2026-12-27 · Private projects, Sonnet 5.6](2026-12-27-private-projects-sonnet-5-6.md) | `Qwen4-35B-A3B NVFP4` on `win-5060ti`, `basalt` | 11 × 1 × 2 = 22 | 4.9% / 7.0% | All passed. handdown `0.21.2`, Sonnet 5.6; delegating was cheaper on 7 tasks and the cloud agent changed code on 10. Almost no saving on the same tasks; see the December 28 report for the analysis. |
| [2026-12-28 · Private projects, Sonnet 5.5](2026-12-28-private-projects-sonnet-5-5.md) | `Qwen4-35B-A3B NVFP4` on `win-5060ti`, `basalt` | 11 × 1 × 2 = 22 | 40.7% / 45.5% | All passed. handdown `0.21.2`, Sonnet 5.5; delegating was cheaper on 9 tasks and the cloud agent changed code on 6. Savings close to the same 11 tasks on December 18. |
