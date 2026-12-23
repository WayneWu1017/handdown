# How to read and reuse the benchmarks

[Benchmarks](../benchmarks.md) · [Full reports](../reports/en/README.md)

## Three different units of evidence

| Study | Unit | What stays fixed | What you can conclude |
| --- | --- | --- | --- |
| [Cloud comparisons](cloud-savings.md) | A fresh cloud session on one task | Starting code, failing tests, cloud model and verification within a comparison | How much cloud usage and time changed when we explicitly requested delegation |
| [Field work](real-world.md) | One task as grouped by the report author, sometimes with several continuations | No common control across projects | Which changes survived review and what required repairs |
| [Model studies](model-comparison.md) | One scripted call to the local workflow | Six tasks, two attempts per task per configuration | How often a configuration passed and how much local work it took |

For the cloud comparisons, the experiment runner checked the final result independently by running the same command again. That can catch a false report of success. It cannot detect behavior missing from the test suite. The task repositories include private projects and the original experiment driver is unpublished. The public data lets you recompute summaries without access to those projects.

## Definitions

- **Weighted cloud tokens.** Count each Claude Code message ID once, including subtasks. Multiply ordinary input by 1, output by 5, short cache writes by 1.25, one-hour cache writes by 2 and cache reads by 0.05. The published 0.11.1 rerun normalizes all writes to the one-hour rate. Its appendix also shows the original unadjusted pricing. Use the corrected column.
- **Total savings.** Divide the difference between cloud-only and delegated usage by cloud-only usage. For the paired comparison, `(1,391,532 − 1,013,058) / 1,391,532 = 27.2%`. An expensive task contributes more to this ratio. The median of task percentages gives each task equal weight. Neither measure directly predicts a subscription limit.
- **Wall time.** Sum the recorded seconds for each workflow and compare the totals. This includes waiting, even when the user could do something else. Integer seconds in an appendix may differ slightly from a published total.
- **Native success.** The task ended with handdown status `success`. A later review may still require changes. A model study also distinguishes the first verification attempt from the final outcome after retries.
- **Collaborative success.** The final verified delivery retained some local code, including work repaired by the cloud agent. The 127 native successes and 180 deliveries with local code describe overlapping outcomes for the same 182 field tasks. Do not add them.
- **Retention.** Later reports estimate how many locally added lines survived into delivery. Earlier reports used different rules. Retention says little about correctness or the cost of writing instructions and reviewing code.
- **Prompt cache hit rate.** The share of prompt tokens served from cache. It describes local input reuse. Output tokens include reasoning where the server counts it, even when no separate reasoning count is available.

## Download the data

Each `source` path is relative to the repository root and points to the original Traditional Chinese report. Its English translation uses the same filename under `docs/reports/en/`. Each experiment or batch is counted once. A batch or experiment supplies the source for its nested records. Missing measurements stay absent or `null`. Figures in the model tables are rounded means from the reports.

| JSON | Contents and caveats |
| --- | --- |
| [ab-experiments.json](data/ab-experiments.json) | A means delegation requested, B means cloud only. Use `baseline_id` for the reused baseline. The initial appendix lacks four T8 rows, so use the published group totals instead of summing that partial list. |
| [field-tests.json](data/field-tests.json) | One row per linked field report. `passed` counts native successes. Dates can be missing or span multiple days. The engine list preserves a mid-batch switch. |
| [model-comparisons.json](data/model-comparisons.json) | Eight configurations from three studies. The December 8 comparison table supplies the combined metrics. Each row links to the original study. The separate single-task patch trial stays outside these totals. |
| [hardware.json](data/hardware.json) | Join `machine` to a machine ID and each field `models` entry or comparison `model` to a profile ID. The engine listed in the field batch takes precedence over a profile’s reference engine. The context ceiling records the configured limit. Actual peak usage varies by task. |

## Maintain the snapshot

Run these commands from the repository root with Python 3.10 or newer. The exporter rebuilds the field and cloud JSON from the original Markdown. The model and hardware JSON are curated from [the comparison matrix](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) and [hardware profiles](../reports/en/hardware-profiles.md).

```sh
python scripts/export_benchmarks.py
python scripts/export_benchmarks.py --check
python -m unittest discover -s scripts
```

Register new cloud studies in `AB_REPORTS` in `scripts/export_benchmarks.py`. When adding a study, preserve the source path and build, identify any shared baseline and keep supplementary runs separate. Review changes to both the tables and the JSON before publishing. No model or cloud account is needed to check these files.
