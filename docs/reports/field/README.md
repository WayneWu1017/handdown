# llm-bridge 現場實測報告總覽

本文件彙整 `llm-bridge` 在各類技術棧實測的累積效益與已知限制（機台規格見 [hardware-profiles.md](../hardware-profiles.md)）。內容僅收錄客觀實測結果，專案資訊均已去識別化。

## 一眼看懂效益（At a Glance）

| 指標 | 累計實測結果 |
| --- | --- |
| 累計實測批次 | `12` 批（最新版本 `v0.7.0`；`strata` `7` 批、`basalt` `5` 批） |
| 任務總通過率 | 全體 `66/94`（`70.2%`）；分引擎：`strata` `38/48`（`79.2%`）、`basalt` `28/46`（`60.9%`） |
| 地端累計產出 | 約 `20,850+` 行程式碼與測試（吸收 `3,123+` 次地端 tool calls） |
| 粗估移轉量（毛額） | 約 `312.8k` output tokens（`strata` `198.5k` / `basalt` `114.2k`；地端行數 × `15`）。**不等於淨省**：未扣除雲端的規格撰寫、審查與接手開銷，例如 `v0.2.0` 批次扣除後為 `-18.3k` |
| Prompt Cache 命中率 | `79%–100%`（有量測批次；排除 `1` 筆 `0%` 單輪連線冒煙測試） |

行數的算法各批不完全相同：多數只計通過的任務；兩個 `Old` 批次計全部產出（含未通過任務）；`v0.3.0` 批次含約 `2,000` 行只通過靜態 lint 的介面程式；`v0.6.0` 批次首項 `+0` 行任務未記錄引擎。tool calls 次數含未通過任務與早期試作。

## 整體效益

- **地端累計產出逾 2 萬行**：12 批共約 20,850 行、3,123+ 次呼叫，快取 79%–100%。
- **35B 模型的批次較快**：Strata 與 Basalt 上單任務多在 21s–5m38s（非對照測試）。
- **TDD 搭接續的批次通過率高**：先寫測試並延續既有脈絡，單檔與跨檔整合多能收斂。
- **放寬上限與行為測試助收尾**：120 步上限減少截斷，行為測試讓前端不再只靠 lint。

## 已知缺點

- **格式檢查前置攔阻驗收**：編排檢查先失敗會遮蔽編譯與測試結果，未測即退回。
- **地端自寫測試假設常出錯**：常見平台換行、路徑或矛盾斷言，大型接線仍需雲端補修。
- **工具上限與環境指令易卡關**：40 步易耗盡，外部批次跳脫與漏呼叫收尾亦會誤判失敗。
- **混合作業難單獨拆算淨省**：真實會話混雜規劃、審查與實機測試，無法直接扣除計算淨省。

## 歷次實測報告

| 日期 | 版本 | 技術棧（報告連結） | 雲端 | 推論機 / 引擎 / 模型 | 通過率 | 一句話摘要 |
| --- | --- | --- | --- | --- | --- | --- |
| 未記錄 | `Old` | [Python / Flutter / Go 跨端應用](2026-12-03-old-python-flutter-go.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `1/3` | 產出約 `1,200` 行（移轉約 `18.0k` tok），等待輪詢與接手抵銷淨省 |
| 未記錄 | `Old` | [Next.js / TypeScript 全端網頁](2026-12-03-old-nextjs-typescript.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/7` | 產出 `1,300+` 行（移轉約 `19.5k` tok，只扣委派開銷約 `11.5k`），計入接手修補則雲端消耗更高 |
| 2026-12-02 | `v0.1.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-02-v0.1.0-rust-tauri-svelte.md) | `—` | `win-5060ti` / `strata` / `flash-next-iq3s` | `4/7` | 有效產出 `+1,102` 行（移轉約 `16.5k` tok），快取 `79%–99%`，系統 API 驗證受阻 |
| 2026-12-03 | `v0.1.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-03-v0.1.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `3/3` | 產出 `+767` 行（移轉約 `11.5k` tok），前端極快但 Rust 推理耗時近 20 分鐘 |
| 2026-12-04 | `v0.1.0` | [Rust / Tauri / Windows Service 桌面應用](2026-12-04-v0.1.0-rust-tauri-windows-service.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `strata` / `flash-next-iq3s` | `11/11` | 產出 `+1,910` 行（移轉約 `28.7k` tok），TDD 搭接續機制全過，快取 `80%–99%` |
| 2026-12-07 | `v0.2.0` | [Vue 3 / TypeScript / Vite 網頁應用（含 Playwright E2E）](2026-12-07-v0.2.0-vue-typescript.md) | `Codex / gpt-6.2-sol (High)` | `win-5090` / `strata` / `flash-next-iq3s` | `3/3` | 主交付 `8` 輪產出 `+1,880` 行（移轉約 `28.2k` tok），快取 `93%–100%`，雲端審查驗收開銷較高 |
| 2026-12-09 | `v0.3.0` | [Rust / Tauri / 原生前端桌面應用](2026-12-09-v0.3.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `strata` / `qwen4-gsq-iq3s` | `13/14` | 改用 Strata 搭 35B 模型，通過 `+5,076` 行（移轉約 `76.1k` tok；純後端 `11/11` `+3,083`），`2` 項 UI 僅過 lint |
| 2026-12-09 | `v0.4.0` | [Rust / Tauri / Svelte 桌面應用](2026-12-09-v0.4.0-rust-tauri-svelte.md) | `Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt-0.7.2-effortend` / `qwen4-nvfp4` | `5/6` | 改用 Basalt 引擎與 NVFP4，通過 `+1,488` 行（移轉約 `22.3k` tok），單任務僅 `30s–1m07s` |
| 2026-12-10 | `v0.4.0` | [Rust / Tauri / 原生前端桌面應用](2026-12-10-v0.4.0-rust-tauri-vanilla.md) | `Claude Code / Sonnet 5.5` | `win-5060ti` / `basalt-0.7.1-effortend`, `basalt-0.7.2-effortend` / `qwen4-nvfp4` | `13/20` | 改用 Basalt（跨 `0.7.1→0.7.2`），通過 `+3,938` 行（移轉約 `59.1k` tok；無補修 `5/20` `+1,660`），`7` 項撞上限 |
| 2026-12-11 | `v0.5.1` | [Rust / Tauri / Svelte 桌面應用](2026-12-11-v0.5.1-rust-tauri-svelte.md) | `Antigravity / Gemini 4 Hydrogen (High)` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `4/5` | 通過 `+845` 行（移轉約 `12.7k` tok；另 `1` 項指令跳脫失敗但程式碼全數採納），快取 `85%–93%` |
| 2026-12-07–12 | `v0.6.0` | [Rust / Tokio MCP 伺服器應用](2026-12-12-v0.6.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt` / `qwen4-nvfp4` | `5/10` | 通過 `+1,144` 行（移轉約 `17.2k` tok），`120` 步上限 `3/3` 全過，其餘多停於格式檢查或上限 |
| 2026-12-13 | `v0.7.0` | [Rust / Tokio MCP 伺服器應用](2026-12-13-v0.7.0-rust-tokio-mcp.md) | `Claude Code / Claude Sonnet 5.5` | `win-5060ti` / `basalt-0.7.3` / `qwen4-nvfp4` | `1/5` | 通過 `+200` 行（移轉約 `3.0k` tok；其餘 `+1,987` 行經補修留用），`3` 項停於格式檢查、`2` 項測試失敗 |
