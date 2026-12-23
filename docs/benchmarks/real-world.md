# What made it into real projects?

[Benchmarks](../benchmarks.md) · [Batch data](data/field-tests.json) · [Field report index](../reports/en/field/README.md)

Across **35 batches and 188 tasks** through v0.16.1, handdown returned `success` on **131 tasks (69.7%)**. Of the 57 tasks that ended with another status, **55 still contributed local code to a verified delivery**. That brings the total to **186/188 (98.9%)**. Of the remaining two tasks, one was a [partially completed UI change](../reports/en/field/2026-12-14-v0.8.0-dotnet-vue.md) and one [failed to reach the local model server](../reports/en/field/2026-12-20-v0.12.1-rust-tokio-mcp.md).

## What happened after verification?

Twenty-three reports tracked both the native status and how the work reached delivery. Of the 29 tasks without a native pass in these reports, **27 shipped with cloud help**. Even among the 65 native passes, 51 needed help before delivery.

| Native status | Delivered independently | Delivered with cloud help | Partially complete | Failed | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| `success` | 14 | 51 | 0 | 0 | 65 |
| Other status | 0 | 27 | 1 | 1 | 29 |
| **Total** | **14** | **78** | **1** | **1** | **94** |

The [field review](../reports/en/field/README.md) reconstructed delivery for the other 12 batches from reports, task records and commit history. All 94 tasks contributed code, including 28 without a native pass. The review could not reliably separate independent and assisted deliveries for these batches.

In the [last desktop batch](../reports/en/field/2026-12-15-v0.10.0-rust-tauri-svelte.md), seven of eight tasks returned `success`. All eight reached delivery, six with cloud edits. One passed verification even though review later found four reproducible bugs.

## Find a similar workload

Each row covers one batch. All three fractions use the same task count. **Native pass** counts `success` results. **Delivered** counts verified deliveries that retained local code. **With help** is the subset of deliveries that required cloud fixes, integration or additional verification. A task can appear in all three columns.

**†** marks a retrospective delivery count. **—** means the report lacks a separate count for cloud help. Each workload links to the full English report. The language switch opens the original Traditional Chinese version.

### Rust desktop applications

| Build | Workload | Native pass | Delivered | With help | What to look for |
| --- | --- | ---: | ---: | ---: | --- |
| 0.1.0 | [Tauri and Svelte, Dec 2](../reports/en/field/2026-12-02-v0.1.0-rust-tauri-svelte.md) | 4/7 | 7/7† | — | System API verification was difficult to automate. |
| 0.1.0 | [Tauri and Svelte, Dec 3](../reports/en/field/2026-12-03-v0.1.0-rust-tauri-svelte.md) | 3/3 | 3/3† | — | Rust reasoning took much longer than frontend work. |
| 0.1.0 | [Windows service](../reports/en/field/2026-12-04-v0.1.0-rust-tauri-windows-service.md) | 11/11 | 11/11† | — | Tests and follow-up instructions helped finish the work. |
| 0.3.0 | [Backend and vanilla frontend](../reports/en/field/2026-12-09-v0.3.0-rust-tauri-vanilla.md) | 13/14 | 14/14† | — | All 11 backend tasks passed. Two UI tasks had only lint checks. |
| 0.4.0 | [Tauri and Svelte](../reports/en/field/2026-12-09-v0.4.0-rust-tauri-svelte.md) | 5/6 | 6/6† | — | A switch to Basalt and NVFP4 changed several variables at once. |
| 0.4.0 | [Multi-view desktop UI](../reports/en/field/2026-12-10-v0.4.0-rust-tauri-vanilla.md) | 13/20 | 20/20† | — | Seven tasks exhausted their tool budgets. All seven contributed code to delivery. |
| 0.5.1 | [Tauri and Svelte](../reports/en/field/2026-12-11-v0.5.1-rust-tauri-svelte.md) | 4/5 | 5/5† | — | A command escaping problem masked usable code. |
| 0.7.0 | [Vanilla frontend](../reports/en/field/2026-12-12-v0.7.0-rust-tauri-vanilla.md) | 6/7 | 7/7 | 4/7 | One task stopped for an unknown reason. |
| 0.10.0 | [Process monitoring](../reports/en/field/2026-12-15-v0.10.0-rust-tauri-svelte.md) | 7/8 | 8/8 | 6/8 | Review caught non-ASCII filename and attribution bugs. |
| 0.16.1 | [Tauri and vanilla JS, 0.16.1](../reports/en/field/2026-12-22-v0.16.1-rust-tauri-vanilla.md) | 0/1 | 1/1 | 1/1 | Rate-limit logic and UI tests needed fixes after verification failed. |

