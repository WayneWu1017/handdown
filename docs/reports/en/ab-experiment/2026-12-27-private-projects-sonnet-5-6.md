# Delegation with Sonnet 5.6, 11 private-project tasks × 1 run per arm

**English** | [繁體中文](../../ab-experiment/2026-12-27-private-projects-sonnet-5-6.md)

> [Cloud comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

**Results.** All `22` runs passed, with no test file changed. Total price-weighted usage saved: **`7.0%`**; median per task: **`4.9%`**. Delegating was cheaper on `7` tasks and dearer on `4`. Arm A took `3.0` times as long as arm B.

- **Date and version**: `2026-12-27`; `handdown 0.21.2 (1304d18)` (release build).
- **Inference host and local model**: `win-5060ti`, engine `basalt`, `qwen4-35b-nvfp4` (`Qwen4-35B-A3B NVFP4`), default tool-call limit.
- **Cloud side**: `claude-sonnet-5-6`, Claude Code `2.1.358`, non-interactive `claude -p`, a fresh session per run.
- **Tasks and method**: the same 11 tasks (W1–W11) as the [2026-12-18 private-project pilot](2026-12-18-pilot-private-projects.md); arm A’s task text ends by asking to delegate through handdown, arm B has no handdown; one run per task per arm.
- **Order**: The arms were not interleaved: arm B ran first and arm A about an hour later.

## 1. Per task (A delegates, B is cloud only)

| Task | A weighted usage | B weighted usage | Net saving | A / B wall clock (s) |
| --- | ---: | ---: | ---: | ---: |
| W1 · back-end API: settings and read-only query (large) | 236,236 | 362,901 | 34.9% | 460 / 150 |
| W2 · back end: two file parsers and an API (large) | 175,474 | 212,505 | 17.4% | 227 / 104 |
| W3 · back end: extra field in an import flow (medium) | 388,589 | 295,256 | -31.6% | 568 / 104 |
| W4 · background service: state transition (medium) | 145,113 | 254,704 | 43.0% | 206 / 92 |
| W5 · back end: parser keeps more markers (small) | 89,149 | 146,989 | 39.3% | 109 / 54 |
| W6 · back end: batch settings API (medium) | 225,346 | 266,287 | 15.4% | 294 / 76 |
| W7 · background service: claim condition (small) | 208,308 | 218,955 | 4.9% | 241 / 84 |
| W8 · back end: statistics API and authorization (medium) | 295,184 | 216,880 | -36.1% | 266 / 92 |
| W9 · front end: pure logic and components (medium) | 268,883 | 235,653 | -14.1% | 331 / 114 |
| W10 · back end: queries and authorization (medium) | 159,126 | 162,372 | 2.0% | 108 / 62 |
| W11 · background service: flow refactor (medium) | 182,078 | 178,932 | -1.8% | 198 / 76 |

## 2. Totals

| | Arm A | Arm B |
| --- | ---: | ---: |
| Mean weighted usage per run | 215,771 | 231,949 |
| Pass rate | `11/11` | `11/11` |
| Total output tokens | `111,960` | `144,347` |
| Total cost reported by `claude` (API prices) | US$`4.75` | US$`5.10` |
| Total wall clock (s) | `3,008` | `1,008` |
| Total cloud turns | 135 | 89 |

- The cloud agent changed code itself after seeing the local result on `10/11` tasks; the local model finally reported success on `9/11`.

- “Pass” only means the verification command succeeded. Reading what the cloud agent changed during review shows that most edits fixed real defects (a missing transaction, unhandled soft-deleted data, a wrong response shape), not style; this was not verified by running. See the [quality check of the Sonnet 5.5 batch](2026-12-28-private-projects-sonnet-5-5.md#4-quality-check-after-the-run).

## Appendix: every run

Price-weighted usage (cache writes at their actual rate).

| Task | Arm | Price-weighted usage | Verification | Delegations | Local status | Cloud turns | Wall time (s) |
| --- | --- | ---: | --- | ---: | --- | ---: | ---: |
| W1 | A | 236,236 | pass | 1 | `gave_up` | 12 | 460 |
| W1 | B | 362,901 | pass | — | — | 8 | 150 |
| W2 | A | 175,474 | pass | 1 | `success` | 10 | 227 |
| W2 | B | 212,505 | pass | — | — | 8 | 104 |
| W3 | A | 388,589 | pass | 1 | `success` | 19 | 568 |
| W3 | B | 295,256 | pass | — | — | 8 | 104 |
| W4 | A | 145,113 | pass | 1 | `success` | 9 | 206 |
| W4 | B | 254,704 | pass | — | — | 9 | 92 |
| W5 | A | 89,149 | pass | 1 | `success` | 9 | 109 |
| W5 | B | 146,989 | pass | — | — | 8 | 54 |
| W6 | A | 225,346 | pass | 1 | `success` | 12 | 294 |
| W6 | B | 266,287 | pass | — | — | 9 | 76 |
| W7 | A | 208,308 | pass | 1 | `verify_failed` | 12 | 241 |
| W7 | B | 218,955 | pass | — | — | 8 | 84 |
| W8 | A | 295,184 | pass | 1 | `success` | 18 | 266 |
| W8 | B | 216,880 | pass | — | — | 9 | 92 |
| W9 | A | 268,883 | pass | 1 | `success` | 15 | 331 |
| W9 | B | 235,653 | pass | — | — | 7 | 114 |
| W10 | A | 159,126 | pass | 1 | `success` | 8 | 108 |
| W10 | B | 162,372 | pass | — | — | 7 | 62 |
| W11 | A | 182,078 | pass | 1 | `success` | 11 | 198 |
| W11 | B | 178,932 | pass | — | — | 8 | 76 |
