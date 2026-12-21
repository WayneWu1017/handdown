# Field reports

**English** | [繁體中文](../../field/README.md)

[All reports](../README.md) · [Hardware profiles](../hardware-profiles.md) · [Delivery by batch](../../../benchmarks/real-world.md)

These anonymized reports follow real tasks that a cloud coding agent delegated through handdown (formerly llm-bridge). The **native pass rate** counts tasks that returned `success`. The **delivery rate** counts tasks whose local code reached a verified result, including work the cloud agent fixed or completed.

## At a glance

| Measure | Observed results |
| --- | --- |
| Coverage | 20 batches through `v0.10.0`. Strata ran 8 batches and Basalt ran 12. |
| Native passes | **93/131 (71.0%)** overall. Strata 39/49 (79.6%), Basalt 54/82 (65.9%). |
| Verified deliveries with local code | **130/131 (99.2%)** overall. Strata 49/49, Basalt 81/82. |
| Local output | About 43,400+ lines of code and tests across 6,183+ local tool calls. |
| Gross output equivalent | About 652.4k output tokens at 15 per line (Strata 202.0k, Basalt 450.4k). This excludes cloud instructions, review and fixes. In the `v0.2.0` batch, accounting for overhead brought the net estimate to −18.3k. |
| Prompt cache hit rate | 50%–100% where measured. Few tasks fell below 79%. The range excludes one single-turn connectivity check at 0%. |

### What counted as delivery?

Independent and assisted successes both count, regardless of how much code the cloud agent added. **37 of the 38 tasks without a native pass still contributed code.** The remaining task was partially completed. The lowest measurable retention was about one fifth of the local work.

Twelve batches lacked delivery classifications. The review reconstructed them from reports, task records and Git history. Some outcomes could only be inferred from the narrative or the committed changes. The [batch breakdown](../../../benchmarks/real-world.md) marks these retrospective counts.

Line counts changed over time. Most early batches counted passing tasks. The two `Old` batches included all output, and `v0.3.0` included about 2,000 lines of UI code checked only by lint. The first task in `v0.6.0` added no lines and lacked an engine record. From `v0.8.0` onward, and for backfilled batches, the reports estimate how many local additions survived into verified delivery regardless of native status. Tool counts include failed attempts and early trials.

## What worked

- **Scale.** The reports record more than 40,000 lines across 20 batches and over 6,183 tool calls.
- **Work split by layer.** One batch delivered more than 10,000 lines across 8 tasks.
- **Turnaround.** Most tasks in the 35B runs took minutes. These were uncontrolled observations.
- **Follow-up work.** Local models often addressed review feedback on a subsequent attempt.

## Limitations

- **Passing tests can miss bugs.** The tests sometimes repeated an implementation error.
- **Verification can stop early.** Formatting or environment failures can mask test results.
- **Complex tasks can exhaust the tool budget.** Some ran out even with 120 calls.
- **Net savings can be hard to isolate.** The same session often included planning and review.

## Reports by batch

The pass column below uses native status. Follow the stack link for individual tasks, verification, cloud interventions and limitations.