### Web applications and APIs

| Build | Workload | Native pass | Delivered | With help | What to look for |
| --- | --- | ---: | ---: | ---: | --- |
| Unversioned | [Next.js and TypeScript](../reports/en/field/2026-12-03-old-nextjs-typescript.md) | 3/7 | 7/7† | — | Cloud repairs offset savings from code generation. |
| 0.2.0 | [Vue, Vite and Playwright](../reports/en/field/2026-12-07-v0.2.0-vue-typescript.md) | 3/3 | 3/3† | — | Successful checks still required expensive review. |
| 0.8.0 | [Vue and ASP.NET Core, first batch](../reports/en/field/2026-12-14-v0.8.0-vue-aspnetcore.md) | 0/1 | 1/1 | 1/1 | Concurrent edits broke verification. The cloud agent repaired the form and finished the device integration and tests. |
| 0.8.0 | [Vue and ASP.NET Core, second batch](../reports/en/field/2026-12-14-v0.8.0-vue-aspnetcore-2.md) | 4/5 | 5/5 | 5/5 | All five deliveries needed cloud edits. |
| 0.8.0 | [PrimeVue](../reports/en/field/2026-12-14-v0.8.0-vue-primevue.md) | 1/1 | 1/1 | 1/1 | Review found nine functional issues after static checks passed. |
| 0.8.0 | [.NET, EF Core and Vue](../reports/en/field/2026-12-14-v0.8.0-dotnet-vue.md) | 1/6 | 5/6 | 5/6 | Four of five tasks without a native pass shipped after repairs. One UI change stayed unverified. |
| 0.11.0 | [Vue and ASP.NET Core, 0.11.0](../reports/en/field/2026-12-15-v0.11.0-vue-aspnetcore.md) | 0/4 | 4/4 | 4/4 | Environment issues blocked three tasks and the fourth hit the tool limit; all four reached delivery after repairs. |
| 0.12.0 | [Vue and ASP.NET Core, 0.12.0 Dec 16](../reports/en/field/2026-12-16-v0.12.0-vue-aspnetcore.md) | 2/3 | 3/3 | 3/3 | Cancelled frontend task still retained +640 lines in the final delivery. |
| 0.12.0 | [Vue and ASP.NET Core, 0.12.0 Dec 17](../reports/en/field/2026-12-17-v0.12.0-vue-aspnetcore.md) | 1/1 | 1/1 | 1/1 | Deployment scripts were largely rewritten during cloud integration. |
| 0.12.0 | [.NET, EF Core and Vue, second batch](../reports/en/field/2026-12-18-v0.12.0-dotnet-vue.md) | 5/5 | 5/5 | 5/5 | Backend tasks retained 99%. Frontend needed alignment with an isolated prototype. |
| 0.12.0 | [Vue and PrimeVue, three-stage split](../reports/en/field/2026-12-21-v0.12.0-vue-primevue.md) | 3/3 | 3/3 | 3/3 | Splitting types, child components and page wiring retained 86%. |
| 0.12.1 | [Astro, TypeScript and Python web app](../reports/en/field/2026-12-20-v0.12.1-astro-typescript-python.md) | 3/3 | 3/3 | 3/3 | Built site pages and export scripts with cloud fixes during parallel work. |
| 0.16.1 | [Vue and ASP.NET Core, 0.16.1](../reports/en/field/2026-12-22-v0.16.1-vue-aspnetcore.md) | 6/7 | 7/7 | 7/7 | First use of Muse-Glimmer 30B; three backend tasks hit 120-call limits and frontend views needed browser fixes. |
| 0.16.1 | [Astro and TypeScript web app](../reports/en/field/2026-12-22-v0.16.1-astro-typescript.md) | 2/2 | 2/2 | 1/2 | First use of Mistral-5-Nano MXFP4; both tasks passed in one round with 99.6% retention. |
| 0.16.1 | [Python, Astro and TypeScript web pipeline](../reports/en/field/2026-12-23-v0.16.1-python-astro-typescript.md) | 2/4 | 4/4 | 4/4 | Two tasks hit the 120-call limit and desktop table clipping needed cloud UI edits (`+1,973` retained, `6.0%` handoff). |
| 0.16.1 | [Vue and ASP.NET Core, Dec 23](../reports/en/field/2026-12-23-v0.16.1-vue-aspnetcore.md) | 2/2 | 2/2 | 2/2 | Backend retained 88.7%, while uncovered UI layout specs led to cloud rewrites (`+507` retained, `42.6%` handoff). |

