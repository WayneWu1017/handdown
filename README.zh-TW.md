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

**畫面檢查（選配）。** 在專案裡給一行截圖指令，handdown 會比對任務前後的畫面，版面壞掉就交回地端修。推論伺服器要能收圖片。見[畫面檢查](docs/usage.zh-TW.md#畫面檢查選配)。

</details>

## 效益

雲端 agent 的花費很大一部分來自「讀檔、改碼、編譯失敗、再改」的迴圈，而且每一輪都要重讀整段對話。把這個迴圈交給地端模型，雲端只需要寫任務、看報告、抽查 diff。

**實際省多少？** 在七題對照實驗中，要求 Claude Code（Sonnet 5.5）把實作委派給單張 RTX 5060 Ti 上的 Qwen4-35B，合計比純雲端少用 **27.2% 的雲端加權 token**，耗時為純雲端的 **2.7 倍**。每題兩組各跑兩次，token 依 API 價格比加權。

多檔案的 Python API 省了 67.4% 的雲端用量，TypeScript API 用戶端則多用了 12.0%。詳見[中文實驗報告](docs/reports/ab-experiment/README.md)與[英文實測專區](docs/benchmarks.md)。

35 批真實專案的實測，做到 v0.16.1 為止（[完整報告](docs/reports/field/README.md)）：

| 指標 | 結果 |
| --- | --- |
| 委派任務通過率 | 131/188（約 70%） |
| 協作通過率（地端程式碼有進入交付，含雲端補修過的） | 186/188（約 99%） |
| 地端累計寫出的程式碼與測試 | 約 73,900 行 |
| 地端 prompt cache 命中率 | 50%–100%（只有少數任務低於 79%） |

另外用同一批任務比較不同地端模型（[模型比較](docs/reports/model-comparison/README.md)）：在 RTX 5060 Ti 16 GB 的 Strata 上，Qwen4-35B 與 Qwen3.8-Flash-Next 最近一次都是 12/12 通過，35B 明顯比較快。

使用前要知道的限制：

- **上面的節省是在你要求委派時量的。** 沒要求時，雲端 agent 常常自己做，這種情況還沒有看到省。Codex、Antigravity 和其他地端模型也還沒量過。
- **小改動自己做比較划算。** 約 40 行以內的修改，或雲端 agent 已經讀過程式、幾步就能做完的事，寫任務、等待、讀報告的來回比它還貴。
- **工具呼叫次數用完是反覆出現的失敗原因**，多檔接線和多狀態的介面尤其如此。
- **只過靜態檢查不代表能用。** 驗證指令越能測到行為，結果越可靠。

行數的算法和各批的問題都寫在報告裡。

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

它會依序詢問 server 類型、`base_url`、API key 和 model，直接按 Enter 就保留目前的值。最後一題是[上網搜尋](docs/usage.zh-TW.md#上網搜尋選配)用的 [Exa](https://exa.ai) 金鑰（選填），按 Enter 跳過。

**找不到 `handdown`？** 已經開著的視窗不會更新 PATH。Windows Terminal 或 VS Code 開「新分頁」也不夠，要把整個程式關掉再開。不想重開的話，在目前的視窗執行：

```powershell
# Windows（PowerShell）
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
```

```bash
# Linux
. "$HOME/.cargo/env"
```

**更新**：重跑第 1 步的安裝指令，或執行 `handdown-update`。

**從原始碼安裝**：需要 Rust stable（Windows 要有 MSVC Build Tools），在 clone 下來的 repo 裡執行 `cargo install --path .`。

## 從 llm-bridge 升級

v0.10.0 以前叫 llm-bridge。不會自動搬移。

1. 舊的安裝網址和 `llm-bridge-update` 拿不到新版。用上面第 1 步的指令安裝。
2. 全域設定不會帶過來：重跑 `handdown config`，或把舊的 `config.toml` 複製到 `handdown config --show` 顯示的新位置。
3. 每個專案：
   - 把 `.llm-bridge.toml` 改名成 `.handdown.toml`；
   - 截圖指令裡的 `LLM_BRIDGE_SHOTS` 改成 `HANDDOWN_SHOTS`；
   - 執行 `llm-bridge uninit`，再執行 `handdown init`（原本用 `--local` 的照樣加）。
4. 重開已經開著的 Claude Code、Codex、Antigravity session。重開之前它們還在跑舊版，舊版不會保護 `.handdown.toml`。
5. llm-bridge 開始的任務，不能用 handdown 續做或還原。
6. 確認都正常後，可以刪掉舊的 `llm-bridge` 和 `llm-bridge-update` 執行檔、舊的 `llm-bridge` 設定與資料資料夾，以及各專案的 `.llm-bridge/`。

## 在專案裡啟用

安裝不會自動啟用任何東西。handdown 一律逐專案啟用，不寫全域設定。到你的專案目錄執行：

```bash
handdown init              # 設定 Claude Code、Codex、Antigravity CLI
handdown init --local      # 同上，但所有檔案都不進 git
handdown uninit            # 移除 init 加過的所有東西
```

`init` 會註冊 MCP server、在 `CLAUDE.md` / `AGENTS.md` 加上委派說明，並依專案類型偵測驗證指令（可用 `--verify "make test"` 指定）。Claude Code 和 Codex 還需要信任這個專案，細節見[單一專案設定](docs/usage.zh-TW.md#單一專案一鍵設定建議)。

**確認驗證指令。** 驗證指令是你和地端模型用來確認任務有沒有做好的方式，所以在第一項任務之前先確認過：開啟 `.handdown.toml`，在專案根目錄親自跑一次 `verify` 那行。它應該要在目前的專案上通過。如果失敗，或跑不出有用的結果，先在 `.handdown.toml` 修好 `verify` 再委派。如果 `init` 顯示 "No verify command detected"，就在那裡加一個。只會編譯的指令，證明力不如會跑測試的指令，所以有測試就優先用測試。

如果專案根目錄沒有建置檔（例如 `backend/` 和 `frontend/` 分開的資料夾），`init` 會往下看一層，把每個子資料夾各串一個步驟，例如 `cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test`。指令鏈在第一個失敗的步驟停下，所以壞掉的後端會擋住前端；想要不一樣的寫法就自己寫指令。[偵測規則](docs/usage.zh-TW.md#單一專案一鍵設定建議)有列出 `init` 會找什麼。

接著使用你的雲端 agent。要確實委派，就直接說「這個交給地端模型做」，或打 `/handdown <任務>`（Codex 是 `$handdown`）。說明段落也會要求 agent 把有測試或其他指令能檢查完成與否、又要讀很多或寫很多的實作工作主動委派出去，但它不一定照做。

## 安全性

- 地端模型只能讀寫專案根目錄內的檔案（另可唯讀查看相依套件原始碼），碰不到 `.git/` 和 `.handdown/`。能執行指令或指揮 agent 的檔案（`.handdown.toml`、`.mcp.json`、`.vscode/`、`.claude/`、`.codex/`、`.agents/`、`CLAUDE.md`、`AGENTS.md`、`GEMINI.md`，[完整清單](docs/usage.zh-TW.md#地端模型能做的事)）也不能改。
- 地端模型**沒有 shell**。handdown 只執行你設定的 `verify`、`check`，以及從專案偵測出的 format、lint、test、build [具名指令](docs/usage.zh-TW.md#設定)（`commands = false` 可關掉）。
- 修改不會自動 commit；不滿意可以用 `revert_task` 還原。
- 沒設 Exa 金鑰，地端模型不上網；設了之後只能搜尋和讀[信任網站](docs/usage.zh-TW.md#上網搜尋選配)。

## 文件

- [使用說明](docs/usage.zh-TW.md)：設定、其他 server、thinking 等級、工具參數、省額度的用法、疑難排解
- [設定檔範例](examples/)
- [實測報告](docs/reports/README.md)

## 授權

本專案採 [Apache License 2.0](LICENSE-APACHE) 或 [MIT](LICENSE-MIT) 雙授權，任選其一。

除非你另外明確聲明，你提交給本專案的貢獻（依 Apache-2.0 授權條款的定義），都以上述雙授權釋出，不附加其他條件。
