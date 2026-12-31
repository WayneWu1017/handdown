# Model comparison: Muse and Qwen4 on 18 tasks, with the code reviewed after verification (controlled test)

**English** | [繁體中文](../../model-comparison/2026-12-31-muse-vs-qwen4-reviewed.md)

> Back to [model comparisons](README.md) | [reports](../README.md) | [hardware profiles](../hardware-profiles.md)

This is a controlled A/B comparison, not a field report (see [field reports](../field/README.md)). Numbers from the two cannot be combined.

- **Test dates**: 2026-12-30 (runs), 2026-12-31 (review)
- **handdown version**: 0.21.6
- **Inference machine**: `win-5090`
- **Engine**: `basalt` (version not recorded)
- **Cloud**: no cloud agent during the runs, a script called `delegate_task`; a cloud model reviewed the diffs afterwards
- **Models compared**:

| Short name | Code | Name | Parameters |
| --- | --- | --- | --- |
| Muse | `muse-glimmer-nvfp4` | `Muse-Glimmer-1.5-30B NVFP4` | 30B |
| Qwen4 | `qwen4-nvfp4` | `Qwen4-35B-A3B NVFP4` | 35B (A3B) |

## Summary

- Muse passed verification on all 18 tasks, but only 7 were usable as is after review.
- Qwen4 passed 15 and had 4 usable as is; another 4 were unfinished or unusable.
- Work that passed verification still contained defects that fail at run time or are security problems.

## 1. Method

The tasks come from real commits in five private projects, not named here. Each starts from the commit's parent plus its test files. The model **could see the tests** and worked until the verification command passed. Beforehand each start state failed and the original solution passed (one task whose original solution failed was left out). Settings were `reasoning: medium` and the default tool call limit, one run per task and model, with the two models taking turns to go first. After each run the test files were restored and verification was run again; no run had changed them.

The review asked whether anything had to change before shipping: as is, needs a fix, unfinished, or unusable. The reviewer was Claude Sonnet 5.6, reading each diff against the original solution and the surrounding code.

## 2. Tasks

| Task | Stack | What it asks | Size |
| --- | --- | --- | --- |
| T1 | Go | HTTP API accepting a per-request model override | small |
| T2 | Go / SQL | Database migration and types for a cache | medium |
| T3 | TypeScript | New endpoint calls and types in an API client | medium |
| T4 | TypeScript | Theme setting and translated strings | medium |
| T5 | TypeScript | Metric list and formatting logic | large |
| T6 | Rust | Child process supervisor (start, stop, log rotation) | large |
| T7 | Python | Two-stage endpoints and user-defined models in an AI service | large |
| T8 | C# | Write rules for a setting | medium |
| T9 | C# | A new node type in an import parser | small |
| T10 | C# | Creating linked nodes during import | medium |
| T11 | C# | Read API for layout data | large |
| T12 | C# | Edit and validation API for a grid layout | large |
| T13 | C# | Scheduler: one task for each child of a parent record | medium |
| T14 | C# | Scheduler: conditions for claiming pending records | small |
| T15 | C# | Scheduler: state handling on a terminal failure | medium |
| T16 | TypeScript / Vue | Scanner input on a form screen | medium |
| T17 | C# | Dashboard summary queries | medium |
| T18 | C# | Three read-only query endpoints | medium |

## 3. Results

| Metric (18 tasks each, 1 run) | Muse | Qwen4 |
| --- | ---: | ---: |
| Passed verification | 18/18 | 15/18 |
| Passed on the first verify | 18/18 | 13/18 |
| Usable as is after review | 7/18 | 4/18 |
| Needs a fix | 11 | 10 |
| Unfinished | 0 | 2 |
| Unusable | 0 | 2 |
| Total time (min) | 29.7 | 68.4 |
| Median time per task (s) | 88.0 | 66.5 |
| Mean tool calls | 44.3 | 58.5 |
| Mean output tokens (k) | 16.7 | 16.8 |
| Prompt cache hit | 92–98% | 91–99% |

Times include a model swap in about half of the runs. 47 minutes of Qwen4's total came from T6 alone.