| Date | Version | Stack and report | Cloud agent | Host / engine / model | Native passes | Finding |
| --- | --- | --- | --- | --- | --- | --- |
| Unrecorded | `Old` | [Python / Flutter / Go cross-platform app](2026-12-03-old-python-flutter-go.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `1/3` | About 1,200 lines (18.0k equivalent tokens). Polling and takeover offset the savings. |
| Unrecorded | `Old` | [Next.js / TypeScript full-stack web app](2026-12-03-old-nextjs-typescript.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/7` | Over 1,300 lines (19.5k equivalent tokens). About 11.5k remained after delegation overhead alone. Cloud usage was higher once fixes were included. |
| 2026-12-02 | `v0.1.0` | [Rust / Tauri / Svelte desktop app](2026-12-02-v0.1.0-rust-tauri-svelte.md) | `—` | `win-5060ti` / `strata` / `flash-next-iq3s` | `4/7` | +1,102 lines (16.5k equivalent tokens), 79%–99% cache hits. A system API blocked verification. |
| 2026-12-02 | `v0.1.0` | [Go / Flutter / Python cross-platform app](2026-12-02-v0.1.0-go-flutter-python.md) | `Antigravity / Gemini 4 Hydrogen` | `win-5060ti` / `strata` / `flash-next-iq3s` | `1/1` | A deployment script retained +234 lines (3.5k equivalent tokens). The verification command did not cover the script. |
| 2026-12-03 | `v0.1.0` | [Rust / Tauri / Svelte desktop app](2026-12-03-v0.1.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3` | +767 lines (11.5k equivalent tokens). Frontend work was quick, while Rust reasoning took nearly 20 minutes. |
| 2026-12-04 | `v0.1.0` | [Rust / Tauri / Windows Service desktop app](2026-12-04-v0.1.0-rust-tauri-windows-service.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `11/11` | +1,910 lines (28.7k equivalent tokens). All tasks passed with test-driven development and continuations. Cache hits ranged from 80% to 99%. |
| 2026-12-07 | `v0.2.0` | [Vue 3 / TypeScript / Vite web app with Playwright E2E](2026-12-07-v0.2.0-vue-typescript.md) | `Codex / gpt-6.2-sol (High)` | `win-5090` / `strata` / `flash-next-iq3s` | `3/3` | Eight rounds produced +1,880 lines (28.2k equivalent tokens) for the main delivery. Cache hits were 93%–100%. Cloud review and acceptance were costly. |
| 2026-12-09 | `v0.3.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-09-v0.3.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `strata` / `qwen4-gsq-iq3s` | `13/14` | Strata with a 35B model produced +5,076 passing lines (76.1k equivalent tokens). All 11 backend tasks passed (+3,083). Two UI tasks passed lint only. |
| 2026-12-09 | `v0.4.0` | [Rust / Tauri / Svelte desktop app](2026-12-09-v0.4.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt-0.7.2-effortend` / `qwen4-nvfp4` | `5/6` | Basalt with NVFP4 produced +1,488 passing lines (22.3k equivalent tokens). Each task took 30s–1m07s. |
| 2026-12-10 | `v0.4.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-10-v0.4.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt-0.7.1-effortend`, `basalt-0.7.2-effortend` / `qwen4-nvfp4` | `13/20` | Basalt changed from 0.7.1 to 0.7.2. Passing tasks produced +3,938 lines (59.1k equivalent tokens). Five of 20 needed no fixes (+1,660). Seven hit the limit. |
| 2026-12-11 | `v0.5.1` | [Rust / Tauri / Svelte desktop app](2026-12-11-v0.5.1-rust-tauri-svelte.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `4/5` | +845 passing lines (12.7k equivalent tokens). Another task’s code was accepted in full after a shell escaping failure. Cache hits were 85%–93%. |
| 2026-12-07–12 | `v0.6.0` | [Rust / Tokio MCP server](2026-12-12-v0.6.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/10` | +1,144 passing lines (17.2k equivalent tokens). All 3 tasks with a 120-call budget passed. Formatting or tool limits stopped most other failures. |
| 2026-12-12 | `v0.7.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-12-v0.7.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt-0.7.3` / `qwen4-nvfp4` | `6/7` | +1,651 retained lines (24.8k equivalent tokens). One interruption had no recorded cause. |
| 2026-12-13 | `v0.7.0` | [Rust / Tokio MCP server](2026-12-13-v0.7.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt-0.7.3` / `qwen4-nvfp4` | `1/5` | +200 passing lines (3.0k equivalent tokens) and another +1,987 retained after fixes. Formatting stopped 3 tasks and tests failed on 2. |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-14-v0.8.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt-0.7.3` / `qwen4-nvfp4` | `0/1` | About +321 retained lines (4.8k equivalent tokens). Concurrent cloud edits caused verification to fail. |
| 2026-12-14–15 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-14-v0.8.0-vue-aspnetcore-2.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-35b-a3b` | `4/5` | +2,300 retained lines (34.5k equivalent tokens). All five tasks needed cloud fixes. |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / PrimeVue web app](2026-12-14-v0.8.0-vue-primevue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-35b-a3b` | `1/1` | About +1,560 retained lines (23.4k equivalent tokens). Review found 9 functional issues after verification passed. |
| 2026-12-14 | `v0.8.0` | [.NET / EF Core / Vue 3 full-stack app](2026-12-14-v0.8.0-dotnet-vue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-35b-a3b` | `1/6` | About +3,680 retained lines (55.2k equivalent tokens). Four implementation errors and two tool budget limits. |
| 2026-12-14 | `v0.9.0` | [Go / Python / Next.js / Flutter full-stack app](2026-12-14-v0.9.0-go-python-nextjs-flutter.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt-0.7.3` / `qwen4-nvfp4` | `7/8` | +10,310 retained lines (155k equivalent tokens). Six tasks needed no cloud code changes. |
| 2026-12-15 | `v0.10.0` | [Rust / Tauri / Svelte desktop app](2026-12-15-v0.10.0-rust-tauri-svelte.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt-0.7.3` / `qwen4-nvfp4` | `7/8` | +2,593 retained lines (38.9k equivalent tokens). Six tasks needed minor cloud changes. |
