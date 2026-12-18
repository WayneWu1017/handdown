# What made it into real projects?

[Benchmarks](../benchmarks.md) · [Batch data](data/field-tests.json) · [Field report index](../reports/field/README.md)

Across **20 batches and 131 tasks** through v0.10.0, handdown reported `success` on **93 tasks (71.0%)**. The final delivery kept some local work on **130 tasks (99.2%)**. A developer deciding how much review to budget should look at both numbers.

In the [last desktop batch](../reports/field/2026-12-15-v0.10.0-rust-tauri-svelte.md), seven of eight tasks returned success. Only **two** reached delivery without cloud edits. The cloud agent fixed four functional problems and made two layout adjustments. One task passed verification even though review later found four reproducible bugs.

## Find a similar workload

Every row links to an original report in Traditional Chinese. **Passed** counts native successes. Each row covers one batch, including any continuations grouped into the same task by the report author.

### Rust desktop applications

| Build | Workload | Passed | What to look for |
| --- | --- | ---: | --- |
| 0.1.0 | [Tauri and Svelte, Dec 2](../reports/field/2026-12-02-v0.1.0-rust-tauri-svelte.md) | 4/7 | System API verification was difficult to automate. |
| 0.1.0 | [Tauri and Svelte, Dec 3](../reports/field/2026-12-03-v0.1.0-rust-tauri-svelte.md) | 3/3 | Rust reasoning took much longer than frontend work. |
| 0.1.0 | [Windows service](../reports/field/2026-12-04-v0.1.0-rust-tauri-windows-service.md) | 11/11 | Tests and follow-up instructions helped finish the work. |
| 0.3.0 | [Backend and vanilla frontend](../reports/field/2026-12-09-v0.3.0-rust-tauri-vanilla.md) | 13/14 | All 11 backend tasks passed. Two UI tasks had only lint checks. |
| 0.4.0 | [Tauri and Svelte](../reports/field/2026-12-09-v0.4.0-rust-tauri-svelte.md) | 5/6 | A switch to Basalt and NVFP4 changed several variables at once. |
| 0.4.0 | [Multi-view desktop UI](../reports/field/2026-12-10-v0.4.0-rust-tauri-vanilla.md) | 13/20 | Seven tasks exhausted their tool budgets. Splitting related views helped. |
| 0.5.1 | [Tauri and Svelte](../reports/field/2026-12-11-v0.5.1-rust-tauri-svelte.md) | 4/5 | A command escaping problem masked usable code. |
| 0.7.0 | [Vanilla frontend](../reports/field/2026-12-12-v0.7.0-rust-tauri-vanilla.md) | 6/7 | One task stopped for an unknown reason. |
| 0.10.0 | [Process monitoring](../reports/field/2026-12-15-v0.10.0-rust-tauri-svelte.md) | 7/8 | Review caught non-ASCII filename and attribution bugs. |

### Web applications and APIs

| Build | Workload | Passed | What to look for |
| --- | --- | ---: | --- |
| Unversioned | [Next.js and TypeScript](../reports/field/2026-12-03-old-nextjs-typescript.md) | 3/7 | Cloud repairs offset savings from code generation. |
| 0.2.0 | [Vue, Vite and Playwright](../reports/field/2026-12-07-v0.2.0-vue-typescript.md) | 3/3 | Successful checks still required expensive review. |
| 0.8.0 | [Vue and ASP.NET Core, first batch](../reports/field/2026-12-14-v0.8.0-vue-aspnetcore.md) | 0/1 | Concurrent cloud edits conflicted with local changes. |
| 0.8.0 | [Vue and ASP.NET Core, second batch](../reports/field/2026-12-14-v0.8.0-vue-aspnetcore-2.md) | 4/5 | All five deliveries needed cloud edits. |
| 0.8.0 | [PrimeVue](../reports/field/2026-12-14-v0.8.0-vue-primevue.md) | 1/1 | Review found nine functional issues after static checks passed. |
| 0.8.0 | [.NET, EF Core and Vue](../reports/field/2026-12-14-v0.8.0-dotnet-vue.md) | 1/6 | Import logic and its tests shared an incorrect assumption. |

### Cross-platform features and developer tools

| Build | Workload | Passed | What to look for |
| --- | --- | ---: | --- |
| Unversioned | [Python, Flutter and Go](../reports/field/2026-12-03-old-python-flutter-go.md) | 1/3 | Polling and cloud takeovers consumed the expected savings. |
| 0.1.0 | [Go, Flutter and Python](../reports/field/2026-12-02-v0.1.0-go-flutter-python.md) | 1/1 | The verification command skipped the deployment script. |
| 0.6.0 | [Rust and Tokio MCP server](../reports/field/2026-12-12-v0.6.0-rust-tokio-mcp.md) | 5/10 | Formatting and tool limits interrupted verification. |
| 0.7.0 | [Rust MCP server with screen checks](../reports/field/2026-12-13-v0.7.0-rust-tokio-mcp.md) | 1/5 | Compilation checks missed test failures and incomplete wiring. |
| 0.9.0 | [Go, Python, Next.js and Flutter](../reports/field/2026-12-14-v0.9.0-go-python-nextjs-flutter.md) | 7/8 | Six tasks needed no cloud edits. The cloud agent still requested fixes from the local model. |

## How much work moved off the cloud?

The reports attribute roughly **43,400 lines of code and tests** and **6,183+ tool calls** to the local model. Early batches count written lines differently from later estimates of lines retained. For 12 batches without a delivery summary, the authors reconstructed outcomes from reports, task records and commit history. These figures describe activity, with no cloud-only baseline.

For cloud usage, use the [paired experiments](cloud-savings.md). For deciding what to test before accepting a change, see the [failure cases](failure-analysis.md).
