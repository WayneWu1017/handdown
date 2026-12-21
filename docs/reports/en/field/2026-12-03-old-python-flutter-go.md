# Old — Python / Flutter / Go Cross-Platform App field report

**English** | [繁體中文](../../field/2026-12-03-old-python-flutter-go.md)

> [Field reports](README.md) · [Hardware profiles](../hardware-profiles.md)

- **llm-bridge version**: `Old` (created before the version numbering scheme)
- **Test date**: `not recorded`
- **Technology stack**: Python / Flutter / Go cross-platform app
- **Cloud environment**: Antigravity / Gemini 4 Hydrogen (High)
- **Inference host**: `win-5060ti`
- **Engine**: `strata`
- **Model**: `flash-next-iq3s` (`reasoning: not recorded`)

## 1. Tasks and local model results

| Task | Task type | Work (anonymized) | Result | Duration | Turns / tool calls | Peak context | Local output tokens (reasoning) | Prompt / cache hit rate | Output size |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Task 1 | `Data / script` | Data parsing and JSON output script (Python) | `gave_up` (never reached `verify`) | `4m35s` | `— / 40` | `—` (cumulative input `238.1k`) | `—` | `—` | 194 lines (parsing multiple source documents) |
| Task 2 | `Single-file implementation` | Mobile data model, Repository interface, and unit tests (Flutter) | `success` (unit tests passed in one go) | `1m31s` | `— / ≤20` | `—` (cumulative input `183.9k`) | `—` | `—` | `—` (naturally mimicked the existing string/object list reading functions and extracted an interface) |
| Task 3 | `UI / styling` | Data list interface, interaction tests, and main app integration (Flutter) | Not completed (cancelled proactively; `cancel_task` returned after a delay of about 5m27s) | Ten-plus minutes | `—` | `—` | `—` | `—` | Across 3 files + UI + widget tests (3 tasks combined about `1,200` lines) |

## 2. Cloud usage and estimated savings

- **Cloud usage**: the whole conversation ran `104` rounds, cumulatively `uncached_in 684,299`, `cache_read 11,893,665`, `output 69,513` tokens (including architecture discussion, environment installation, tool testing, feature development, and opening the PR); of this, `await_task` polling idled for `19` rounds (returning `running` about every `50s`), and pure waiting consumed `uncached_in 49,180`, `cache_read 2,563,300` (`21.5%` of the whole session's cache reads), and `output 3,548` tokens.
- **Work handled locally**: `1/3` tasks passed verification (plus `1` task that `gave_up` before reaching `verify`, and `1` task taken over by the cloud after cancellation); absorbed `60+` tool calls, with the 3 tasks producing about `1,200` lines of code and tests in total on the local model.
- **Estimated cloud output equivalent**: this batch did not split the net `+lines` of passed tasks per task (only recorded as `194` lines for Task 1 and about `1,200` lines for the 3 tasks combined); converting the whole batch's about `1,200` local lines at the `15` cloud output tok/line baseline gives about `18,000` output tokens of transfer volume (without deducting cloud spec-writing, the double reading/handover finishing for Tasks 1 and 3, or the `3,548` output tokens consumed by the `19` polling rounds). In measurement, the whole conversation netted almost no savings on paper and had higher total input, because polling idling and handover finishing offset the gains.

## 3. Findings and limitations

- **What worked**:
  - The data parsing script correctly handled multiple source documents, including special cross-line formats.
  - The mobile data layer passed unit tests in one go within `20` rounds (taking `1m31s`), naturally mimicking the existing reading functions and extracting the Repository interface.
  - The frontend interface components followed the project's color, corner radius, and no-nested-card styling rules.
- **Problems and limitations**:
  - Cross-component lifecycle side effects went unnoticed: async loading was placed in the page initialization phase without regard for the characteristics of the parent switching container, and the background loading indicator animation caused the existing widget test's `pumpAndSettle` to time out; the backend-connection-only error display function was also reused for a local resource read failure scenario.
  - Multi-round exploration and later-stage reasoning slowed down: Task 1 ran through all `40` tool calls (cumulative `238.1k` input, `4m35s`) and still `gave_up` without reaching `verify`; Task 3 ran for ten-plus minutes without wrapping up.
  - Cancellation return delay and polling wait overhead: `cancel_task` waited over 5 and a half minutes at a task state boundary before returning; once the conversation accumulated `150k+` context, each `await_task` returned about every `50s`, causing `19` idle rounds of re-reading.