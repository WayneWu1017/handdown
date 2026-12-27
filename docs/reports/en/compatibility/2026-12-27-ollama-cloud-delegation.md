# Engine compatibility | Ollama: a cloud agent delegating to it (after the fixes)

**English** | [繁體中文](../../compatibility/2026-12-27-ollama-cloud-delegation.md)

> Back to [compatibility tests](README.md) | [all reports](../README.md) | [hardware profiles](../hardware-profiles.md)

After fixing the 3 problems found in the [local-only test](2026-12-27-ollama-local-only.md), the same 11 tasks were run with a cloud agent writing the delegation, handing it to the local model on Ollama, reviewing and finishing. A cloud-only arm with the same cloud model was run afterwards for comparison (section 4).

## Summary

- All 11 tasks passed verification in the end, with no test file changed.
- All 3 fixes worked: the context size `131,072` was detected without any setting, no HTTP 400 occurred, and no task was cut off by one.
- **No task was completed by the local model on its own**: the cloud agent edited code in all 11. The local model reported success on `5`.
- The most common stop was a full context (4 tasks).
- Against cloud only, delegating **saved no cloud usage** (+3% weighted usage) and took about 9.7 times as long (section 4).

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

## 4. Against cloud only

The same day, the same 11 tasks were run cloud only (no handdown), with the same cloud model and Claude Code version, one run per task. All 11 passed verification, with no test file changed.

| Total of 11 tasks | Delegating | Cloud only | Delegating vs cloud only |
| --- | ---: | ---: | ---: |
| Weighted cloud usage | 2,622,814 | 2,551,434 | +3% |
| US$ (as reported by `claude`) | 5.25 | 5.10 | +3% |
| Task time (minutes) | 162.5 | 16.8 | about 9.7 times |
| Cloud output tokens | 116,483 | 144,347 | −19% |
| Cloud turns | 152 | 89 | +71% |

**Delegating saved no cloud usage here.** The cloud agent wrote less (19% less output), but waiting for the local model, reviewing and finishing took more turns, and the two cancelled out.

| Task | Delegating weighted | Cloud only weighted | Ratio | Delegating US$ | Cloud only US$ | Delegating s | Cloud only s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| W1 | 306,178 | 362,901 | 0.84 | 0.61 | 0.73 | 1672 | 150 |
| W2 | 228,927 | 212,505 | 1.08 | 0.46 | 0.43 | 1077 | 104 |
| W3 | 393,075 | 295,256 | 1.33 | 0.79 | 0.59 | 2339 | 104 |
| W4 | 286,535 | 254,704 | 1.12 | 0.57 | 0.51 | 916 | 93 |
| W5 | 139,471 | 146,989 | 0.95 | 0.28 | 0.29 | 217 | 54 |
| W6 | 256,855 | 266,287 | 0.96 | 0.51 | 0.53 | 781 | 77 |
| W7 | 213,183 | 218,955 | 0.97 | 0.43 | 0.44 | 314 | 84 |
| W8 | 233,475 | 216,880 | 1.08 | 0.47 | 0.43 | 564 | 92 |
| W9 | 220,307 | 235,653 | 0.93 | 0.44 | 0.47 | 868 | 114 |
| W10 | 165,218 | 162,372 | 1.02 | 0.33 | 0.32 | 386 | 62 |
| W11 | 179,589 | 178,932 | 1.00 | 0.36 | 0.36 | 614 | 76 |

Single tasks ranged from 0.84 to 1.33: 5 cheaper, 5 dearer, 1 even. With one run per task, no single task supports a conclusion. The delegating figures for W4, W7 and W11 are the reruns; their first attempts cost another US$1.43 (section 5).

In the earlier [pilot](../ab-experiment/2026-12-18-pilot-private-projects.md), cloud only on the same 11 tasks cost about US$3.50; here it cost US$5.10. The cloud model and versions differ, so the two cannot be compared directly.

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
- The cloud-only arm ran after the delegating arm, not interleaved with it, one run per task each.
- The 3 reruns ran at a different time from the rest.
- The task texts were written for the cloud agent and not adjusted for a small local model.
