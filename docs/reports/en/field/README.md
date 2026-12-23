# Field reports

**English** | [繁體中文](../../field/README.md)

[All reports](../README.md) · [Hardware profiles](../hardware-profiles.md) · [Delivery by batch](../../../benchmarks/real-world.md)

The **standalone pass rate** (native `success`) counts tasks where the local model passed verification on its own. The **delivery rate** counts tasks whose local code reached a verified result, including work the cloud agent fixed or completed.

## At a glance

| Measure | Observed results |
| --- | --- |
| Coverage | 35 batches through `v0.16.1`. Strata ran 8 batches and Basalt ran 27. |
| Standalone pass rate (native `success`) | **131/188 (69.7%)** overall. Strata 39/49 (79.6%), Basalt 92/139 (66.2%). |
| Verified deliveries with local code | **186/188 (98.9%)** overall. Strata 49/49, Basalt 137/139. |
| Local output | About 73,900+ lines of code and tests across 11,330+ local tool calls. |
| Gross output equivalent | About 1,108.6k output tokens at 15 per line (Strata 202.0k, Basalt 906.6k). This excludes cloud instructions, review and fixes. In the `v0.2.0` batch, accounting for overhead brought the net estimate to −18.3k. |
| Prompt cache hit rate | 50%–100% where measured. Few tasks fell below 79%. The range excludes one single-turn connectivity check at 0%. |

### What counted as delivery?

Independent and assisted successes both count, regardless of how much code the cloud agent added. **55 of the 57 tasks without a native pass still contributed code.** Of the remaining two tasks, one was partially completed and one failed to reach the local model server. The lowest measurable retention was about one fifth of the local work.

In the 23 batches with delivery classifications (94 tasks), **14/94** succeeded independently with zero cloud code edits, while 51 native passes still received cloud edits or follow-up checks. Twelve batches lacked delivery classifications. The review reconstructed them from reports, task records and Git history. Some outcomes could only be inferred from the narrative or the committed changes. The [batch breakdown](../../../benchmarks/real-world.md) marks these retrospective counts.

Line counts changed over time. Most early batches counted passing tasks. The two `Old` batches included all output, and `v0.3.0` included about 2,000 lines of UI code checked only by lint. The first task in `v0.6.0` added no lines and lacked an engine record. From `v0.8.0` onward, and for backfilled batches, the reports estimate how many local additions survived into verified delivery regardless of native status. Tool counts include failed attempts and early trials.

## What worked

- **Scale.** The reports record more than 73,900 lines across 35 batches and over 11,330 tool calls.
- **Work split by layer.** One batch delivered more than 10,000 lines across 8 tasks.
- **Turnaround.** Most tasks in the 35B and 30B runs took minutes. These were uncontrolled observations.
- **Follow-up work.** Local models often addressed review feedback on a subsequent attempt or continuation.

## Limitations

- **Passing tests can miss bugs.** The tests sometimes repeated an implementation error.
- **Verification can stop early.** Formatting or environment failures can mask test results.
- **Complex tasks can exhaust the tool budget.** Some ran out even with 120 calls.
- **Net savings can be hard to isolate.** The same session often included planning and review.

## Reports by batch

The delivery rate column below counts tasks whose local code reached a verified delivery (including cloud fixes; the first `12` batches marked `†` are retrospective counts). Follow the stack link or see At a glance above for native `success` pass rates.

