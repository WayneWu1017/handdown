# Delegation on private projects, 11 tasks × 1 run per arm

**English** | [繁體中文](../../ab-experiment/2026-12-18-pilot-private-projects.md)

> [Cloud comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

The previous reports all used my own small projects. This one applies the same method to **two private projects**, to see whether delegation is still worth it on larger codebases. Tasks are described only with W1–W11 identifiers and the technical category, without project, feature, or file names.

**Results.** All `22` runs passed (`11` tasks, each run once per arm). No run hung or changed the tests. Total price-weighted usage fell by **`50.1%`**. The median saving per task was **`38.0%`**. The tasks were larger than in earlier trials, averaging `158,988` weighted tokens per cloud-only run against about `99,000` previously. Each condition had just `1` attempt, with estimated per-task uncertainty exceeding `±30%`. Larger tasks tended to save more in this sample, and `1` task cost more with delegation. Direct comparisons with the earlier trials are limited.

- **Date and version**: `2026-12-18`; `handdown 0.12.1 (e549065)` plus two changes not yet merged at the time ("the final report carries up to `600` lines of diff" and "stop leftover processes when the command ends"), built locally after merging.
- **Other conditions**: same as the previous reports (weighting formula, verification process, arm A instruction; for the method, see [the first report §1](2026-12-15-delegation-vs-cloud-only.md#1-method)), local `Qwen4-35B-A3B NVFP4`/`basalt`, `claude-sonnet-5-5`, Claude Code `2.1.352`. A and B ran adjacently, about `45` minutes, all valid.

## 1. How the tasks were chosen

From each project's git history I picked features whose "same commit adds both the tests and the implementation," with implementations of about `40` to `900` lines; the starting point is the commit's parent plus the tests, all tests red, and each task was first confirmed to "turn green when the real solution is put in." The tests need no external services; integration tests requiring a real database were not used, so the acceptance for W8 and W10 only covers the authorization rules. The tasks are my selection, not a random sample, and are not representative of "work without tests."

## 2. Results

### Per task (A is delegation, B is cloud-only)

| Task | A weighted usage | B weighted usage | Net saving | A / B wall clock (seconds) |
| --- | ---: | ---: | ---: | ---: |
| W1 Backend API: add a settings group and read-only queries (large, implementation about 900 lines) | 58,127 | 394,490 | **85.3%** | 295 / 210 |
| W2 Backend: parsers for two file formats plus a read-only API (large, implementation about 670 lines) | 50,432 | 164,478 | **69.3%** | 158 / 86 |
| W3 Backend: handle one more field in the import flow (medium, implementation about 175 lines) | 74,686 | 237,367 | **68.5%** | 324 / 104 |
| W4 Background service: state transitions and conditional writes (medium, implementation about 185 lines) | 72,248 | 164,623 | **56.1%** | 219 / 79 |
| W5 Backend: preserve a few more tokens in the parser (small, implementation about 40 lines) | 59,383 | 96,229 | 38.3% | 76 / 52 |
| W6 Backend: API and rules for batch settings (medium, implementation about 240 lines) | 93,077 | 150,063 | 38.0% | 154 / 65 |
| W7 Background service: adjust the claiming condition (small, implementation about 50 lines) | 60,025 | 88,551 | 32.2% | 113 / 36 |
| W8 Backend: statistics API and authorization rules (medium, implementation about 280 lines) | 86,599 | 115,233 | 24.8% | 112 / 45 |
| W9 Frontend: pure logic plus component adjustments (medium, implementation about 370 lines) | 94,198 | 121,918 | 22.7% | 160 / 51 |
| W10 Backend: three queries and authorization rules (medium, implementation about 210 lines) | 85,673 | 107,986 | 20.7% | 61 / 45 |
| W11 Background service: refactor the processing flow and the write interface (medium, implementation about 150 lines) | 138,881 | 107,932 | -28.7% | 215 / 54 |

### Totals

| | Arm A | Arm B |
| --- | ---: | ---: |
| Average weighted usage per cell | 79,394 | 158,988 |
| Pass rate | `11/11` | `11/11` |
| Total output tokens | `36,615` | `104,916` |
| Total reported amount by `claude` (API prices) | about US$`1.75` | about US$`3.50` |
| Total wall clock (seconds) | `1,889` | `827` |

- **Aggregate net saving `50.1%`, per-task median `38.0%`.** Net saving over half came on W1 and W2 (large) and W3 and W4 (medium); cloud-only has to read a lot of code before it can start, while after delegation the cloud only reads the report.
- **W11 is the only negative one (`-28.7%`):** the local model's final verification failed (`verify_failed`), the cloud took over, and this cell used `14` rounds while cloud-only used only `7`. This is the typical cost of "the cloud has to pick up the pieces when the local model can't write it."
- **Arm A wall clock is about `2.3` times arm B's.** What is saved is cloud usage, not time.
- "Pass" only means the verification command went green; **no one has read the quality of the code the local model wrote**; no test files were modified (`0` out of `22` cells).

### Stability observations

The tests in these tasks do not start external processes, and **no leftover processes appeared** (the "stopped leftover processes" note never appeared once), so this cannot prove that change useful — only that it did not slow these tasks down. I was worried the `dotnet` build server would grab the output pipe and hang the command; in practice, it did not. The effect of stopping these long-running processes on the next build's speed was not measured.

## 3. Limitations

All the limitations of the first report §5 apply, plus:

- **Only `1` run per task, no statistical tests.** The same-task rerun spread measured in the earlier reports is `−32%` to `+66%`, so the single-task numbers here are likewise only descriptions.
- **The tasks are my selection** (see §1), and they cover only two projects and two languages; they do not represent the general case.
- **W8 and W10 have weaker acceptance** (only the authorization-rule tests), so "pass" on these two means less than on the others.
- No one reviewed the code the local model wrote; nor was the code the cloud wrote in the arm B style compared for quality against anything.
- The build is a local pre-merge build, not a release file.

## 4. Recommendations

Judgment, not measured fact.

1. **On larger, real codebases, "features with clear tests" remain good delegation targets**: the direction of the net saving is consistent with the previous reports, and large tasks save more (W1–W4 all exceed `50%`).
2. **Don't treat this number as an expectation.** The tasks were selected, and each had `1` attempt per arm. For context, use the roughly `27%` from the earlier adjacent rerun of `7` tasks. This one only shows that "the direction didn't change after switching projects."
3. **For a sturdier number:** at least `2` runs per task, and add work "without ready-made tests," which is currently not measured at all.

## Appendix of individual runs

Weighted usage (cache writes all at the 1-hour tier).

| Task | Arm | Weighted usage | Verification | Delegations | Local status | Cloud rounds | Wall time (s) |
| --- | --- | ---: | --- | ---: | --- | ---: | ---: |
| W1 | A | 58,127 | Pass | 1 | `success` | 7 | 295 |
| W1 | B | 394,490 | Pass | — | — | 20 | 210 |
| W2 | A | 50,432 | Pass | 1 | `success` | 7 | 158 |
| W2 | B | 164,478 | Pass | — | — | 9 | 86 |
| W3 | A | 74,686 | Pass | 1 | `success` | 7 | 324 |
| W3 | B | 237,367 | Pass | — | — | 12 | 104 |
| W4 | A | 72,248 | Pass | 1 | `success` | 8 | 219 |
| W4 | B | 164,623 | Pass | — | — | 10 | 79 |
| W5 | A | 59,383 | Pass | 1 | `success` | 7 | 76 |
| W5 | B | 96,229 | Pass | — | — | 8 | 52 |
| W6 | A | 93,077 | Pass | 1 | `success` | 8 | 154 |
| W6 | B | 150,063 | Pass | — | — | 8 | 65 |
| W7 | A | 60,025 | Pass | 1 | `success` | 6 | 113 |
| W7 | B | 88,551 | Pass | — | — | 6 | 36 |
| W8 | A | 86,599 | Pass | 1 | `success` | 8 | 112 |
| W8 | B | 115,233 | Pass | — | — | 10 | 45 |
| W9 | A | 94,198 | Pass | 1 | `success` | 8 | 160 |
| W9 | B | 121,918 | Pass | — | — | 9 | 51 |
| W10 | A | 85,673 | Pass | 1 | `success` | 7 | 61 |
| W10 | B | 107,986 | Pass | — | — | 9 | 45 |
| W11 | A | 138,881 | Pass | 1 | `verify_failed` | 14 | 215 |
| W11 | B | 107,932 | Pass | — | — | 7 | 54 |
