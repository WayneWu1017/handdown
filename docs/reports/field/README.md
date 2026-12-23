# handdown 實測報告總覽

[English](../en/field/README.md) | **繁體中文**

[Field results in English](../../benchmarks/real-world.md)

本文件彙整 `handdown`（原名 llm-bridge）在各類技術棧實測的累積效益與已知限制（機台規格見 [hardware-profiles.md](../hardware-profiles.md)）。內容僅收錄客觀實測結果，專案資訊均已去識別化。

## 一眼看懂效益（At a Glance）

| 指標 | 累計實測結果 |
| --- | --- |
| 累計實測批次 | `35` 批（最新版本 `v0.16.1`；`strata` `8` 批、`basalt` `27` 批） |
| 獨立通過率（原生 `success`） | 全體 `131/188`（`69.7%`）；分引擎：`strata` `39/49`（`79.6%`）、`basalt` `92/139`（`66.2%`） |
| 協作通過率（地端程式碼有進入交付） | 全體 `186/188`（`98.9%`）；分引擎：`strata` `49/49`、`basalt` `137/139` |
| 地端累計產出 | 約 `73,900+` 行程式碼與測試（吸收 `11,330+` 次地端 tool calls） |
| 粗估移轉量（毛額） | 約 `1,108.6k` output tokens（`strata` `202.0k` / `basalt` `906.6k`；地端行數 × `15`）。**不等於淨省**：未扣除雲端的規格撰寫、審查與接手開銷，例如 `v0.2.0` 批次扣除後為 `-18.3k` |
| Prompt Cache 命中率 | `50%–100%`（有量測批次；低於 `79%` 的只有少數任務；排除 `1` 筆 `0%` 單輪連線冒煙測試） |

獨立通過率（原生 `success`）指地端任務在未經雲端介入接手前即自行通過驗證；在有區分交付分類的 `23` 批（`94` 項任務）中，雲端零改碼的「獨立成功」為 `14/94`，另有 `51` 項原生 `success` 審查後仍經雲端微調或補驗；前 `12` 批（`94` 項任務）當時未區分是否經雲端微調。協作通過率 =（獨立成功 + 協作成功）／任務數：地端寫的程式碼有進入通過驗證的最終交付，**不論雲端補了多少，不代表地端能獨力完成**。唯二不算的是 `1` 個部分完成的任務與 `1` 個連線失敗未啟動的任務。前 `12` 批當時沒有做交付分類，這裡是事後依報告、任務紀錄與 git 補判，部分任務只能依報告敘述或提交內容推定；量得到保留比例的任務裡，最低的只留下約兩成。

行數的算法各批不完全相同：多數只計通過的任務；兩個 `Old` 批次計全部產出（含未通過任務）；`v0.3.0` 批次含約 `2,000` 行只通過靜態 lint 的介面程式；`v0.6.0` 批次首項 `+0` 行任務未記錄引擎。`v0.8.0` 以後的批次與本次補匯出的批次，只計最終交付中留存的地端新增行（估計值），與原生通過與否無關。通過率一律指原生 `success`。tool calls 次數含未通過任務與早期試作。

## 整體效益

- **地端有效產出逾 7.39 萬行**：35 批共 11,330+ 次 tool calls。
- **大功能可分層委派**：單批 8 任務交付逾萬行。
- **35B／30B 批次多數分鐘內完成**（非對照測試）。
- **接續任務助收尾**：審查意見與續做多能完成交付。

## 已知缺點

- **通過驗證不等於正確**：地端測試可能跟著寫錯。
- **格式檢查或環境指令會遮蔽驗收結果**。
- **多檔任務易撞工具上限**：120 步仍有用盡。
- **混合作業難拆算淨省**：規劃與審查同一對話。

## 歷次實測報告

下表列示各批**協作通過率**（地端程式碼進入最終通過驗證交付的任務比例，含雲端補修；前 `12` 批標記 `†` 為事後補判）。各批原生 `success` 通過率見個別報告與上方總覽。

