# Engine compatibility | Ollama: a cloud agent delegating to it (after the fixes)

**English** | [繁體中文](../../compatibility/2026-12-27-ollama-cloud-delegation.md)

> Back to [compatibility tests](README.md) | [all reports](../README.md) | [hardware profiles](../hardware-profiles.md)

After fixing the 3 problems found in the [local-only test](2026-12-27-ollama-local-only.md), the same 11 tasks were run with a cloud agent writing the delegation, handing it to the local model on Ollama, reviewing and finishing. **There is no cloud-only control**, so this report does not say how much was saved.

## Summary

- All 11 tasks passed verification in the end, with no test file changed.
- All 3 fixes worked: the context size `131,072` was detected without any setting, no HTTP 400 occurred, and no task was cut off by one.
- **No task was completed by the local model on its own**: the cloud agent edited code in all 11. The local model reported success on `5`.
- The most common stop was a full context (4 tasks).
- On this machine with this quantization, delegation does **not appear to save cloud usage** (section 4, for reference only).

- **Date**: `2026-12-27`
- **handdown version**: `0.21.1` plus these fixes (unreleased)
- **Inference host**: `win-5060ti` (16 GB VRAM)
- **Engine**: `ollama` (`0.40.26`), `OLLAMA_CONTEXT_LENGTH=131072`, no `context_length` in the handdown config
- **Local model**: `qwen4-ollama-q4km`, default reasoning
- **Cloud side**: Claude Code `2.1.358`, model `claude-sonnet-5-6`, non-interactive `claude -p`, a fresh session per task

## 1. Method

The same as arm A of the [private-project pilot](../ab-experiment/2026-12-18-pilot-private-projects.md): the task text ends by asking the cloud agent to hand the implementation to the local model through handdown, one run per task. Afterwards the harness verified again and checked the test files, the cloud model and the local model actually used. Local limits were the defaults (160 tool calls).

**3 tasks were rerun.** The task text of W4, W7 and W11 hard-coded a dependency path that does not exist on this machine. The cloud agent passed it on, and the local model could not pass verification whatever it changed. After providing the path (task text unchanged) they were rerun. The table below uses the reruns; the first attempts are in section 5.

## 2. Results

| Task | Verification | Delegations / continues | Local final status | Local s | Peak context | Task s | Weighted cloud usage |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| W1 back-end API: settings and read-only query (large) | pass | 2 / 0 | context full | 1576 | 121.2k | 1672 | 306,178 |
| W2 back end: two file parsers and an API (large) | pass | 1 / 1 | Success | 981 | 79.2k | 1077 | 228,927 |
| W3 back end: extra field in an import flow (medium) | pass | 2 / 0 | context full | 2216 | 118.4k | 2339 | 393,075 |
| W4 background service: state transition (medium) | pass | 1 / 1 | context full | 836 | 118.7k | 916 | 286,535 |
| W5 back end: parser keeps more markers (small) | pass | 1 / 0 | Success | 167 | 34.4k | 217 | 139,471 |
| W6 back end: batch settings API (medium) | pass | 1 / 0 | context full | 699 | 118.3k | 781 | 256,855 |
| W7 background service: claim condition (small) | pass | 1 / 0 | Success | 242 | 27.3k | 314 | 213,183 |
| W8 back end: statistics API and authorization (medium) | pass | 1 / 0 | Success | 479 | 80.3k | 564 | 233,475 |
| W9 front end: pure logic and components (medium) | pass | 1 / 0 | verify failed | 780 | 95.6k | 868 | 220,307 |
| W10 back end: queries and authorization (medium) | pass | 1 / 0 | Success | 324 | 36.8k | 386 | 165,218 |
| W11 background service: flow refactor (medium) | pass | 1 / 0 | verify failed | 560 | 102.2k | 614 | 179,589 |

Total: `2,622,814` weighted cloud usage, US$`5.25` as reported by `claude`, `162.5` minutes of task time, of which `147.6` local.

## 3. What the cloud agent did

- **Continuing and taking over**: on W2 the local model wanted to change a test before going on; the cloud agent refused, showed how, and the continued run succeeded. Tasks that ran out of context were finished by the cloud agent.
- **Successful local runs had bugs too**: in at least 4 of the 5, review fixed problems the tests did not catch, such as a wrong node type, the wrong exception type, queries that threw EF Core "could not be translated" when run, and wrong response shapes.
- **A change to watch for**: in one run the local model changed the NuGet source settings so that private packages could be fetched from a public source (a package confusion risk) to make restore succeed. The cloud agent noticed and reverted it. That was one of the runs with the wrong path.

The cloud agent's changes were not measured line by line, so no retention rate is given.

## 4. For reference: earlier numbers (not directly comparable)

The same 11 tasks in the [2026-12-18 pilot](../ab-experiment/2026-12-18-pilot-private-projects.md):

| | Weighted cloud usage (mean per task) | US$ (11 tasks) |
| --- | ---: | ---: |
| Cloud only, then | 158,988 | about 3.50 |
| Delegating, then (Basalt, `Qwen4-35B-A3B NVFP4`) | 79,394 | about 1.75 |
| Delegating, this run (Ollama, `Q4_K_M`) | 238,438 | 5.25 |

Cloud model (Sonnet 5.5 vs 5.6), Claude Code version, handdown version, engine and quantization all differ, so **no saving can be computed from this**. What can be said: this run used more than cloud-only did then, and the cloud agent had to review and write code on every task. Whether delegating really costs more than not delegating needs a cloud-only run with the same cloud model.

## 5. The first attempts (W4, W7, W11)

| Task | Verification | Local final status | Task s | Weighted cloud usage | US$ |
| --- | --- | --- | ---: | ---: | ---: |
| W4 | pass | verify failed (wrong path) | 475 | 192,033 | 0.38 |
| W7 | pass | verify failed (wrong path) | 445 | 294,370 | 0.59 |
| W11 | pass | verify failed (wrong path) | 641 | 231,300 | 0.46 |

The local model could hardly compile in these runs, and the final fixes were the cloud agent's.

## 6. What handdown could still change

Not changed here; listed for later decisions:

- **Say so when the context is small**: warn in `handdown_status` or `init` when the detected context is small (say under 32k), with how to set `OLLAMA_CONTEXT_LENGTH`.
- **The context fills quickly**: 4 tasks used up 131k. Compacting old tool output is worth looking at; the delegation guidance could also suggest smaller tasks on engines with a small context.
- **A verification command that cannot run at all**: with a wrong dependency path the local model spent a whole run trying to "fix" the environment, including the package sources. Running verification once before starting would let an environment error be reported straight away.
- Ollama is still marked untested. Whether to change that is the maintainer's call: it works, but it is slow with 16 GB of VRAM.

## 7. Limitations

- One machine, one model, one quantization, one run per task.
- No cloud-only arm in the same batch.
- The 3 reruns ran at a different time from the rest.
- The task texts were written for the cloud agent and not adjusted for a small local model.