| Task size | Muse as is | Qwen4 as is |
| --- | ---: | ---: |
| small | 3/3 | 1/3 |
| medium | 3/10 | 3/10 |
| large | 1/5 | 0/5 |

### What had to change

| Task | Muse | Qwen4 |
| --- | --- | --- |
| T2 | No removal of duplicate rows before the unique index | Same as Muse; also unrequested options and missed full-width spaces |
| T5 | — | Missed a kind of item, invented a conversion, defaults disagree with the backend |
| T6 | Hangs forever if a grandchild keeps the output pipe | Does not compile, has an endless loop, stops watching after start-up |
| T7 | Sends the server's own model key to a user-supplied URL | Missing import; a request type lacks a field |
| T8 | Dropped an existing check while rewriting the rules | Skipped an existing check; restored rows get 0 instead of NULL |
| T9 | — | API does not return a required field |
| T10 | Unhandled exception on duplicate names; creates a node twice | Did not pass verification; the approach has to be rewritten |
| T11 | Response lacks coordinates and other fields; a detail endpoint is missing | Drops part of the geometry |
| T12 | A length check is missing; incomplete save response | Rejects a valid value, skips validation, does not record the writer |
| T13 | Removed the parent's status check | — |
| T14 | — | Misread the premise, stopped to ask, left conditions out |
| T15 | Not wrapped in one transaction as required | Same as Muse, and commits in the wrong order |
| T16 | Focusing the field detaches the scanner; state is not persisted | Changed helpers only; the screen is not wired up |
| T17 | — | A service is not registered, so the controller cannot be built; wrong threshold and sort order |
| T18 | None of the three queries can be translated to SQL | Aggregates include rows with zero quantity |

### Reruns of the three failed tasks

The three tasks Qwen4 did not pass in the first round were run twice more with each model. The table counts passes including the first round (verification only, not reviewed).

| Task | Muse | Qwen4 |
| --- | ---: | ---: |
| T6 | 2/3 | 0/3 |
| T10 | 3/3 | 2/3 |
| T14 | 3/3 | 2/3 |

## 4. Observations

- The models differ by 3 tasks in passes and by 3 tasks in results usable as is, and both are usable as is on fewer than half.
- Defects sit where tests do not look: existing checks, transactions, response fields, service registration, and whether a query runs on a real database.
- Muse had no unfinished or unusable runs. Qwen4 had 4.
- T6 is the only task where reruns still separated the two clearly.

## 5. Limitations

- One run per task and model, so this shows a direction only.
- The review was not blind to the model. The main reviewer graded 2 of the 18 tasks and a separate agent with its own context graded the rest; its verdicts were not all rechecked (only the three most serious defects were spot-checked).
- Nothing ran against a real database; SQL translation was checked with a simplified entity model. Some verdicts sit between "needs a fix" and "as is".
- Some task descriptions had gaps, for example T2 asked to follow a document that lacked those fields. These do not count against the model.
- The models could see the tests. No cloud agent answered questions or asked them to continue, so real delegation might fix some defects after review.
- The models differ in size and architecture. The December 22 comparison used another version and other settings, so its numbers are not directly comparable.

## 6. Model database

These records are in the public model database (`data/models/submissions/2026-12-31-muse-qwen4-bench.json`). Only the first round is included. The Qwen4 run that stopped to ask a question is left out by the export rules, so the database holds 17 Qwen4 tasks and 18 Muse tasks. These are benchmark tasks, not day-to-day work.

## Appendix: every run