| 日期 | 版本 | 技術棧（報告連結） | 雲端 | 推論機 / 引擎 / 模型 | 協作通過率 | 一句話摘要 |
| --- | --- | --- | --- | --- | --- | --- |
| 未記錄 | `Old` | [Python / Flutter / Go 跨端應用](2026-12-03-old-python-flutter-go.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3`† | 產出約 `1,200` 行（移轉約 `18.0k` tok），等待輪詢與接手抵銷淨省 |
| 未記錄 | `Old` | [Next.js / TypeScript 全端網頁](2026-12-03-old-nextjs-typescript.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `7/7`† | 產出 `1,300+` 行（移轉約 `19.5k` tok，只扣委派開銷約 `11.5k`），計入接手修補則雲端消耗更高 |
| 2026-12-02 | `v0.1.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-02-v0.1.0-rust-tauri-svelte.md) | `—` | `win-5060ti` / `strata` / `flash-next-iq3s` | `7/7`† | 有效產出 `+1,102` 行（移轉約 `16.5k` tok），快取 `79%–99%`，系統 API 驗證受阻 |
| 2026-12-02 | `v0.1.0` | [Go / Flutter / Python 跨端應用](2026-12-02-v0.1.0-go-flutter-python.md) | `Antigravity / Gemini 4 Hydrogen` | `win-5060ti` / `strata` / `flash-next-iq3s` | `1/1` | 部署腳本保留 `+234` 行（移轉約 `3.5k` tok），驗證指令未涵蓋腳本 |
| 2026-12-03 | `v0.1.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-03-v0.1.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3`† | 產出 `+767` 行（移轉約 `11.5k` tok），前端極快但 Rust 推理耗時近 20 分鐘 |
| 2026-12-04 | `v0.1.0` | [Rust / Tauri / Windows Service 桌面應用](2026-12-04-v0.1.0-rust-tauri-windows-service.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `11/11`† | 產出 `+1,910` 行（移轉約 `28.7k` tok），TDD 搭接續機制全過，快取 `80%–99%` |
| 2026-12-07 | `v0.2.0` | [Vue 3 / TypeScript / Vite 網頁應用（含 Playwright E2E）](2026-12-07-v0.2.0-vue-typescript.md) | `Codex / gpt-6.2-sol (High)` | `win-5090` / `strata` / `flash-next-iq3s` | `3/3`† | 主交付 `8` 輪產出 `+1,880` 行（移轉約 `28.2k` tok），快取 `93%–100%`，雲端審查驗收開銷較高 |
| 2026-12-09 | `v0.3.0` | [Rust / Tauri / 原生前端桌面應用](2026-12-09-v0.3.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `strata` / `qwen4-gsq-iq3s` | `14/14`† | 改用 Strata 搭 35B 模型，通過 `+5,076` 行（移轉約 `76.1k` tok；純後端 `11/11` `+3,083`），`2` 項 UI 僅過 lint |
| 2026-12-09 | `v0.4.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-09-v0.4.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `6/6`† | 改用 Basalt 引擎與 NVFP4，通過 `+1,488` 行（移轉約 `22.3k` tok），單任務僅 `30s–1m07s` |
| 2026-12-10 | `v0.4.0` | [Rust / Tauri / 原生前端桌面應用](2026-12-10-v0.4.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `20/20`† | 改用 Basalt（跨 `0.7.1→0.7.2`），通過 `+3,938` 行（移轉約 `59.1k` tok；無補修 `5/20` `+1,660`），`7` 項撞上限 |
| 2026-12-11 | `v0.5.1` | [Rust / Tauri / Svelte 桌面應用](2026-12-11-v0.5.1-rust-tauri-svelte.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5`† | 通過 `+845` 行（移轉約 `12.7k` tok；另 `1` 項指令跳脫失敗但程式碼全數採納），快取 `85%–93%` |
| 2026-12-07–12 | `v0.6.0` | [Rust / Tokio MCP 伺服器應用](2026-12-12-v0.6.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `10/10`† | 通過 `+1,144` 行（移轉約 `17.2k` tok），`120` 步上限 `3/3` 全過，其餘多停於格式檢查或上限 |
| 2026-12-12 | `v0.7.0` | [Rust / Tauri / 原生前端桌面應用](2026-12-12-v0.7.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `7/7` | 保留 `+1,651` 行（移轉約 `24.8k` tok），`1` 項任務中斷原因未知 |
| 2026-12-13 | `v0.7.0` | [Rust / Tokio MCP 伺服器應用](2026-12-13-v0.7.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5`† | 通過 `+200` 行（移轉約 `3.0k` tok；其餘 `+1,987` 行經補修留用），`3` 項停於格式檢查、`2` 項測試失敗 |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-14-v0.8.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | 保留約 `+321` 行（移轉約 `4.8k` tok），與雲端並行改檔造成驗證失敗 |
| 2026-12-14–15 | `v0.8.0` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-14-v0.8.0-vue-aspnetcore-2.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/5` | 保留 `+2,300` 行（移轉約 `34.5k` tok），五項都經雲端補修 |
| 2026-12-14 | `v0.8.0` | [Vue 3 / TypeScript / PrimeVue 網頁應用](2026-12-14-v0.8.0-vue-primevue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | 保留約 `+1,560` 行（移轉約 `23.4k` tok），通過驗證仍有 `9` 項功能問題 |
| 2026-12-14 | `v0.8.0` | [.NET / EF Core / Vue 3 全端應用](2026-12-14-v0.8.0-dotnet-vue.md) | `Claude Code / Claude Sonnet 5.5` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/6` | 保留約 `+3,680` 行（移轉約 `55.2k` tok），`4` 次實作錯誤、`2` 次撞上限 |
| 2026-12-14 | `v0.9.0` | [Go / Python / Next.js / Flutter 全端應用](2026-12-14-v0.9.0-go-python-nextjs-flutter.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | 保留 `+10,310` 行（移轉約 `155k` tok），`6` 項雲端未改碼 |
| 2026-12-15 | `v0.10.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-15-v0.10.0-rust-tauri-svelte.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | 保留 `+2,593` 行（移轉約 `38.9k` tok），`6` 項經雲端小修 |
| 2026-12-15 | `v0.11.0` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-15-v0.11.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `4/4` | 保留約 `+1,442` 行（移轉約 `21.6k` tok），`3` 項受環境阻擋、全數補修交付 |
| 2026-12-16 | `v0.12.0` | [Go / Python / Next.js / Flutter 全端應用](2026-12-16-v0.12.0-go-python-nextjs-flutter.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `2/2` | 保留 `+2,073` 行（移轉約 `31.1k` tok），單輪完成且留存率 `99.0%` |
| 2026-12-16 | `v0.12.0` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-16-v0.12.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `3/3` | 保留約 `+1,077` 行（移轉約 `16.2k` tok），前端取消後仍留存 `+640` 行 |
| 2026-12-17 | `v0.12.0` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-17-v0.12.0-vue-aspnetcore.md) | `Codex TUI / gpt-6.3-astra` | `win-5090` / `basalt` / `qwen4-nvfp4` | `1/1` | 保留約 `+11` 行（移轉約 `0.2k` tok），部署腳本經雲端重寫整合 |
| 2026-12-16–18 | `v0.12.0` | [.NET / EF Core / Vue 3 全端應用](2026-12-18-v0.12.0-dotnet-vue.md) | `Antigravity` | `win-5090` / `basalt` / `qwen4-nvfp4` | `5/5` | 保留 `+4,383` 行（移轉約 `65.7k` tok），後端留存 `99%`、前端經調整對齊 |
| 2026-12-17–20 | `v0.12.1` | [Rust / Tokio / Python MCP 伺服器應用](2026-12-20-v0.12.1-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5, Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `6/7` | 保留 `+1,333` 行（移轉約 `20.0k` tok），`1` 項連線失敗、`6` 項留存交付 |
| 2026-12-20 | `v0.12.1` | [Astro / TypeScript / Python 網頁應用](2026-12-20-v0.12.1-astro-typescript-python.md) | `Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `3/3` | 保留約 `+3,215` 行（移轉約 `48.2k` tok），匯出器與網站元件經修訂交付 |
| 2026-12-18–21 | `v0.12.0` | [Vue 3 / TypeScript / PrimeVue 網頁應用](2026-12-21-v0.12.0-vue-primevue.md) | `Antigravity / Gemini Hydrogen (High)` | `win-5090` / `basalt` / `qwen4-nvfp4` | `3/3` | 保留 `+909` 行（移轉約 `13.6k` tok），三段式拆解留存率達 `86%` |
| 2026-12-21 | `v0.12.1` | [Markdown / Python / Astro / TypeScript 文件與測試](2026-12-21-v0.12.1-markdown-python-typescript.md) | `Codex / gpt-6.3-astra (high)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/5` | 保留 `+1,828` 行（移轉約 `27.4k` tok），翻譯均首次過檢、測試經補修通過 |
| 2026-12-21–22 | `v0.14.0` | [Rust / Tokio / Astro MCP 伺服器應用](2026-12-22-v0.14.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `8/8` | 保留約 `+3,573` 行（移轉約 `53.6k` tok），`3` 項撞上限、`2` 項僅差格式 |
| 2026-12-22 | `v0.16.1` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-22-v0.16.1-vue-aspnetcore.md) | `Codex / GPT-6.3 Astra` | `win-5090` / `basalt` / `muse-glimmer-nvfp4` | `7/7` | 保留約 `+6,452` 行以上（移轉約 `96.8k` tok），後端 `3` 次撞上限、前端保留逾九成 |
| 2026-12-22 | `v0.16.1` | [Rust / Tauri / 原生前端桌面應用](2026-12-22-v0.16.1-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.6` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `1/1` | 保留 `+642` 行（移轉約 `9.6k` tok），限速邏輯與 UI 測試經雲端修訂交付 |
| 2026-12-22 | `v0.16.1` | [Astro / TypeScript 網頁應用](2026-12-22-v0.16.1-astro-typescript.md) | `Antigravity / Gemini Hydrogen (High)` | `win-5060ti` / `basalt` / `mistral-5-nano-preview-mxfp4` | `2/2` | 保留 `+991` 行（移轉約 `14.9k` tok），單輪全過且留存率 `99.6%` |
| 2026-12-23 | `v0.16.1` | [Python / Astro / TypeScript 雙語網站與資料管線](2026-12-23-v0.16.1-python-astro-typescript.md) | `Antigravity` | `win-5060ti` / `basalt` / `mistral-5-nano-preview-mxfp4` | `4/4` | 保留 `+1,973` 行（移轉約 `29.6k` tok），接手比 `6.0%`、兩項達 `120` 步上限 |
| 2026-12-23 | `v0.16.1` | [Vue 3 / TypeScript / ASP.NET Core 全端網頁](2026-12-23-v0.16.1-vue-aspnetcore.md) | `Codex / GPT-6` | `win-5090` / `basalt` / `muse-glimmer-nvfp4` | `2/2` | 保留 `+507` 行（移轉約 `7.6k` tok），接手比 `42.6%`、設計稿未涵蓋致重寫前端 |
