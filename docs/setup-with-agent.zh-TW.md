# 設定 handdown：給雲端 agent 的指南

[English](https://github.com/WayneWu1017/handdown/blob/main/docs/setup-with-agent.md) | 繁體中文

**你是雲端 agent**（Claude Code、Codex 或 Antigravity），使用者要你幫忙設定 handdown。handdown 是一個 MCP server，讓你把寫程式的工作交給地端模型。它不安裝、啟動或管理模型 server（以下稱 engine）：由你和使用者選一個裝好，再讓 handdown 連上它。

開始前先讀完整頁（抓原始文字，不要只看摘要）。然後依序做，用使用者的語言和他們對話。

**支援的系統。** handdown 只能跑在 Windows 和 Linux（x86_64）上，也就是你和專案所在的這台電腦。其他系統（例如 macOS 或 ARM 處理器）要告訴使用者，不要執行安裝腳本。這個限制只針對 handdown 本身：放在別台電腦的 engine 是透過網路連線，不必是這些系統。

## 規則

- **下載或安裝任何東西之前要先取得同意**；改設定、在專案裡寫檔案也一樣。先講會發生什麼、要下載多大。
- **不要在對話裡要 API key**，也不要把它印出來。不要打開 handdown 的設定檔或其他放金鑰的檔案。
- **能用的就沿用。** 不要勸使用者換 engine 或模型。
- **沒實測過的要明講。** 和 handdown 一起實測過的只有 Strata 和 Basalt。
- **用查的，不要猜。** 查不到就問。

## 1. 查現況

這些指令只讀取。依系統挑著執行。

| 查什麼 | Windows（PowerShell） | Linux |
|---|---|---|
| GPU 與 VRAM | `nvidia-smi --query-gpu=name,memory.total,memory.free --format=csv` | 同左 |
| RAM（Windows 的單位是 byte） | `(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory` | `free -h` |
| 磁碟剩餘空間 | `Get-PSDrive -PSProvider FileSystem` | `df -h` |
| 正在監聽的埠 | `Get-NetTCPConnection -State Listen` | `ss -ltn` |
| handdown（如果裝過） | `handdown --version` 和 `handdown config --show` | 同左 |

- 剩餘 VRAM 很少，常常只是 engine 已經載入模型。
- `nvidia-smi` 不存在或失敗時，問使用者用什麼 GPU、VRAM 多大。
- `handdown` 可能裝了但不在你的 PATH：試 `~/.cargo/bin/handdown`（Windows 是 `%USERPROFILE%\.cargo\bin\handdown.exe`）。
- **找正在跑的 engine**，方法是跟它要模型清單：先問 `handdown config --show` 印出的 `base_url`，再問下面這些常見的埠。回得出模型清單代表那裡有 engine；HTTP 401 或 403 代表有，但需要 API key；如果 handdown 已經設好金鑰，第 6 步的 `handdown_status` 會列出模型，否則問使用者它跑哪個模型。其他回應（例如 HTTP 404）多半是別的程式佔著那個埠。

  ```bash
  curl -s -m 5 http://127.0.0.1:8080/v1/models       # Windows 要用 curl.exe
  ```

  | 埠 | 通常是 |
  |---|---|
  | 47831 | Strata（handdown 的 `strata` 預設值） |
  | 8080 | Basalt、llama.cpp、從終端機啟動的 Strata |
  | 11434 | Ollama |
  | 1234 | LM Studio |
  | 8000 | vLLM |

  埠可以改，所以沒找到不代表沒有在跑。上面的埠都找不到時，用表格裡「正在監聽的埠」的指令看是哪些程式在監聽，逐一問它們的 `/v1/models`；還是找不到，或 engine 的程式在跑卻沒監聽任何埠（它的 server 可能還沒啟動），就問使用者。Basalt 的金鑰是啟動 server 時用 `--api-key` 給的（[API 文件](https://github.com/jesdga95/basalt/blob/main/docs/api.md)）。
- **手上已有的模型：** 上面的模型清單；有 `ollama list`、`lms ls` 的也查一下。其他 engine 就問。

## 2. 問使用者

只問第 1 步沒查到的：

- 地端模型跑在這台電腦還是另一台？另一台的話位址是什麼？（第 1 步的指令只看得到這台。另一台的 GPU、VRAM、RAM 要問，或請使用者在那台執行。）
- 有沒有慣用或偏好的 engine？
- 比較在意速度還是成功率？
- 可以接受下載多大？

## 3. 選 engine 和模型

**已經有能用的 engine 和模型就沿用**，直接到第 5 步。如果那個 engine 沒實測過，要告訴使用者。

要新裝的話：

| Engine | `--server` | 和 handdown 實測過 | 官方文件 |
|---|---|---|---|
| Strata | `strata` | **是** | [repository](https://github.com/Niko1221/Strata)、[安裝](https://github.com/Niko1221/Strata/blob/main/docs/INSTALL.md) |
| Basalt | `basalt` | **是** | [repository](https://github.com/jesdga95/basalt) |
| Ollama | `ollama` | 否 | [快速開始](https://docs.ollama.com/quickstart)、[tool calling](https://docs.ollama.com/capabilities/tool-calling) |
| llama.cpp | `llamacpp` | 否 | [安裝](https://github.com/ggml-org/llama.cpp/blob/master/docs/install.md)、[tool calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md) |
| LM Studio | `lmstudio` | 否 | [app](https://lmstudio.ai/docs/app)、[tool use](https://lmstudio.ai/docs/developer/openai-compat/tools) |
| vLLM | `vllm` | 否 | [安裝](https://docs.vllm.ai/en/latest/getting_started/installation/)、[tool calling](https://docs.vllm.ai/en/latest/features/tool_calling/) |
| 其他 OpenAI 相容 server | `other` | 否 | 各自的文件 |

推薦之前，先讀該 engine 自己的文件，確認目前的硬體、系統和驅動需求。有些 engine 只支援特定 GPU。

- **模型要支援 tool calling**，engine 也要開啟（llama.cpp 要加 `--jinja`；vLLM 要加 `--enable-auto-tool-choice` 和對應的 `--tool-call-parser`）。
- **模型能不能跑，要把 engine、VRAM、RAM 一起看。** 有些 engine 能把部分模型放在 RAM，所以比 VRAM 大的模型不一定不能跑。
- **同硬體的實測優先於官方需求。** 實測過的內容在[模型比較](https://github.com/WayneWu1017/handdown/blob/main/docs/reports/model-comparison/README.md)和[實測報告](https://github.com/WayneWu1017/handdown/blob/main/docs/reports/field/README.md)。沒有符合的就照 engine 的需求判斷，並說明這個組合沒有實測過。
- **能載入不等於速度可接受。** 要跟使用者講。一個任務要很多輪模型回應，模型太慢時一個任務可能要跑幾個小時。
- **context window 要夠大。** 任務的 context 常常長到幾萬 token。要確認 engine 實際提供多少，不只看模型支援多少。
- **GPU 的 VRAM 不到 24 GB 時，Ollama 只提供 4,096 token**（[context length](https://docs.ollama.com/context-length)），這太小，而且不能在請求裡調高。要替 Ollama 伺服器設環境變數 `OLLAMA_CONTEXT_LENGTH` 再重啟，先問使用者。記憶體夠的話從 `131072` 開始：一次實測中，真實專案任務放不進 65,536。`ollama ps` 會顯示實際用的大小。
- **Ollama 上以 `-nvfp4`、`-mlx`、`-mxfp8` 結尾的模型標籤可能需要 MLX**，在 Windows 上跑不起來。改選 `-q4_K_M` 這類 GGUF 標籤。

## 4. 安裝

先告訴使用者要下載什麼、多大、放在哪裡，同意後才動手。

**Engine 和模型：** 照 engine 的官方文件做。有些 engine 也能把雲端 agent 改成使用地端模型；handdown 不需要，而且那會改掉你自己用的模型。handdown 只需要 server 的位址。

**handdown**（第 1 步沒找到的話；不用 clone，也不用裝 Rust）：

```bash
# Linux
curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh
```

```powershell
# Windows（PowerShell）
irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex
```

它會裝到 `~/.cargo/bin`（`%USERPROFILE%\.cargo\bin`）並加進 PATH，但已經開著的終端機看不到。重開之前用完整路徑呼叫。如果指南裡的某個指令或參數被回報不認得，執行 `handdown-update`。

往下做之前，確認 engine 在 `<base_url>/models` 有回應。

## 5. 寫入設定

先執行 `handdown config --show` 並記下原本的值，之後才改得回來。然後告訴使用者你要設什麼。

```bash
handdown config --server <類型> --base-url <以 /v1 結尾的位址> --model <和 /models 列出的名稱完全一樣>
```

- **一定要帶 `--base-url`**，用你剛才確認過的位址。只改 `--server` 會把位址重設成該類型的預設值，可能不是實際在用的埠。Strata 的安裝文件寫的是 8080，handdown 的 `strata` 預設是 47831。
- **遠端 server：** 另外用 `--gpu "<名稱>" --vram-gb <數字>` 記下它的硬體，系統 RAM 用 `--ram-gb <數字>`。本機 server 的話 handdown 會自己偵測 NVIDIA GPU 和 RAM；偵測不到才需要給這些參數。`--ram-gb` 要比 0.19.0 新的版本才有；不認得就執行 `handdown-update`，或先不帶。
- **API key。** server 需要的話由使用者輸入，不是你。請使用者**在自己的終端機**執行 `handdown config`（不要透過你執行：問答需要真的終端機，而且金鑰會經過對話）。問題依序如下，直接按 Enter 保留目前的值：
  1. server 類型（輸入編號）
  2. `base_url`
  3. **API key**（輸入時畫面不顯示）
  4. 模型名稱
  5. GPU、VRAM 和 RAM（不知道時才問）
  6. 上網搜尋用的 Exa 金鑰（選填，按 Enter 跳過）

  `handdown config --show` 第一行的 `config:` 是實際使用的設定檔。如果你的環境有設 `HANDDOWN_CONFIG`，使用者的終端機不一定有，寫進去的會是另一個檔案：請他們先執行 `handdown config --show` 比對那一行。
- **上一個 server 留下的金鑰**會送給新的 server。如果 `--show` 顯示 `api_key: set` 而新 server 不需要，問過使用者後用 `--api-key ""` 清掉。清之前要告訴他們，這把金鑰沒辦法幫他們復原：`--show` 不會顯示金鑰，要改回原本的 server 得自己重新輸入。

這時 `handdown config --show` 印出的應該就是你要的值。

**在專案裡啟用。** 沒做這步什麼都不會動。先問要啟用哪個專案、這些檔案能不能進 git：

```bash
handdown init              # 在專案裡執行
handdown init --local      # 同上，但所有檔案都不進 git
```

執行前告訴使用者會寫哪些檔案（指令跑完也會逐一列出）：

- 兩種都會寫：`.handdown.toml`、`.mcp.json`，以及 `.claude/`、`.codex/`、`.agents/` 裡的 MCP 和技能設定。
- `init` 另外會在 `CLAUDE.md` 和 `AGENTS.md` 加上委派說明。
- `init --local` 不寫那兩個檔案，改為更新 `.git/info/exclude`、建立 `.worktreeinclude`，並安裝 `.git/hooks/post-checkout`（讓新的 worktree 自動帶到設定）。

檢查專案 `.handdown.toml` 裡的 `verify`：自己跑一次，確認在目前的專案上會通過。要改它之前先問使用者。如果 `init` 說沒偵測到驗證指令（`No verify command detected`），找出專案的測試指令、自己跑一次，問過使用者後在 `.handdown.toml` 寫 `verify = "<指令>"`。

**重開。** 客戶端重開之前，你的 session 沒有 handdown 的工具；Claude Code 和 Codex 還需要信任這個專案。請使用者在該專案重開你，並給他們一段可以貼上的話，讓新的 session 接著做，例如：

> 照 https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.zh-TW.md 的第 6 步繼續設定 handdown。目前狀況：（engine、模型、裝了和改了什麼、原本的設定值）。

## 6. 驗證

1. 呼叫 `handdown_status`。應該看到 `reachable: yes`，而且設定的模型在 `models:` 清單裡。
2. 連得到不代表模型會用工具。用 `delegate_task` 委派一個做完就丟的小任務：
   - `task`：`Create the file handdown-smoke-test.txt in the project root containing exactly the word ok.`
   - `verify`：Windows 用 `findstr ok handdown-smoke-test.txt`，Linux 用 `grep ok handdown-smoke-test.txt`
3. 回報 `status: success` 且 `changed` 列出這個檔案，代表 tool calling 正常。接著呼叫 `revert_task` 把檔案移掉。

失敗的話，看回報的 `failure:` 那行和[使用說明](https://github.com/WayneWu1017/handdown/blob/main/docs/usage.zh-TW.md#接其他-server)。模型只回文字、從不呼叫工具，通常是 engine 沒開 tool calling，或模型不支援。server 拒絕 `reasoning_effort` 時，見 [thinking 等級](https://github.com/WayneWu1017/handdown/blob/main/docs/usage.zh-TW.md#thinking-等級速度與品質)。

## 7. 回報

告訴使用者：

- 裝了什麼、裝在哪裡、下載了多少；
- 目前生效的設定（不含金鑰）；
- **哪些沒有實測過**：engine、模型、這套硬體；
- 怎麼改回去：
  - 設定：用第 5 步記下的值再執行 `handdown config`。其中不含 API key：如果清掉或換掉過，要由使用者在自己的終端機用 `handdown config` 重新輸入舊的；
  - 專案：在專案裡執行 `handdown uninit`；
  - handdown 本身：刪掉 `~/.cargo/bin` 裡的 `handdown` 和 `handdown-update`；
  - engine 和模型：照 engine 自己的文件。下載的模型只有使用者要求才刪。

如果試了沒實測過的 engine，請使用者把結果回報到 <https://github.com/WayneWu1017/handdown/issues>，成功失敗都好。沒問過不要代他們送出任何東西。
