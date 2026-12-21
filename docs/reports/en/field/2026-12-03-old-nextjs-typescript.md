# Old — Next.js / TypeScript Full-Stack Web App field report

**English** | [繁體中文](../../field/2026-12-03-old-nextjs-typescript.md)

> [Field reports](README.md) · [Hardware profiles](../hardware-profiles.md)

- **llm-bridge version**: `Old` (created before the version numbering scheme)
- **Test date**: `not recorded`
- **Technology stack**: Next.js / TypeScript full-stack web
- **Cloud environment**: Antigravity / Gemini 4 Hydrogen (High)
- **Inference host**: `win-5060ti`
- **Engine**: `strata`
- **Model**: `flash-next-iq3s` (`reasoning: low`)

## 1. Tasks and local model results

| Task | Task type | Work (anonymized) | Result | Duration | Turns / tool calls | Peak context | Local output tokens (reasoning) | Prompt / cache hit rate | Output size |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Task 2a | `Cross-file integration` | Type definitions, error classes, and API client | `gave_up` | `47s` | `— / 15/15` | `10.5k` | `2.4k (1.2k)` | `—` | Finished the type and error definition files (zero errors), but had not reached the client module before the quota ran out |
| Task 2b | `Single-file implementation` | API client module | `success` | `53s` | `— / 9/15` | `8.9k` | `2.8k (1.2k)` | `—` | Passed tests and type check (`tsc`) in one go |
| Task 3 | `Cross-file integration` | BFF Proxy and 4 API Routes | `gave_up` | `2m21s` | `— / 25/25` | `17.9k` | `7.6k (4.1k)` | `—` | All `8/8` tests passed; only environment variable type tuning remained (internal environment types were implemented first) |
| Task 4 | `Single-file implementation` | Data query logic and API Route | `gave_up` (`verify` had passed after the limit) | `1m57s` | `— / 20/20` | `9.5k` | `6.2k (4.2k)` | `—` | Marked `gave_up` solely for hitting the tool limit (the cloud later adjusted it to substring matching) |
| Task 5 | `UI / styling` | Feedback panel and practice screen UI components | `success` | `4m39s` | `— / 21/25` | `15.3k` | `15.8k (11.2k)` | `—` | Proactively found that the test framework lacked global cleanup and completed the setup before passing verification |
| Task 6 | `UI / styling` | Review screen and data list UI components | `success` | `1m41s` | `— / 15/25` | `14.7k` | `6.0k (2.4k)` | `—` | Passed the first-round `verify` in one go, with almost zero modifications |
| Task 7 | `Cross-file integration` | Main shell component and page integration | `gave_up` | `4m10s` | `— / 25/25` | `25.0k` | `15.5k (10.7k)` | `—` | Wrote the `353`-line main shell component; only 1 icon import was missing |

## 2. Cloud usage and estimated savings

- **Cloud usage** (source: `transcript.jsonl` measurements):
  - Pure delegation mechanism overhead (Tasks 2–7, `7` delegations and `14` turns in total): calling `delegate_task` (`7` turns) cost `uncached_in 21,377`, `cache_read 1,285,363`, `output 6,793`; calling the wait command (`7` turns) cost `uncached_in 22,999`, `cache_read 1,292,397`, `output 1,225`; subtotal `uncached_in 44,376`, `cache_read 2,577,760`, `output 8,018` tokens.
  - Full implementation span of Tasks 2–7 (`55` cloud turns, including writing extra tests, reviewing code, patching, verification, and commit): `uncached_in 170,060`, `cache_read 10,795,147`, `output 38,661` tokens (whole-session cumulative across `179` turns: `uncached_in 2,431,827`, `cache_read 34,595,298`, `output 156,296`).
- **Work handled locally**: `3/7` tasks marked `success` (plus `1` task whose `verify` had passed after hitting the limit, and `2` tasks with completion above `95%`); in total absorbed `130` tool calls and `56.3k` local output tokens, writing `1,300+` lines of production code.
- **Estimated cloud output equivalent**: this batch did not split `+lines` per task (total output `1,300+` lines of production code); estimating the `1,300` local lines at the `15` cloud output tok/line baseline gives about `19,500` output tokens of transfer volume; after deducting the measured pure delegation `output 8,018` tokens, the pure delegation level nets an estimated saving of about `11,482` output tokens (about `11.5k`). If the full span of cloud handover patching and verification for Tasks 2–7 (`output 38,661` tokens) is counted, the cloud's finishing consumption exceeds that baseline estimate; moreover, the main conversation context reached `160k–220k` during Tasks 5–7, and the `7` waits read an extra `1.29M` `cache_read`.

## 3. Findings and limitations

- **What worked**:
  - Modules with a locked interface and a test oracle performed stably: `Task 2b`, `Task 5`, and `Task 6` all passed in one go or with almost zero modifications; `Task 5` proactively investigated and completed the global cleanup logic in the test framework setup.
  - Output volume clearly transferred to the local model: type definitions, the BFF Proxy, 5 API routes, data queries, and the full set of UI components—`1,300+` lines in total—were mainly written locally.
- **Problems and limitations**:
  - The status was misleading. `Task 4` finished writing on its last tool call (`20/20`). The subsequent `verify` passed, yet the task returned `gave_up`. `Task 3` and `Task 7` were more than `95%` complete but hit the limit and could not continue, and the existing `18k–25k` KV cache context could not be reused.
  - Reasoning share too high: even with `reasoning: low` set, reasoning made up `68%–71%` of total output in `Task 4`, `Task 5`, and `Task 7` (`4.2k/6.2k`, `11.2k/15.8k`, `10.7k/15.5k`).
  - Large unrelated files consuming steps: `Task 2a` exhausted its `15`-step quota by reading spec documents and scanning an `800KB` data file; `Task 3` once mistakenly read a framework dependency's internal documentation directory.
  - Cross-system implicit contracts and async races needed cloud finishing: covered backend serialization omitting zero values so fields went missing, subdirectory ignore rules overriding root-directory exceptions, framework rendering config conflicts, React hook lint, and stale async response races.