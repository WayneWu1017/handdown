# handdown benchmarks

[Install handdown](../README.md#installation) · [How we measure results](benchmarks/methodology.md) · [Full reports](reports/en/README.md) · [中文原始報告](reports/README.md)

How much cloud work can you hand to a local model? The answer depends on what you want to save. In our seven-task comparison, delegation reduced **price-weighted cloud usage by 27.2%** but took **2.7× as long**. On one multi-file Python feature, it saved 67.4%. On a TypeScript API client, it cost 12.0% more.

## Choose a starting point

| Question | What we measured |
| --- | --- |
| [When does delegation save cloud tokens?](benchmarks/cloud-savings.md) | Four comparisons of Claude Code with and without explicit delegation. See the per-task costs, wait times and cases where Claude Code had to take over. |
| [Can I use it on my stack?](benchmarks/real-world.md) | 20 field reports covering 131 tasks, from Rust services to Vue interfaces and Flutter apps. 130 deliveries retained some local code, sometimes after substantial fixes. |
| [Which model should I try?](benchmarks/model-comparison.md) | Three scripted studies. On Strata with handdown 0.3.0, both models passed 12/12 runs. Qwen4-35B averaged 78 seconds on Rust tasks versus 267 seconds for Flash-Next. |
| [What ran on a 16 GB or 32 GB GPU?](benchmarks/hardware.md) | Two Windows machines, their host RAM, exact model configurations and engine settings. |
| [What can go wrong?](benchmarks/failure-analysis.md) | Examples of hangs, exhausted tool budgets and passing tests that missed defects. Each case includes a practical check. |
| [How should I read the numbers?](benchmarks/methodology.md) | Definitions, denominators, missing data and links to four downloadable JSON files. |

## Pick the right evidence

Only the **cloud comparisons** include a cloud-only baseline. The **field reports** follow real work through review and delivery. The **model studies** call the local model directly through handdown, without a cloud agent. Combining their pass rates or treating lines written locally as tokens saved would mix different measurements.

The reports cover builds tested through December 18, 2026. Older reports use the project's previous name, `llm-bridge`. The full English reports include the version, hardware and test conditions. Each links to its Traditional Chinese original.