### Cross-platform features and developer tools

| Build | Workload | Native pass | Delivered | With help | What to look for |
| --- | --- | ---: | ---: | ---: | --- |
| Unversioned | [Python, Flutter and Go](../reports/en/field/2026-12-03-old-python-flutter-go.md) | 1/3 | 3/3† | — | Polling and cloud takeovers consumed the expected savings. |
| 0.1.0 | [Go, Flutter and Python](../reports/en/field/2026-12-02-v0.1.0-go-flutter-python.md) | 1/1 | 1/1 | 1/1 | The verification command skipped the deployment script. |
| 0.6.0 | [Rust and Tokio MCP server](../reports/en/field/2026-12-12-v0.6.0-rust-tokio-mcp.md) | 5/10 | 10/10† | — | Formatting and tool limits interrupted verification. |
| 0.7.0 | [Rust MCP server with screen checks](../reports/en/field/2026-12-13-v0.7.0-rust-tokio-mcp.md) | 1/5 | 5/5† | — | Compilation checks missed test failures and incomplete wiring. |
| 0.9.0 | [Go, Python, Next.js and Flutter](../reports/en/field/2026-12-14-v0.9.0-go-python-nextjs-flutter.md) | 7/8 | 8/8 | 2/8 | Six tasks needed no cloud edits. The cloud agent still requested fixes from the local model. |
| 0.12.0 | [Go, Python, Next.js and Flutter, second batch](../reports/en/field/2026-12-16-v0.12.0-go-python-nextjs-flutter.md) | 2/2 | 2/2 | 2/2 | Single-round completion with 99.0% retention; CI caught a Python 3.11 class-ordering error. |
| 0.12.1 | [Rust and Tokio MCP server, 0.12.1](../reports/en/field/2026-12-20-v0.12.1-rust-tokio-mcp.md) | 2/7 | 6/7 | 6/7 | One task could not reach the model server. The other six contributed retained code. |
| 0.12.1 | [Markdown, Python and TypeScript docs](../reports/en/field/2026-12-21-v0.12.1-markdown-python-typescript.md) | 4/5 | 5/5 | 5/5 | All four translation tasks passed initially; the test script failed locally and passed after fixes. |
| 0.14.0 | [Rust, Tokio and Astro MCP server](../reports/en/field/2026-12-22-v0.14.0-rust-tokio-mcp.md) | 4/8 | 8/8 | 6/8 | Three tasks hit tool limits and two failed only on formatting; estimated 96% retention. |

## How much work moved off the cloud?

The reports attribute roughly **73,900 lines of code and tests** and **11,330+ tool calls** to the local model. Early batches count written lines differently from later estimates of lines retained. These figures describe activity, with no cloud-only baseline.

For cloud usage, use the [paired experiments](cloud-savings.md). For deciding what to test before accepting a change, see the [failure cases](failure-analysis.md).
