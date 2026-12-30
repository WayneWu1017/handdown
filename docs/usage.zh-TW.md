# handdown 使用說明

[English](usage.md) | 繁體中文

安裝與快速開始見 [README](../README.zh-TW.md)。這份是常用的部分；其他見[選配功能](optional-features.zh-TW.md)和[參考資料](reference.zh-TW.md)。

## 設定

不放設定檔就用預設值，預設會連 Strata 的 `http://127.0.0.1:47831/v1`、model `iq3_s`。每台電腦不一樣的四個值（server 類型 `server`、`base_url`、`api_key`、`model`）用 `handdown config` 設定，不必手改 toml：

```bash
handdown config                       # 在終端機裡依序問 server 類型 → base_url → API key → model → Exa 金鑰（選填），直接按 Enter 就保留目前的值
handdown config --server ollama       # 換 server 類型：base_url 會一併重設成該類型的預設位址（要用別的位址就加 --base-url）
handdown config --base-url http://100.64.0.5:47831/v1 --model iq3_s --api-key KEY
                                        # 帶旗標就不問，只寫給的值（腳本用）；--api-key "" 清除
                                        # 注意：api key 寫在指令列會留在 shell 歷史裡；自己用就走上面的互動模式（輸入時不回顯）
handdown config --show                # 顯示目前生效的值和設定檔位置（api key 只顯示有沒有設定），以及實際會送哪些推理欄位
handdown config --gpu "NVIDIA GeForce RTX 5060 Ti" --vram-gb 16 --ram-gb 32
                                      # 把 GPU 名稱、總 VRAM 和系統 RAM（GiB）寫到 [hardware]；--gpu "" 或 --vram-gb 0 / --ram-gb 0 可清除一項
```

它會保留檔案裡的註解和其他設定；`handdown config --show` 顯示目前生效的值。**換 server 後，已經開著的 Claude Code / Codex 要重開才會用新設定。**

| | Windows | Linux |
|---|---|---|
| 全域設定 | `%APPDATA%\handdown\config\config.toml` | `~/.config/handdown/config.toml` |
| log、任務索引 | `%LOCALAPPDATA%\handdown\data\` | `~/.local/share/handdown/` |

全域設定的完整範例在 [`examples/config.toml`](../examples/config.toml)。Linux 機器要連別台電腦上的 Strata 時，改 `base_url` 就好，例如 Tailscale 位址。

每個專案可以在根目錄放一個 `.handdown.toml`，設定驗證指令（範例：[`examples/handdown.toml`](../examples/handdown.toml)）：

```toml
verify = "cargo check && cargo test --quiet"
```

驗證指令的優先順序：`delegate_task` 的 `verify` 參數 → `.handdown.toml` → 不驗證（報告會標示 unverified）。

這個主題的其他內容（快速檢查、具名指令、保護測試、`[env]`、時間上限、任務紀錄放哪裡）在[設定細節](reference.zh-TW.md#設定細節)。

## 接其他 server

handdown 講的是 OpenAI 相容 API，Strata 以外的 server 也可以接：`handdown config` 選 server 類型就會套用該類型的預設位址，並決定要不要送 `reasoning_effort` 和 `thinking_budget`（見下一節）。**只有 Strata 和 Basalt 是實測過的**；其他類型的行為都還沒測，表裡寫「待測」。

| 類型 | 預設位址 | reasoning_effort | 思考預算（送的鍵） | 依任務換模型 | 測試狀態 | 注意 |
|---|---|---|---|---|---|---|
| `strata` | `http://127.0.0.1:47831/v1` | 送 | 送（`thinking_budget`） | 否（實測：沒載入的模型回 404） | 實測 | — |
| `basalt` | `http://127.0.0.1:8080/v1` | 送 | 送（`reasoning_budget_tokens`） | 是 | 實測（2026-12-07）：`reasoning_effort`、`reasoning_budget_tokens` 與依任務換模型都已測 | 見下面的「Basalt」 |
| `ollama` | `http://127.0.0.1:11434/v1` | 不送 | 不送 | 否（待測） | 待測；文件說支援 `reasoning_effort` | api key 會被忽略 |
| `llamacpp` | `http://127.0.0.1:8080/v1` | 不送 | 不送 | 否（待測） | 待測；`reasoning_effort` 是否生效看版本 | **啟動要加 `--jinja`，否則 tool calling 不能用**；預設埠以 `llama-server --help` 為準 |
| `lmstudio` | `http://127.0.0.1:1234/v1` | 不送 | 不送 | 否（待測） | 待測 | tool use 要 LM Studio 0.3.6 以上 |
| `vllm` | `http://127.0.0.1:8000/v1` | 不送 | 不送 | 否（待測） | 待測 | 啟動時要開 tool calling 和對應的 parser |
| `other` | 無（必須自己填） | 不送 | 不送（開了會用 `thinking_budget`） | 否（待測） | 待測 | 嚴格的 server（例如 OpenAI 官方）只接受特定模型的 `reasoning_effort` |

