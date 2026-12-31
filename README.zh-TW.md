<picture>
  <source media="(min-width: 768px)" srcset="assets/brand/handdown-banner.svg">
  <img width="100%" src="assets/brand/handdown-banner-compact.svg" alt="handdown — Think in the cloud. Hand the coding down.">
</picture>

[官方網站](https://handdown.dev/zh-tw/) · [English](README.md) · [快速安裝](#安裝) · [實測結果](#效益) · [使用文件](docs/usage.zh-TW.md)

**handdown** 是一個 MCP server，讓 Claude Code、Codex 和 Antigravity 把寫程式的工作委派給**地端模型**，節省雲端額度。

雲端助理負責規劃與審查，地端模型自己找出相關檔案並修改。handdown 會執行你指定的驗證指令，失敗時把錯誤交回地端修正，最後將任務狀態、變更檔案與驗證結果整理成簡短報告，交給雲端助理。

<details>
<summary>運作方式</summary>

```
雲端 agent ──MCP(stdio)──▶ handdown ──OpenAI API──▶ 地端模型 server（Strata、Basalt 等）
                              │
                              ├─ 沙箱內的讀檔 / 搜尋 / 編輯工具（+ codegraph，選配）
                              └─ 改完執行 verify 指令，失敗就讓地端模型自己修
```

**畫面檢查（選配）。** 在專案裡給一行截圖指令，handdown 會比對任務前後的畫面，版面壞掉就交回地端修。推論伺服器要能收圖片。見[畫面檢查](docs/optional-features.zh-TW.md#畫面檢查選配)。

</details>

<img width="100%" src="assets/demo/demo.zh-TW.gif" alt="一次實際執行的重播：雲端交辦任務、地端讀檔改碼、測試通過、雲端審查 diff。">

## 效益

**能省多少？** 適合「先和雲端討論出實作計畫，再交給地端動手」的流程。照同一份計畫比較，雲端加權用量 Sonnet 5.5 少 **75%**，Sonnet 5.6 少 **25–28%**；整題時間約 2–3 倍。省多少主要看雲端模型。5.5 的數字包含它沒做的審查：6 次委派有 3 次帶功能缺陷，純雲端沒有。測試條件：地端 `Qwen4-35B-A3B NVFP4`（Basalt、RTX 5090、調高的上限），同一個專案 3 個大型任務各 2 次（[報告](docs/reports/plan-flow/2026-12-28-plan-flow.md)）。沒有計畫、直接從需求交辦時，Sonnet 5.6 可能反而更貴。其他任務組合和較舊的數字見[實測專區](docs/benchmarks.md)。

35 批真實專案的實測，做到 v0.16.1 為止（[完整報告](docs/reports/field/README.md)）：

| 指標 | 結果 |
| --- | --- |
| 委派任務通過率 | 131/188（約 70%） |
| 協作通過率（地端程式碼有進入交付，含雲端補修過的） | 186/188（約 99%） |
| 地端累計寫出的程式碼與測試 | 約 73,900 行 |
| 地端 prompt cache 命中率 | 50%–100%（只有少數任務低於 79%） |

使用前要知道的限制：

- **上面的節省是在你要求委派時量的。** 沒要求時，雲端 agent 常常自己做，這種情況還沒有看到省。Codex、Antigravity 和其他地端模型也還沒量過。
- **小改動自己做比較划算。** 約 40 行以內的修改，或雲端 agent 已經讀過程式、幾步就能做完的事，寫任務、等待、讀報告的來回比它還貴。
- **工具呼叫次數用完是反覆出現的失敗原因**，多檔接線和多狀態的介面尤其如此。
- **只過靜態檢查不代表能用。** 驗證指令越能測到行為，結果越可靠。

行數的算法和各批的問題寫在報告裡；不同地端模型的比較見[模型比較](docs/reports/model-comparison/README.md)。

## 需要什麼

- Windows 或 Linux（x86_64）。
- 一個支援 tool calling、OpenAI 相容 API 的地端模型 server。**目前只實測過 Strata 和 [Basalt](https://github.com/jesdga95/basalt)**；Ollama、llama.cpp、LM Studio、vLLM 可以設定，但還沒測（見[接其他 server](docs/usage.zh-TW.md#接其他-server)）。
- 一個雲端 coding agent：Claude Code、Codex 或 Antigravity。

## 安裝

**讓 agent 幫你裝。** 把下面這句貼給 Claude Code、Codex 或 Antigravity，它會查你的硬體、和你討論 engine 與模型，下載任何東西前會先問你（[它照著做的指南](docs/setup-with-agent.zh-TW.md)）：

```
照 https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.zh-TW.md 幫我設定 handdown
```

**或自己動手：**

不用 clone repo，也不用裝 Rust。

**1. 安裝**：下載預編譯的執行檔，放進 `~/.cargo/bin`（Windows 是 `%USERPROFILE%\.cargo\bin`）並加到 PATH。

Linux：

```bash
curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh
```

Windows（PowerShell）：

```powershell
irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex
```

**2. 開新的終端機**（安裝腳本改的 PATH 只對之後開的終端機生效），設定要連的 server：

```bash
handdown config
```

它會依序詢問 server 類型、`base_url`、API key 和 model，直接按 Enter 就保留目前的值。最後一題是[上網搜尋](docs/optional-features.zh-TW.md#上網搜尋選配)用的 [Exa](https://exa.ai) 金鑰（選填），按 Enter 跳過。

找不到 `handdown` 指令、要更新，或想從原始碼安裝，見[安裝與更新](docs/usage.zh-TW.md#安裝與更新)。

## 在專案裡啟用

安裝不會自動啟用任何東西。handdown 一律逐專案啟用，不寫全域設定。到你的專案目錄執行：

```bash
handdown init              # 設定 Claude Code、Codex、Antigravity CLI
handdown init --local      # 同上，但所有檔案都不進 git
handdown uninit            # 移除 init 加過的所有東西
```

`init` 會註冊 MCP server、在 `CLAUDE.md` / `AGENTS.md` 加上委派說明，並依專案類型偵測驗證指令（可用 `--verify "make test"` 指定）。Claude Code 和 Codex 還需要信任這個專案，monorepo 的偵測規則等細節見[單一專案設定](docs/usage.zh-TW.md#單一專案一鍵設定建議)。

**確認驗證指令。** 驗證指令是你和地端模型用來確認任務有沒有做好的方式，所以在第一項任務之前先確認過：開啟 `.handdown.toml`，在專案根目錄親自跑一次 `verify` 那行。它應該要在目前的專案上通過。如果失敗，或跑不出有用的結果，先在 `.handdown.toml` 修好 `verify` 再委派。如果 `init` 顯示 "No verify command detected"，就在那裡加一個。只會編譯的指令，證明力不如會跑測試的指令，所以有測試就優先用測試。

接著使用你的雲端 agent。要確實委派，就直接說「這個交給地端模型做」，或打 `/handdown <任務>`（Codex 是 `$handdown`）。說明段落也會要求 agent 把有測試或其他指令能檢查完成與否、又要讀很多或寫很多的實作工作主動委派出去，但它不一定照做。

## 安全性

- 地端模型只能讀寫專案根目錄內的檔案（另可唯讀查看相依套件原始碼），碰不到 `.git/` 和 `.handdown/`。能執行指令或指揮 agent 的檔案（`.handdown.toml`、`.mcp.json`、`.vscode/`、`.claude/`、`.codex/`、`.agents/`、`CLAUDE.md`、`AGENTS.md`、`GEMINI.md`，[完整清單](docs/usage.zh-TW.md#地端模型能做的事)）也不能改。
- 地端模型**沒有 shell**。handdown 只執行你設定的 `verify`、`check`，以及從專案偵測出的 format、lint、test、build [具名指令](docs/usage.zh-TW.md#設定)（`commands = false` 可關掉）。
- 修改不會自動 commit；不滿意可以用 `revert_task` 還原。
- 沒設 Exa 金鑰，地端模型不上網；設了之後只能搜尋和讀[信任網站](docs/optional-features.zh-TW.md#上網搜尋選配)。

## 文件

- [使用說明](docs/usage.zh-TW.md)：設定、其他 server、thinking 等級、省額度的用法、安裝與疑難排解
- [選配功能](docs/optional-features.zh-TW.md)：上網搜尋、畫面檢查、codegraph
- [參考資料](docs/reference.zh-TW.md)：設定細節、工具、失敗原因與 stats、從 llm-bridge 升級
- [設定檔範例](examples/)
- [實測報告](docs/reports/README.md)

## 授權

本專案採 [Apache License 2.0](LICENSE-APACHE) 或 [MIT](LICENSE-MIT) 雙授權，任選其一。

除非你另外明確聲明，你提交給本專案的貢獻（依 Apache-2.0 授權條款的定義），都以上述雙授權釋出，不附加其他條件。