| Task | Model | Outcome | Seconds | Turns | Calls | Verifies | Output tokens | Reasoning | Cache | Grade |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| T1 | Muse | passed | 65 | 23 | 29 | 1/3 | 11676 | 6.6k | 95% | as is |
| T1 | Qwen4 | passed | 38 | 15 | 18 | 1/3 | 10349 | 6.8k | 91% | as is |
| T2 | Muse | passed | 30 | 15 | 24 | 1/3 | 5024 | 1.8k | 92% | needs a fix |
| T2 | Qwen4 | passed | 11 | 18 | 26 | 1/3 | 3452 | 222 | 95% | needs a fix |
| T3 | Muse | passed | 37 | 16 | 26 | 1/3 | 8891 | 4.8k | 93% | as is |
| T3 | Qwen4 | passed | 31 | 14 | 18 | 1/3 | 3261 | 220 | 92% | as is |
| T4 | Muse | passed | 126 | 24 | 37 | 1/3 | 17060 | 10.4k | 94% | as is |
| T4 | Qwen4 | passed | 67 | 21 | 32 | 1/3 | 7355 | 2.1k | 95% | as is |
| T5 | Muse | passed | 33 | 17 | 26 | 1/3 | 9434 | 3.7k | 93% | as is |
| T5 | Qwen4 | passed | 33 | 24 | 29 | 1/3 | 10522 | 4.5k | 95% | needs a fix |
| T6 | Muse | passed | 108 | 26 | 38 | 1/3 | 17933 | 10.0k | 95% | needs a fix |
| T6 | Qwen4 | failed | 2799 | 117 | 144 | 3/3 | 46260 | 4.8k | 99% | unusable |
| T7 | Muse | passed | 63 | 23 | 39 | 1/3 | 15653 | 7.0k | 95% | needs a fix |
| T7 | Qwen4 | passed | 35 | 35 | 47 | 1/3 | 11057 | 1.8k | 97% | needs a fix |
| T8 | Muse | passed | 174 | 33 | 49 | 1/3 | 28762 | 20.2k | 96% | needs a fix |
| T8 | Qwen4 | passed | 104 | 39 | 48 | 1/3 | 17783 | 4.4k | 96% | needs a fix |
| T9 | Muse | passed | 58 | 21 | 33 | 1/3 | 6338 | 2.5k | 94% | as is |
| T9 | Qwen4 | passed | 40 | 19 | 26 | 1/3 | 2896 | 538 | 93% | needs a fix |
| T10 | Muse | passed | 140 | 48 | 58 | 1/3 | 25208 | 11.0k | 98% | needs a fix |
| T10 | Qwen4 | failed | 236 | 88 | 115 | 3/3 | 37722 | 12.1k | 98% | unusable |
| T11 | Muse | passed | 188 | 40 | 63 | 1/3 | 29863 | 18.8k | 97% | needs a fix |
| T11 | Qwen4 | passed | 77 | 48 | 66 | 1/3 | 17663 | 3.7k | 97% | needs a fix |
| T12 | Muse | passed | 180 | 53 | 95 | 1/3 | 25720 | 8.4k | 98% | needs a fix |
| T12 | Qwen4 | passed | 215 | 112 | 139 | 3/3 | 43929 | 5.1k | 99% | needs a fix |
| T13 | Muse | passed | 150 | 44 | 63 | 1/3 | 22858 | 12.7k | 97% | needs a fix |
| T13 | Qwen4 | passed | 74 | 51 | 66 | 1/3 | 17575 | 4.7k | 97% | as is |
| T14 | Muse | passed | 68 | 25 | 36 | 1/3 | 11950 | 6.1k | 95% | as is |
| T14 | Qwen4 | needs_input | 88 | 44 | 58 | 1/3 | 11975 | 4.0k | 97% | unfinished |
| T15 | Muse | passed | 113 | 35 | 52 | 1/3 | 19805 | 11.6k | 97% | needs a fix |
| T15 | Qwen4 | passed | 103 | 65 | 78 | 1/3 | 26614 | 9.9k | 98% | needs a fix |
| T16 | Muse | passed | 131 | 50 | 63 | 1/3 | 25545 | 15.0k | 98% | needs a fix |
| T16 | Qwen4 | passed | 63 | 51 | 62 | 3/3 | 20814 | 11.2k | 98% | unfinished |
| T17 | Muse | passed | 64 | 23 | 37 | 1/3 | 9501 | 3.8k | 94% | as is |
| T17 | Qwen4 | passed | 66 | 44 | 56 | 1/3 | 10492 | 1.3k | 97% | needs a fix |
| T18 | Muse | passed | 56 | 19 | 30 | 1/3 | 8940 | 5.1k | 93% | needs a fix |
| T18 | Qwen4 | passed | 23 | 18 | 25 | 1/3 | 3281 | 97 | 94% | needs a fix |