沒有 `server` 這個鍵的舊設定檔等於 `strata`，送出去的請求跟以前一樣。

「不送」是因為沒把握，不是因為確定不行。你測過自己的 server 吃某個欄位之後，在 `[llm]` 加：

```toml
send_reasoning_effort = true   # 或 false；不設就照上表
send_thinking_budget = true
model_switch = true            # 允許 delegate_task 指定別的模型；不設就照上表
```

前兩個鍵只決定「送不送」（送哪個鍵由類型決定）；`model_switch` 決定能不能依任務換模型。送什麼值仍由 `reasoning_effort`、`thinking_budget` 和任務的 `reasoning` 決定，而 `reasoning_effort = ""`、`thinking_budget = 0` 照舊表示不送。雲端 agent 在 `delegate_task` 傳的 `reasoning` 在不送的 server 上會被忽略；報告裡 `local model:` 那行的 `reasoning default`（例如 `local model: iq3_s (ollama), reasoning default, ...`）就代表這次沒有送這個欄位。`handdown_status` 和 `handdown config --show` 的 `sends:` 那行會顯示目前實際會送哪些欄位。

測過任何一種（不管能不能用），歡迎回報結果，表格會跟著更新。

### Basalt

[Basalt](https://github.com/jesdga95/basalt) 是 Strata 的分支，依請求的 `model` 欄位換模型（一次只載一個）。

- `basalt_config.json` 的 `models` 要把每個想用的模型都列進去，並各給別名，例如 `qwen4`、`flash-next`。handdown 的 `model` 填別名：

  ```toml
  [llm]
  server = "basalt"
  model = "qwen4"
  ```

- 思考預算由 handdown 依任務的 `reasoning` 等級送（`reasoning_budget_tokens`），不用另外寫在 Basalt 的設定檔裡。
- 雲端 agent 可以在 `delegate_task` 傳 `model`，只用在 `handdown_status` 顯示 `model switching: yes` 的時候。名字要是 `/v1/models` 列出的其中一個；不在名單內，或是引擎不能換（例如 Strata），會直接回錯誤，不會默默改用別的模型。`continue_task` 沿用任務原本的模型。
- 換模型要重新載入：報告的耗時包含等待載入的時間。實測（RTX 5060 Ti）qwen4 → flash-next 約 35 秒、flash-next → qwen4 約 27 秒。換載期間 Basalt 先送出 HTTP 標頭（約 10 秒），之後每 10 秒送一次 keep-alive，所以不會碰到 `request_timeout_secs`；`/v1/models` 在換載時也立刻回應。兩個不同模型的任務同時跑，Basalt 會來回換載、兩邊都變慢，所以比較模型時一次只跑一個模型的任務。
- Windows 上 Basalt 不能把模型停放在 RAM，每次換模型都從磁碟重新載入。

## thinking 等級（速度與品質）

Strata 預設會讓模型想到最長（等同 `high`），有時候光是決定下一步要做什麼，就要想好幾分鐘。handdown 預設送 `reasoning_effort = "medium"`。在全域設定的 `[llm]` 可以改，雲端 agent 也可以在每次 `delegate_task` 用 `reasoning` 參數個別指定。

2026-12-01 的實測：兩道題各跑 3 次，用自動測試評分（cron 解析器 250 個案例、算式求值器 392 個案例）。

| 設定 | 全對 | 平均輸出 tokens | 平均耗時 |
|---|---|---|---|
| Strata 預設（high） | 6/6 | ~25,000 | ~430s |
| `medium`（handdown 預設） | 6/6 | 3,700–5,500 | 50–76s |
| `low` | 6/6 | 3,100–4,400 | 40–60s |
| `none` | 4/6 | 1,200–2,400 | 16–33s |

`none` 錯得比較多，不建議使用。

**每輪 thinking 上限。** `[llm]` 的 `thinking_budget`（預設 4096，`0` 表示不送）會在 `low` 或 `medium` 時一起送出，作用是擋住模型想到停不下來的情況：實測 `low` 有一次單題輸出 24.8k tokens、花了 437 秒。它不會送給 `high` 或 `none`，也沒有開放給雲端設定，因為只設上限、不降低 effort 時，模型照 `high` 的節奏想到一半被切斷，結果更差（6 次只有 2 次全對）。真實任務一輪的 reasoning 平均只有 500 多 tokens，這個上限平常碰不到，reasoning 佔輸出的比例主要取決於輪數。**升級注意：** 舊的設定檔沒有寫 `reasoning_effort` 時也會套用 `medium`。想維持舊行為就設成 `"high"`。Strata 以外的 server 預設就不送這個欄位，見「接其他 server」。

**模型不支援 `reasoning_effort` 時。** server 因為這個欄位或它的值回錯誤，就在 `[llm]` 換成它接受的值，或乾脆不送：

```toml
reasoning_effort = "high"        # 你的模型接受的值
send_reasoning_effort = false    # 或：永遠不送這個欄位
```

任務自己帶的 `reasoning` 會蓋過 `reasoning_effort`，所以雲端 agent 可能傳模型不接受的等級時，用 `send_reasoning_effort = false`。

請求一律以串流方式送出。Strata 的代理會切斷超過 5 分鐘的非串流請求，回傳 HTTP 502；改用串流後，長時間的回答也不受影響。`request_timeout_secs` 現在的意思是「模型多久沒送任何資料就放棄」。

## 單一專案一鍵設定（建議）

不是每個專案都適合交給地端模型，所以 handdown 一律逐專案啟用，**不寫任何全域設定**。在專案裡執行：

```bash
handdown init                              # 設定 Claude Code、Codex、Antigravity CLI
handdown init --target claude,codex        # 只設定部分 client
handdown init --local                      # 完全不動 git：檔案全部列進 .git/info/exclude（見下）
handdown init --verify "make test"         # 指定驗證指令（預設依專案類型自動偵測）
handdown uninit                            # 移除 init 加過的所有東西
```

在子目錄執行也可以，會往上找到 git repo 的根目錄。寫入的檔案如下：

| Client | 檔案 | 內容 |
|---|---|---|
| Claude Code | `.mcp.json` | 註冊 `handdown` |
| Claude Code | `.claude/settings.local.json` | 預設啟用這個 server，允許它的工具和 `handdown wait` 直接執行（不進 git，只影響你自己） |
| Claude Code | `CLAUDE.md` | 委派說明段落 |
| Codex | `.codex/config.toml` | `[mcp_servers.handdown]`，並設 `default_tools_approval_mode = "approve"`（沒有這行時，`codex exec` 會拒絕呼叫 handdown 的工具） |
| Codex / Antigravity | `AGENTS.md` | 委派說明段落 |
| Antigravity CLI | `.agents/plugins/handdown/` | 工作區 plugin（`plugin.json` + `mcp_config.json`） |
| Claude Code | `.claude/skills/handdown/` | `handdown` skill（見下） |
| Codex / Antigravity | `.agents/skills/handdown/` | 同一個 skill；Codex 另有 `agents/openai.yaml`，讓它不會自己叫用 |
| 共用 | `.handdown.toml` | `verify` 指令；為 Rust 專案新建檔案時另有 `check` |

- **指定委派（`handdown` skill）：** 在 Claude Code 或 Antigravity 打 `/handdown <任務>`，在 Codex 打 `$handdown <任務>`，agent 就會把這個任務交給地端模型。Claude Code 和 Codex 設定成不會自己叫用這個 skill；Antigravity 沒有這種設定，只能在說明欄請它等你指名。`init` 會改寫它自己寫的檔案；你自己的 `handdown` skill 不會被動到，`uninit` 也不會刪。目前只在 Claude Code 試過。
- **`--local`（完全乾淨）：** 個人使用、不想讓任何檔案進 PR 時用。所有 init 寫的檔案都列進 `.git/info/exclude`（只在你的 clone 有效，不碰共用的 `.gitignore`），`git status` 什麼都看不到。委派說明不再寫進 `CLAUDE.md` / `AGENTS.md`，改放各 client 的本機專用位置：

  | Client | `--local` 時說明放在 |
  |---|---|
  | Claude Code | `.claude/settings.local.json` 的 SessionStart hook，執行 `handdown guidance`（印出同一份說明）。實測被 git 忽略的 `CLAUDE.local.md` 和 `.claude/rules/` 讀不到，所以用 hook |
  | Codex | `.codex/config.toml` 的 `developer_instructions`（既有內容保留，我們的段落用同一組標記包住） |
  | Antigravity | `.agents/rules/handdown.md`（`trigger: always_on`，整份檔案由 init 擁有） |

  已經被 git 追蹤的檔案（例如專案原本就有 `.mcp.json`）exclude 擋不住，init 會警告但照常寫入。`init` 在 `--local` 和一般模式之間切換時，會自動移走另一種形式的說明，不會載入兩份；`uninit` 不需要旗標，兩種形式都清（包含 exclude 區塊）。Claude Code 的 hook 要 `handdown` 在 PATH 上。如果一般模式留下的說明已經被 commit 進 `CLAUDE.md` / `AGENTS.md`，`--local` 不會去改這些已追蹤的檔案，只會提醒你自己移除那段，否則說明會載入兩次。Codex 的專案設定會蓋過全域設定，所以如果你在 `~/.codex/config.toml` 設了自己的 `developer_instructions`，在 local 模式的專案裡它可能被專案的值取代（這點沒有實測）。
- **主動委派：** 說明段落會告訴雲端 agent，有指令能檢查完成與否、又要讀很多或寫很多的工作，就算跨很多檔案也主動交給 `delegate_task`；指令判斷不了的（需求、設計、畫面像不像設計稿、最後審查）留給自己做。段落用 `<!-- handdown:start -->` / `<!-- handdown:end -->` 包住，重跑 `init` 只會更新這一段。
- **不破壞既有內容：** 既有設定裡的其他 server、TOML 註解、說明檔原本的文字都會保留。任何一個檔案解析失敗，就整個中止，一個檔案都不寫。`uninit` 後專案會回到 init 前的狀態，只有一個例外：JSON 檔如果原本不是 2 格縮排，會被重新排版。
- **verify 自動偵測：** `Cargo.toml` → `cargo check && cargo test --quiet`；有 test script 的 `package.json` → `npm test`；Python → `pytest -q`；Go → `go build ./... && go test ./...`；.NET（根目錄有 solution 或 project 檔）→ `dotnet build && dotnet test`；`pom.xml` → `mvn test`；Gradle → `gradle test`（Maven、Gradle 有 wrapper 就用 wrapper）。根目錄沒有建置檔時，`init` 會往下看一層目錄，每個子資料夾用 `&&` 串成一段指令，例如 `cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test`（第一段失敗後面的就不跑）。已經有 `.handdown.toml` 時不會覆蓋，要覆蓋就加 `--force`。
- **Codex：** 要在 Codex 把這個專案設為 trusted，`.codex/config.toml` 才會生效。
- **Claude Code：** 專案也要先被信任（在專案裡以互動模式開一次 Claude Code，接受信任對話框），`.claude/settings.local.json` 裡的允許規則才會生效。
- **Antigravity CLI：** 實測過，在專案裡看得到 handdown 的工具，專案外看不到。**Antigravity IDE** 是否也會讀 `.agents/plugins/` 還沒驗證。
- **已經設定過的專案：** 升級 handdown 後要重跑一次 `handdown init`，才會更新說明段落（下放範圍、等待方式、任務分級、`continue_task`、回答 `needs_input`）以及 Claude Code 的權限。

### Git worktrees

使用 `handdown init --local` 時，handdown 會在 git common directory 安裝 `post-checkout` hook。用 `git worktree add` 建立新 worktree 後，會自動取得 main checkout 的 local 設定（需要 `handdown` 在 `PATH` 上）。對於已存在的 worktree，請在裡面執行 `handdown init --from-main`。既有的非 handdown `post-checkout` hook 或非空的 `core.hooksPath` 不會被改動；指令會回報如何自行加上 hook 行。Claude Code 自己建的 worktree（`claude --worktree`、桌面版、subagent）不會執行這個 hook，所以 `init --local` 另外把同一批檔案列在 `.worktreeinclude`，由 Claude Code 複製。有進 git 的 `.worktreeinclude` 不會被改動。`.handdown.toml` 只會複製一次，main checkout 之後的修改不會同步。

## 模型實測紀錄：`handdown models`

不確定一個任務值不值得委派？實測紀錄會告訴你同類任務在你的 GPU 上表現如何。

```bash
handdown models            # 這台電腦 GPU（名稱和 VRAM 來自 [hardware]）的紀錄
handdown models --all      # 資料裡的所有 GPU
handdown models --by-size  # 每個任務類型再照大小分列
```

每個模型一段：每個任務類型一組，`public` 行是其他人的提交（打包在程式裡），`local` 行是這台電腦自己的跑 record（照 `stats --export` 的規則合併），最後是 `setups (public):` 行，列 server、RAM、reasoning、context window、提交次數、任務數和各組中位數秒數範圍。已回報滿 10 個任務才顯示交付率；`unused` 是 partial 加 failed；`K not rated` 是還沒回報的。沒有 GPU 欄位的本機紀錄不列，結尾一行寫略過幾筆。沒有任何紀錄的 GPU 會直接說明；查不到 GPU 時列出全部，並提示用 `handdown config --gpu ... --vram-gb ...` 設定。不會連網，也不會送出任何資料。

`handdown_status` 會在最後附目前設定模型在這張卡上的簡短區塊：每個任務類型一行，`public` 和 `local` 的「交付/已回報」兩個數字，最後一行 `details: handdown models`。讀本機紀錄失敗不會讓這個呼叫失敗。

### 分享你的紀錄

`public` 的紀錄是大家投稿來的。想把自己的電腦加進去：

1. 先用 `handdown config --gpu "..." --vram-gb ... --ram-gb ...` 設定硬體。沒有 GPU 的紀錄永遠不會被 `handdown models` 比對到。
2. 執行 `handdown stats --export`，不要加 `--last`：檔案裡是這台電腦的全部累積紀錄。
3. 送出之前先看過檔案。裡面是按設定分組的次數和中位數、硬體，以及你自己設定裡的 `server` 和 `model` 名稱；不包含專案名稱與路徑、任務文字、task id 和時間（見[參考資料的 `stats --export`](reference.zh-TW.md)）。`model` 名稱外觀像路徑時，只會留下最後一個元件。
4. 兩種方式選一種：開[「Share model records」issue 表單](https://github.com/WayneWu1017/handdown/issues/new/choose)貼上 JSON，或開一個 pull request，只加 `data/models/submissions/<帳號>.json`（`<帳號>` 是你的 GitHub 帳號、小寫；第二台電腦是 `<帳號>-2.json`）。不用跑任何腳本。issue 最多 65,536 個字元，超過的檔案要改用 pull request。
5. 同一台電腦再投稿一次，會用同一個檔名覆蓋原本的檔案，舊紀錄不會被算兩次。
6. 0.20.0 以前版本的紀錄會被略過；你的資料會在下一個版本進入 `handdown models`。

## 省額度的用法建議

- 規劃（brainstorming、寫計畫）做完之後，開一個乾淨的新對話再執行計畫。雲端每一輪都要重讀整段對話，context 從 180k 掉回 30–50k，每一輪的成本就少 3、4 倍。
- 驗收靠 verify 和 `git diff --stat` 抽檢，不必把整個檔案讀進雲端 context。報告在整個 diff 不超過 600 行且 48000 bytes 時會附 `diff:`，那就是除了 `not in the diff:` 那行列出的檔案（二進位檔或過大檔；用 `git diff --stat` 或打開檔案抽查）以外的每個檔案的完整改動。出現 `diff omitted:` 這行、或完全沒有 `diff:` 時，用 `git diff` 抽檢。
- 單一檔案的改動給 `max_tool_calls: 30`，更大的任務就不要填。撞限的任務用 `continue_task` 接著做，不要重新委派。
- 派大不派小。約 40 行以內的修改，雲端自己 `edit_file` 一次就好；寫規格、等待、讀報告的來回比它還貴。適合委派的是有指令能檢查完成與否、行為和介面已經決定的單一任務，而且要讀很多雲端還沒讀過的程式（例如跨檔功能），或要寫很多（300 行以上、大量重複測試）。雲端已經讀完、幾步就好的事自己做。
- 前端大頁面可以分層委派（型別與資料、展示元件、頁面整合），每層各自驗證。[某個專案](reports/field/2026-12-21-v0.12.0-vue-primevue.md)這樣做之後，地端寫的行數保留比例比先前單筆任務高很多；那不是對照實驗。
- 任務要改一個後面任務還依賴的介面時，任務書先寫好過渡做法。
- 想清楚 `verify` 要測到什麼：腳本要有真的檢查得到腳本的指令，處理文字的要涵蓋非 ASCII 輸入。`verify` 在 Windows 用 `cmd /C`、其他系統用 `sh -c` 執行，shell 邏輯請寫成專案內的腳本。
- 測試和實作放在同一個任務裡，不要拆成「先派 RED、再派實作」兩次委派，除非你一定要先看到失敗的狀態。拆開會讓來回次數加倍。
- 地端偶爾會寫錯（位元欄位、不熟的語法），報告裡的 verify 結果和 `git diff` 抽檢還是要看，不要因為「已經委派了」就跳過。

這幾條來自一次實測：11 筆任務、約 1,900 行有效程式碼由地端寫完，詳見 [這份現場實測](reports/field/2026-12-04-v0.1.0-rust-tauri-windows-service.md)。節省的主要是地端消化掉的「讀檔、改碼、編譯失敗、再改」迴圈，這些迴圈不會堆進雲端的對話 context；但細拆的委派和需要雲端兜底的錯誤會抵銷一部分，所以派法決定淨省多少。

## 地端模型能做的事

- 唯讀：`read_file`、`list_dir`、`grep`、`glob`（遵守 `.gitignore`、略過二進位檔），只能存取專案根目錄內的檔案，`.git/` 和 `.handdown/` 不能碰。直接放在根目錄下、被根目錄 `.gitignore` 隱藏的獨立 git repo 照樣會被搜尋，裡面用他自己的 `.gitignore`。
- 不能改會在這台電腦執行指令、或指揮你的 agent 的檔案（可以讀）：專案根目錄的 `.handdown.toml`、`.mcp.json`、`.vscode/`；任何資料夾裡的 `.claude/`、`.codex/`、`.agents/`、`CLAUDE.md`、`CLAUDE.local.md`、`AGENTS.md`、`AGENTS.override.md`、`GEMINI.md`。有沒有開上網都一樣，這類修改交給雲端 agent。
- 設了 Exa 金鑰後，還可以搜尋和讀信任網站：見[上網搜尋](optional-features.zh-TW.md#上網搜尋選配)。
- 唯讀查看相依套件原始碼：這幾個工具也接受 `dep:<套件>/<路徑>`（例如 `dep:windows-sys/src/lib.rs`），讓模型確認套件實際的 API，不用猜 module path。`list_dir` 的 `dep:` 會列出可用的套件；同一套件有多個版本時要寫 `dep:套件@版本`。範圍只有專案 `Cargo.lock` 列出、而且本機 `$CARGO_HOME/registry/src`（沒設就是 `~/.cargo`）裡已經有的 Rust registry 套件：git 與 path 依賴不列，沒 build 過的套件找不到，也不會下載。`dep:` 的搜尋不套用 `.gitignore`，`grep` 與 `glob` 超過 10 秒會中止並提示縮小範圍。寫入類工具碰到 `dep:` 一律拒絕。
- 改檔：`edit_file`（精確 search/replace，保留 CRLF/LF 換行；`old_text` 必須只出現一次，除非設了 `replace_all`：那會把這個字串在該檔案全部換掉，子字串也算，零次則回錯誤；也可以帶 `edits` 一次改一個或多個檔案的多個地方，每個項目可以有自己的 `path`（沒帶就用最外層的 `path`），上限 50 項，依序套用、全有或全無：每一項都比對成功後才會寫入）、`create_file`、`delete_file`（刪一個檔案）、`move_file`（搬移或改名一個檔案，目的地不能已存在，不會更新 import 或引用）、`move_lines`（把一個檔案的一段行剪下貼到另一個檔案，目的地不存在時會建立；必須給出首行與末行的文字，行號過期時會被拒絕；換行風格跟目的地；不會更新 import 或引用）。刪除、搬移與 move_lines 只處理單一檔案，不處理目錄與符號連結，都能被 `revert_task` 還原。
- 清單：`todo_write`（模型自己的步驟清單，整份取代；不改檔案，也不會替它驗證）。
- **沒有 shell。** 只有 server 會執行指令：設定裡的 verify、`check`，以及[具名指令](#設定)（模型只能觸發 `check` 和具名指令，不能改內容）；逾時會殺掉整個程序樹。
- 每個任務的工具呼叫輪數、驗證次數、總時間都有上限。不論結果如何，修改都會保留，不自動 commit。

## 安裝與更新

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

## 疑難排解

- 先呼叫 `handdown_status`，確認 server 連得上。
- log 在資料目錄的 `logs/handdown.log`。每個任務另外有一份 `logs/<task_id>.jsonl`，記錄每一輪的工具呼叫、token 數和 `cache_n`。
- 想看更詳細的 log：設定環境變數 `HANDDOWN_LOG=debug`。

## 更多

- [選配功能](optional-features.zh-TW.md)：上網搜尋、畫面檢查、codegraph
- [參考資料](reference.zh-TW.md)：設定細節、雲端 agent 拿到的工具、等待結果、失敗原因與 stats、全域接 client、從 llm-bridge 升級
