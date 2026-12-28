# Delegation with Sonnet 5.5, 11 private-project tasks × 1 run per arm

**English** | [繁體中文](../../ab-experiment/2026-12-28-private-projects-sonnet-5-5.md)

> [Cloud comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

**Results.** All `22` runs passed, with no test file changed. Total price-weighted usage saved: **`45.5%`**; median per task: **`40.7%`**. Delegating was cheaper on `9` tasks and dearer on `2`. Arm A took `2.7` times as long as arm B. **Read the saving together with the [quality check in section 4](#4-quality-check-after-the-run):** the delegated arm had defects the cloud-only arm did not.

- **Date and version**: `2026-12-28`; `handdown 0.21.2 (1304d18)` (release build).
- **Inference host and local model**: `win-5060ti`, engine `basalt`, `qwen4-35b-nvfp4` (`Qwen4-35B-A3B NVFP4`), default tool-call limit.
- **Cloud side**: `claude-sonnet-5-5`, Claude Code `2.1.358`, non-interactive `claude -p`, a fresh session per run.
- **Tasks and method**: the same 11 tasks (W1–W11) as the [2026-12-18 private-project pilot](2026-12-18-pilot-private-projects.md); arm A’s task text ends by asking to delegate through handdown, arm B has no handdown; one run per task per arm.
- **Order**: The two arms ran interleaved, task by task.

## 1. Per task (A delegates, B is cloud only)

| Task | A weighted usage | B weighted usage | Net saving | A / B wall clock (s) |
| --- | ---: | ---: | ---: | ---: |
| W1 · back-end API: settings and read-only query (large) | 68,040 | 436,106 | 84.4% | 286 / 240 |
| W2 · back end: two file parsers and an API (large) | 60,009 | 157,944 | 62.0% | 132 / 83 |
| W3 · back end: extra field in an import flow (medium) | 148,872 | 254,529 | 41.5% | 340 / 97 |
| W4 · background service: state transition (medium) | 86,199 | 196,152 | 56.1% | 100 / 81 |
| W5 · back end: parser keeps more markers (small) | 91,218 | 77,368 | -17.9% | 76 / 37 |
| W6 · back end: batch settings API (medium) | 85,847 | 152,676 | 43.8% | 90 / 61 |
| W7 · background service: claim condition (small) | 74,192 | 125,037 | 40.7% | 112 / 49 |
| W8 · back end: statistics API and authorization (medium) | 76,719 | 103,297 | 25.7% | 66 / 35 |
| W9 · front end: pure logic and components (medium) | 146,062 | 124,119 | -17.7% | 716 / 46 |
| W10 · back end: queries and authorization (medium) | 73,051 | 84,709 | 13.8% | 68 / 32 |
| W11 · background service: flow refactor (medium) | 81,960 | 107,781 | 24.0% | 158 / 48 |

## 2. Totals

| | Arm A | Arm B |
| --- | ---: | ---: |
| Mean weighted usage per run | 90,197 | 165,429 |
| Pass rate | `11/11` | `11/11` |
| Total output tokens | `37,951` | `110,282` |
| Total cost reported by `claude` (API prices) | US$`1.98` | US$`3.64` |
| Total wall clock (s) | `2,144` | `809` |
| Total cloud turns | 105 | 110 |

- The cloud agent changed code itself after seeing the local result on `6/11` tasks; the local model finally reported success on `10/11`.

- “Pass” only means the verification command succeeded. Reading the code afterwards showed that the delegated arm missed things the cloud-only arm got right; see section 4.

## 3. Against the Sonnet 5.6 batch

The [Sonnet 5.6 batch of 2026-12-27](2026-12-27-private-projects-sonnet-5-6.md) used the same tasks, host, local model, handdown and Claude Code versions. The cloud model is the main difference.

| | Sonnet 5.5 | Sonnet 5.6 |
| --- | ---: | ---: |
| Cloud-only weighted usage (11 tasks) | 1,819,718 | 2,551,434 |
| Delegating weighted usage (11 tasks) | 992,169 | 2,373,486 |
| Total saving | 45.5% | 7.0% |
| Median per task | 40.7% | 4.9% |
| Tasks where the cloud agent changed code | 6/11 | 10/11 |
| Local model finally reported success | 10/11 | 9/11 |
| Delegating arm: file and command output read per task (characters) | 10,079 | 60,754 |

| Delegating arm, weighted usage per task | Sonnet 5.5 | Sonnet 5.6 |
| --- | ---: | ---: |
| Briefing | 40,844 | 70,836 |
| Waiting | 8,634 | 12,098 |
| Review | 22,035 | 54,321 |
| Changing code | 18,685 | 78,517 |

Phases come from the session records: briefing up to the first `delegate_task`, waiting until the local report arrives, review until the first file change after it, then changing code. File changes are recognised from tool calls and command text, not from line diffs.

On the same 11 tasks, [2026-12-18](2026-12-18-pilot-private-projects.md) (`handdown 0.12.1`, Sonnet 5.5) saved `50.1%` in total, median `38.0%`. Sonnet 5.5 now gives `45.5%` / `40.7%`, the same range, so there is no sign that handdown itself lost savings; the drop on 5.6 follows the cloud model.

## 4. Quality check after the run

The final changes of both arms were read after this report was written. The code was read, not run, and not every line was reviewed. These defects passed verification; the delegated arm had them and the cloud-only arm of the same batch did not:

| Task | Delegated (A) | Cloud only (B) |
| --- | --- | --- |
| W1 | Looking up a layout by map does not exclude deleted maps | Excludes them |
| W4 | A conditional update that commits immediately is not inside a transaction | Inside one |
| W6 | Bypasses the project's shared write path, so a soft-deleted row is not revived and a second row is added | Uses the shared path |
| W10 | Sorts and filters after projecting into a record, which will likely fail on a real database | Correct |

- Neither arm finished the screens W9 asked for: arm B wired up a little, arm A none.
- Only arm A's defects were looked up in arm B, not the other way round, so this does not compare the overall quality of the two arms.
- Part of the saving above therefore comes from the cloud agent reviewing less.

### Rerun with review guidance

The delegated arm was run again the same day on the same `11` tasks, once per cloud model, with a handdown build whose guidance (released as `v0.21.4`) asks the cloud agent to review changes that write, delete or query data before reporting, and to send larger fixes back to the local model. The cloud-only results were reused, not rerun. All `22` runs passed and no test file was modified.

| Cloud model | Saving before | Rerun | Delegated cost (before → rerun) | Cloud-only cost |
| --- | ---: | ---: | --- | ---: |
| Sonnet 5.5 | 45.5% | 40.8% | US$1.98 → 2.15 | US$3.64 |
| Sonnet 5.6 | 7.0% | 0.8% | US$4.75 → 5.06 | US$5.10 |

The Sonnet 5.5 problems above in the rerun (again from reading the code):

| Task | Delegated rerun |
| --- | --- |
| W1 | Deleted maps are still not excluded; the cloud agent replied that it checked the parts that write data |
| W4 | Inside a transaction (fixed by the cloud agent during review) |
| W6 | Uses the project's shared write path |
| W9 | The screen was built; it was not operated |
| W10 | No sorting after projecting into a record |

- Sonnet 5.6 sent fixes back with `continue_task` on `7/11` tasks; Sonnet 5.5 used it only to answer the local model's questions (`2` tasks) and fixed defects itself.
- One run per task: a missing defect may also come from the local model writing it differently this time, not only from the guidance.

Price-weighted usage per task in the rerun:

| Task | 5.5 before | 5.5 rerun | 5.6 before | 5.6 rerun |
| --- | ---: | ---: | ---: | ---: |
| W1 | 68,040 | 86,813 | 236,236 | 267,682 |
| W2 | 60,009 | 68,636 | 175,474 | 215,894 |
| W3 | 148,872 | 82,231 | 388,589 | 242,008 |
| W4 | 86,199 | 112,537 | 145,113 | 297,460 |
| W5 | 91,218 | 91,870 | 89,149 | 105,515 |
| W6 | 85,847 | 97,616 | 225,346 | 254,760 |
| W7 | 74,192 | 142,240 | 208,308 | 219,548 |
| W8 | 76,719 | 105,569 | 295,184 | 300,589 |
| W9 | 146,062 | 60,789 | 268,883 | 298,691 |
| W10 | 73,051 | 100,750 | 159,126 | 143,148 |
| W11 | 81,960 | 127,761 | 182,078 | 184,644 |

## 5. Limitations

- One run per task, with large variation between tasks. The cloud-only run of W1 was unusually expensive; without W1 the total saving of this batch is `33.2%`.
- On W9 the local test command hung; the cloud agent cancelled the task and finished it (`cancelled`). It is counted as it happened.
- **Quality was only spot-checked afterwards** (section 4), not measured in full.
- The two batches did not run at the same time, so other service-side changes cannot be ruled out.
- The tasks were hand-picked and cover two projects and two languages.

## 6. Suggestions

Judgement, not measurement.

1. State the cloud model when quoting a saving; numbers from different versions are not interchangeable.
2. Most of what 5.6 changed fixed real defects (section 4), so do not limit the cloud agent’s review just to save usage.

## Appendix: every run

Price-weighted usage (cache writes at their actual rate).

| Task | Arm | Price-weighted usage | Verification | Delegations | Local status | Cloud turns | Wall time (s) |
| --- | --- | ---: | --- | ---: | --- | ---: | ---: |
| W1 | A | 68,040 | pass | 1 | `success` | 8 | 286 |
| W1 | B | 436,106 | pass | — | — | 20 | 240 |
| W2 | A | 60,009 | pass | 1 | `success` | 8 | 132 |
| W2 | B | 157,944 | pass | — | — | 7 | 83 |
| W3 | A | 148,872 | pass | 1 | `success` | 17 | 340 |
| W3 | B | 254,529 | pass | — | — | 16 | 97 |
| W4 | A | 86,199 | pass | 1 | `success` | 8 | 100 |
| W4 | B | 196,152 | pass | — | — | 13 | 81 |
| W5 | A | 91,218 | pass | 1 | `success` | 9 | 76 |
| W5 | B | 77,368 | pass | — | — | 6 | 37 |
| W6 | A | 85,847 | pass | 1 | `success` | 8 | 90 |
| W6 | B | 152,676 | pass | — | — | 9 | 61 |
| W7 | A | 74,192 | pass | 1 | `success` | 8 | 112 |
| W7 | B | 125,037 | pass | — | — | 11 | 49 |
| W8 | A | 76,719 | pass | 1 | `success` | 6 | 66 |
| W8 | B | 103,297 | pass | — | — | 8 | 35 |
| W9 | A | 146,062 | pass | 1 | `cancelled` | 19 | 716 |
| W9 | B | 124,119 | pass | — | — | 8 | 46 |
| W10 | A | 73,051 | pass | 1 | `success` | 6 | 68 |
| W10 | B | 84,709 | pass | — | — | 7 | 32 |
| W11 | A | 81,960 | pass | 1 | `success` | 8 | 158 |
| W11 | B | 107,781 | pass | — | — | 5 | 48 |