| Date | Version | Stack and report | Cloud agent | Host / engine / model | Delivery rate | Finding |
| --- | --- | --- | --- | --- | --- | --- |
| Unrecorded | `Old` | [Python / Flutter / Go cross-platform app](2026-12-03-old-python-flutter-go.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3`† | About 1,200 lines (18.0k equivalent tokens). Polling and takeover offset the savings. |
| Unrecorded | `Old` | [Next.js / TypeScript full-stack web app](2026-12-03-old-nextjs-typescript.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `7/7`† | Over 1,300 lines (19.5k equivalent tokens). About 11.5k remained after delegation overhead alone. Cloud usage was higher once fixes were included. |
| 2026-12-02 | `v0.1.0` | [Rust / Tauri / Svelte desktop app](2026-12-02-v0.1.0-rust-tauri-svelte.md) | `—` | `win-5060ti` / `strata` / `flash-next-iq3s` | `7/7`† | +1,102 lines (16.5k equivalent tokens), 79%–99% cache hits. A system API blocked verification. |
| 2026-12-02 | `v0.1.0` | [Go / Flutter / Python cross-platform app](2026-12-02-v0.1.0-go-flutter-python.md) | `Antigravity / Gemini 4 Hydrogen` | `win-5060ti` / `strata` / `flash-next-iq3s` | `1/1` | A deployment script retained +234 lines (3.5k equivalent tokens). The verification command did not cover the script. |
| 2026-12-03 | `v0.1.0` | [Rust / Tauri / Svelte desktop app](2026-12-03-v0.1.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3`† | +767 lines (11.5k equivalent tokens). Frontend work was quick, while Rust reasoning took nearly 20 minutes. |
| 2026-12-04 | `v0.1.0` | [Rust / Tauri / Windows Service desktop app](2026-12-04-v0.1.0-rust-tauri-windows-service.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `11/11`† | +1,910 lines (28.7k equivalent tokens). All tasks passed with test-driven development and continuations. Cache hits ranged from 80% to 99%. |
| 2026-12-07 | `v0.2.0` | [Vue 3 / TypeScript / Vite web app with Playwright E2E](2026-12-07-v0.2.0-vue-typescript.md) | `Codex / gpt-6.2-sol (High)` | `win-5090` / `strata` / `flash-next-iq3s` | `3/3`† | Eight rounds produced +1,880 lines (28.2k equivalent tokens) for the main delivery. Cache hits were 93%–100%. Cloud review and acceptance were costly. |
| 2026-12-09 | `v0.3.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-09-v0.3.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `strata` / `qwen4-gsq-iq3s` | `14/14`† | Strata with a 35B model produced +5,076 passing lines (76.1k equivalent tokens). All 11 backend tasks passed (+3,083). Two UI tasks passed lint only. |
| 2026-12-09 | `v0.4.0` | [Rust / Tauri / Svelte desktop app](2026-12-09-v0.4.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `6/6`† | Basalt with NVFP4 produced +1,488 passing lines (22.3k equivalent tokens). Each task took 30s–1m07s. |
| 2026-12-10 | `v0.4.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-10-v0.4.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `20/20`† | Basalt changed from 0.7.1 to 0.7.2. Passing tasks produced +3,938 lines (59.1k equivalent tokens). Five of 20 needed no fixes (+1,660). Seven hit the limit. |
| 2026-12-11 | `v0.5.1` | [Rust / Tauri / Svelte desktop app](2026-12-11-v0.5.1-rust-tauri-svelte.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5`† | +845 passing lines (12.7k equivalent tokens). Another task’s code was accepted in full after a shell escaping failure. Cache hits were 85%–93%. |
| 2026-12-07–12 | `v0.6.0` | [Rust / Tokio MCP server](2026-12-12-v0.6.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `10/10`† | +1,144 passing lines (17.2k equivalent tokens). All 3 tasks with a 120-call budget passed. Formatting or tool limits stopped most other failures. |
| 2026-12-12 | `v0.7.0` | [Rust / Tauri / vanilla JS desktop app](2026-12-12-v0.7.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `7/7` | +1,651 retained lines (24.8k equivalent tokens). One interruption had no recorded cause. |
| 2026-12-13 | `v0.7.0` | [Rust / Tokio MCP server](2026-12-13-v0.7.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5`† | +200 passing lines (3.0k equivalent tokens) and another +1,987 retained after fixes. Formatting stopped 3 tasks and tests failed on 2. |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-14-v0.8.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | About +321 retained lines (4.8k equivalent tokens). Concurrent cloud edits caused verification to fail. |
| 2026-12-14–15 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-14-v0.8.0-vue-aspnetcore-2.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/5` | +2,300 retained lines (34.5k equivalent tokens). All five tasks needed cloud fixes. |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / PrimeVue web app](2026-12-14-v0.8.0-vue-primevue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | About +1,560 retained lines (23.4k equivalent tokens). Review found 9 functional issues after verification passed. |
| 2026-12-14 | `v0.8.0` | [.NET / EF Core / Vue 3 full-stack app](2026-12-14-v0.8.0-dotnet-vue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/6` | About +3,680 retained lines (55.2k equivalent tokens). Four implementation errors and two tool budget limits. |
| 2026-12-14 | `v0.9.0` | [Go / Python / Next.js / Flutter full-stack app](2026-12-14-v0.9.0-go-python-nextjs-flutter.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | +10,310 retained lines (155k equivalent tokens). Six tasks needed no cloud code changes. |
| 2026-12-15 | `v0.10.0` | [Rust / Tauri / Svelte desktop app](2026-12-15-v0.10.0-rust-tauri-svelte.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | +2,593 retained lines (38.9k equivalent tokens). Six tasks needed minor cloud changes. |
| 2026-12-15 | `v0.11.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-15-v0.11.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `4/4` | About +1,442 retained lines (21.6k equivalent tokens). Environment blocked three tasks; all shipped after fixes. |
| 2026-12-16 | `v0.12.0` | [Go / Python / Next.js / Flutter full-stack app](2026-12-16-v0.12.0-go-python-nextjs-flutter.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `2/2` | +2,073 retained lines (31.1k equivalent tokens). Single-round completion with 99.0% retention. |
| 2026-12-16 | `v0.12.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-16-v0.12.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `3/3` | About +1,077 retained lines (16.2k equivalent tokens). Cancelled frontend task still retained +640 lines. |
| 2026-12-17 | `v0.12.0` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-17-v0.12.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | About +11 retained lines (0.2k equivalent tokens). Deployment scripts rewritten and integrated by the cloud. |
| 2026-12-16–18 | `v0.12.0` | [.NET / EF Core / Vue 3 full-stack app](2026-12-18-v0.12.0-dotnet-vue.md) | `Antigravity` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/5` | +4,383 retained lines (65.7k equivalent tokens). Backend kept 99%; frontend aligned after tuning. |
| 2026-12-17–20 | `v0.12.1` | [Rust / Tokio / Python MCP server app](2026-12-20-v0.12.1-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5, Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `6/7` | +1,333 retained lines (20.0k equivalent tokens). One task failed to connect; six reached delivery. |
| 2026-12-20 | `v0.12.1` | [Astro / TypeScript / Python web app](2026-12-20-v0.12.1-astro-typescript-python.md) | `Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `3/3` | About +3,215 retained lines (48.2k equivalent tokens). Exporter and site components shipped after fixes. |
| 2026-12-18–21 | `v0.12.0` | [Vue 3 / TypeScript / PrimeVue web app](2026-12-21-v0.12.0-vue-primevue.md) | `Antigravity / Gemini Hydrogen (High)` | `win-5090` / `basalt` / `qwen4-nvfp4` | `3/3` | +909 retained lines (13.6k equivalent tokens). Three-stage split achieved 86% retention. |
| 2026-12-21 | `v0.12.1` | [Markdown / Python / Astro / TypeScript docs and tests](2026-12-21-v0.12.1-markdown-python-typescript.md) | `Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5` | +1,828 retained lines (27.4k equivalent tokens). Translations all passed initially; tests passed after fixes. |
| 2026-12-21–22 | `v0.14.0` | [Rust / Tokio / Astro MCP server app](2026-12-22-v0.14.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | About +3,573 retained lines (53.6k equivalent tokens). Three hit tool limits and two failed only on formatting. |
| 2026-12-22 | `v0.16.1` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-22-v0.16.1-vue-aspnetcore.md) | `Codex / GPT-6.3 Astra` | `win-5090` / `basalt` / `muse-glimmer-nvfp4` | `7/7` | About +6,452+ retained lines (96.8k equivalent tokens). Three backend tasks hit limits; frontend tasks retained over 90%. |
| 2026-12-22 | `v0.16.1` | [Rust / Tauri / vanilla JS desktop app](2026-12-22-v0.16.1-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.6` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `1/1` | +642 retained lines (9.6k equivalent tokens). Rate-limit logic and UI tests shipped after cloud edits. |
| 2026-12-22 | `v0.16.1` | [Astro / TypeScript web app](2026-12-22-v0.16.1-astro-typescript.md) | `Antigravity / Gemini Hydrogen (High)` | `win-5060ti` / `basalt` / `mistral-5-nano-preview-mxfp4` | `2/2` | +991 retained lines (14.9k equivalent tokens). Both passed in one round with 99.6% retention. |
| 2026-12-23 | `v0.16.1` | [Python / Astro / TypeScript bilingual web app and pipeline](2026-12-23-v0.16.1-python-astro-typescript.md) | `Antigravity` | `win-5060ti` / `basalt` / `mistral-5-nano-preview-mxfp4` | `4/4` | +1,973 retained lines (29.6k equivalent tokens), 6.0% handoff ratio; two tasks hit the 120-call cap. |
| 2026-12-23 | `v0.16.1` | [Vue 3 / TypeScript / ASP.NET Core full-stack web app](2026-12-23-v0.16.1-vue-aspnetcore.md) | `Codex / GPT-6` | `win-5090` / `basalt` / `muse-glimmer-nvfp4` | `2/2` | +507 retained lines (7.6k equivalent tokens), 42.6% handoff ratio; mockup layout was uncovered and rewritten in the UI. |
