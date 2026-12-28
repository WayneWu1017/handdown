# handdown 參考資料

[English](reference.md) | 繁體中文

需要時再查的細節；基本用法見[使用說明](usage.zh-TW.md)。

## 設定細節

它只改全域設定檔 `[llm]` 的這四個鍵，有輸入 Exa 金鑰時再寫 `[web] exa_api_key`（見[上網搜尋](optional-features.zh-TW.md#上網搜尋選配)），有輸入 GPU、VRAM 或 RAM 時寫 `[hardware]`（在 Exa 金鑰之前問，只有 server 在遠端或偵測不到時才問）；檔案裡的註解和其他設定都保留。互動模式問 model 之前會先向 server 查一次模型清單當提示。寫完會對 `<base_url>/models` 試連一次：連不上只警告，值照樣存。`limits`、`reasoning_effort` 等其他設定要手動編輯（見下面的範例檔）。**換 server 後，已經開著的 Claude Code / Codex 要重開才會用新設定。**

全域設定檔的 `[hardware]` 紀錄 server 使用的 GPU 名稱、總 VRAM 和系統 RAM（GiB）。請用 `handdown config --gpu/--vram-gb/--ram-gb` 設定，不必手改 TOML；GPU 名稱為空、`vram_gb = 0` 或 `ram_gb = 0` 表示未知。這些值會附在每一筆新紀錄上，也用來分組 `stats --export` 的輸出。local server 可以用 `nvidia-smi` 偵測 GPU 與 VRAM，RAM 則從系統偵測（Windows `GlobalMemoryStatusEx`、Linux `/proc/meminfo`，其他系統為未知），四捨五入到 GiB、不往上湊成 2 的次方；RAM 偵測不依賴 nvidia-smi 是否成功。手動設定的值優先，remote server 不會觸發偵測這台執行 CLI 的電腦的 GPU（它的 RAM 永遠只用設定值）。用 `handdown config` 把位址換到另一台電腦時（所有本機位址都算這一台），三個值會清除；同一次指令有給新值的以指令為準。

**任務紀錄放在專案裡。** 每個任務的狀態、對話歷史（`continue_task` 要用）和修改前的快照（`revert_task` 要用）都在 `<專案>/.handdown/tasks/<task_id>/`。這個資料夾自帶一個內容為 `*` 的 `.gitignore`，所以不會進 git，也不需要改你自己的 `.gitignore`。地端模型讀不到、也改不了它。它跟 `.handdown.toml`（設定檔）是兩個不同的東西。`handdown uninit` 會保留 `.handdown/`，因為快照可能還用得到，不需要時自己刪掉。

**任務中途的快速檢查（選配）。** 地端模型有一個 `run_check` 工具，可以在 `finish` 之前隨時跑一次檢查，馬上看到編譯或型別錯誤，不必等到 `finish`。檢查指令用 `.handdown.toml` 的 `check`，沒設就退回這個任務的 verify 指令，兩者都沒有就不提供這個工具。模型不能自己指定指令。`check` 只該做編譯或型別檢查、不該修改檔案（改了的話，會和具名指令一樣被追蹤，見下文）；完整測試放在 `verify`：

```toml
verify = "cargo check && cargo test --quiet"
check = "cargo check --message-format short"
```

當 `init` 為 Rust 專案建立新檔案且偵測到 verify 指令時，也會寫入 `check = "cargo check --all-targets"`（包含全 Rust 的串聯子專案）；既有檔案不會改動。

`run_check` 不算驗證次數，`finish` 之後仍然照常跑 verify。每個任務最多呼叫 `max_check_calls`（預設 6）次，單次逾時 `check_timeout_secs`（預設 300 秒），兩者都在全域設定的 `[limits]`。每次呼叫算一次工具呼叫。模型用過的話，報告會多一行 `checks: 3 (last: passed)`。

**具名指令。** 除了 `run_check`，地端模型還有一個 `run_command` 工具，按名字執行固定指令，做任務時就能格式化、lint、跑單一測試或建置。不用寫任何設定：任務開始時從專案根目錄和下一層目錄偵測（被忽略和隱藏的目錄不看）。不過，直接放在根目錄下、自己帶 `.git` 的資料夾，即使被根目錄的 `.gitignore` 隱藏也一樣算：它照樣被搜尋、指令照樣被偵測，裡面用他自己的 `.gitignore`。

| 標記檔 | `format` | `lint` | `test` （有 `filter` 時） | `build` |
|---|---|---|---|---|
| `Cargo.toml` | `cargo fmt` | `cargo clippy --all-targets -- -D warnings` | `cargo test` (`cargo test {filter}`) | `cargo build` |
| `go.mod` | `gofmt -w .` | `go vet ./...` | `go test ./...` (`go test ./... -run {filter}`) | `go build ./...` |
| `pubspec.yaml` 含 `sdk: flutter` | `dart format .` | `flutter analyze` | `flutter test` (`flutter test --name {filter}`) | — |
| `pyproject.toml`, `setup.py`, `pytest.ini` | `ruff format .`\* | `ruff check .`\* | `pytest -q` (`pytest -q -k {filter}`) | — |
| `*.sln`, `*.slnx`, `*.csproj` | `dotnet format` | `dotnet format --verify-no-changes` | `dotnet test` (`dotnet test --filter {filter}`) | `dotnet build` |
| `pom.xml` | — | — | `mvn test` (`mvn test -Dtest={filter}`) | `mvn compile` |
| `build.gradle`, `build.gradle.kts` | — | — | `gradle test` (`gradle test --tests {filter}`) | `gradle build` |
| `package.json` | 只提供 scripts 裡有的 `format`、`lint`、`test`、`build`、`check`、`typecheck`：`<pm> run <名字>`；`test` 另有 filter（`<pm> run test -- {filter}`） ||||

\* 只有 `pyproject.toml` 有 `[tool.ruff` 區段時。`<pm>` 依 lock 檔決定是 pnpm、yarn 或 bun，其他用 npm。Maven、Gradle 有 wrapper（`mvnw`、`gradlew`）就用 wrapper。其他語言（C/C++、PHP、Ruby、Swift 等）不自動偵測，用 `[commands]` 設定。

模型只能選名字、目錄，以及有支援時的 `filter`：1–100 個字元，首字是 ASCII 英數或 `_`，其餘只能是英數和 `_ : . / -`。要改或新增指令就寫在 `.handdown.toml`：

```toml
[commands]
test = "cargo test --workspace"
gen-types = "node scripts/gen.mjs"                            # 自訂名稱
e2e = { run = "npm run e2e", filter = "npm run e2e -- {filter}" }
lint = ""                                                     # 關掉這個名稱
```

這裡設定的名稱會取代所有目錄裡同名的偵測結果，在專案根目錄執行。`commands = false`（寫在檔案最上層，不要放進任何表格裡）整個關掉 `run_command`。

執行方式和 `verify` 相同（同一套 shell、同樣的 `[env]`），在指令自己的目錄執行，時間上限是 `check_timeout_secs`。每個任務最多執行 `max_command_calls` 次（預設 12，在 `[limits]`，和 `run_check` 分開算）。任務改過某個 `package.json` script（或它的 `pre…`／`post…`）之後，該指令拒絕執行。報告會列出跑過哪些，例如 `commands: format (passed), test parser (failed)`。

**指令改到的檔案。** `run_command` 和 `run_check` 會比對執行前後的專案檔案。被改、新增、刪除、而且編輯工具沒寫過的檔案另外列在 `changed while commands ran`：handdown 分不出是指令改的還是別人同時在專案裡改的，所以 `revert_task` 會保留它們，`force` 為 true 才還原。編輯工具也寫過的檔案仍列在 `changed`；還原時只收回編輯工具的修改，`force` 才連同之前的變動一起收回。整份都是 CRLF 換行的文字檔，被指令改寫成 LF 時（Windows 上的 `gofmt -w` 就會），handdown 會換回 CRLF；除此之外沒有變動的檔案不算改動。能執行指令或指揮 agent 的檔案會直接寫回，被忽略的也一樣（被忽略的目錄內部不看）。那個改動可能是別人做的，所以寫回前會先把被蓋掉的內容存成任務資料夾裡的 `.bak` 檔，報告以 `WARNING` 行列出位置；存不下副本時，檔案保持原狀不動。`format` 指令，以及指令列或 `package.json` 腳本帶 `--fix`、`--write` 的具名指令，只保留任務改過的檔案的結果；其他被它動到的檔案會寫回指令執行前的內容，被蓋掉的內容會先存到任務資料夾裡，報告以 `WARNING` 行列出它們。如果有人在它執行期間改了其中某個檔案，它也會被寫回，請從存的副本還原。其他被忽略的檔案不追蹤，只有一個例外：在這種資料夾裡面執行的指令（工作目錄在它或它底下）裡的變動一樣會被追蹤，`revert_task` 也一樣能還原；從專案根目錄執行的指令則不追蹤這些資料夾裡的變動。編譯產物不論有沒有忽略規則都不追蹤：`node_modules`、`__pycache__`，以及帶標準 `CACHEDIR.TAG` 的資料夾（例如 Cargo 的 `target`）。指令如果改變了忽略規則，新檔案不記錄，避免 `revert_task` 刪掉本來就在的檔案。未忽略的檔案超過 100 MB 時，不提供 `run_command`，`run_check` 照常執行但不追蹤。指令執行期間你或另一個 client 改的檔案仍會出現在報告裡（`changed while commands ran` 那行和 diff）；兩個 agent 同時工作時，用各自的 git worktree。任務寫過的檔案若在兩個步驟之間被別人改過，報告會以 `also changed by someone else` 行列出，`revert_task` 不加 `force` 就不動它；指令執行期間的改動分辨不出來。

具名指令不是安全邊界：它用你的權限執行模型可能改過的程式（建置腳本、測試、`package.json` scripts）。

`finish` 之後的最後一次驗證有自己的時間上限：`[limits]` 裡的 `verify_timeout_secs`（預設 600 秒，同時受任務剩餘時間限制）。驗證卡住（例如測試死鎖）時，時間到就會被停掉，算一次失敗的嘗試，並且告訴模型這是卡住而不是一般失敗，讓它去找死鎖或永遠等不到的等待，不要再跑一次同樣的指令。

verify 或 check 失敗時，給模型和報告的是輸出的摘要，不是最後幾行：先去掉 ANSI 彩色碼，失敗行（`FAIL`、`error:`、`--- FAIL`、`panicked at`、`✕` 等，前後各留 8 行）的區塊排在最前面，最後再放輸出的結尾；跳過的地方標成 `… (N lines omitted)`，每行截到 300 字元。輸出長到放不下時，會先把同一原因的測試失敗（4 個以上）收合：保留第一個的全文，前面加一行寫明總數和幾個測試名稱（支援 `cargo test`、pytest、不加 `-v` 的 `go test`、Jest）。只有訊息完全相同才收合，數值不同的斷言仍分開列。模型拿最多 120 行，給雲端的報告拿精簡的 40 行。指令若留下在背景執行的行程，handdown 會在指令結束時把它們停掉，並在輸出的最後註明（`note: handdown stopped processes the command left running.`）。

verify 失敗之後，如果模型再次 `finish` 而自從那次 verify 以來沒有任何成功的檔案修改（`edit_file` / `create_file` / `delete_file` / `move_file`），就不會跑 verify、也不算一次驗證次數：回覆會告訴模型自從失敗的驗證以來沒有任何改變、要去改錯誤指標的檔案，再呼叫 finish 就會照跑 verify。每個失敗的 verify 只拒絕一次；下一次 `finish` 即使沒改東西也會照跑 verify（失敗可能是偶發測試）。

**保護驗收測試（選配）。** 模型如果能改測試，verify 通過就說明不了什麼。把不准改的測試列出來：

```toml
protected_tests = ["tests/acceptance/", "tests/api_contract.rs", "*.golden"]
```

用 `.gitignore` 語法，相對專案根目錄，一律用 `/`：沒有 `/` 的 pattern 比對任何深度，`!` 可排除，Windows 和 macOS 不分大小寫。不可能生效的寫法（反斜線、磁碟代號）會讓委派直接報錯。模型會被告知這份清單；編輯工具拒絕修改、刪除、搬移符合的檔案，也拒絕在符合的路徑下新建。`run_command`、`run_check` 改到的會還原並列在 `WARNING` 行，verify 和畫面檢查指令改到的也會還原；若是 verify 改的，回報會要求你自己重跑一次，因為那次結果是在被改過的內容上跑出來的。和其他受保護檔案一樣，指令執行期間別人做的修改也會被還原，被換掉的內容留在任務資料夾裡。build 產物（`node_modules`、`__pycache__`、有 `CACHEDIR.TAG` 的資料夾）不受保護。

只能保護整個檔案：保護不了原始碼裡的測試模組，也擋不住從旁邊影響測試（改 build 設定、在上層新增 `conftest.py`、讓程式偵測測試環境），所以 diff 還是要看。舊版 handdown 會忽略這個設定。

**`tests:` 行。** 任務改了檔案時，回報會說既有測試有沒有被改、新增了哪些測試、測試和實作是否一起寫，例如 `tests: existing tests changed: tests/api.rs; new tests: src/lib.rs (inline); tests and implementation written together`。測試檔靠資料夾和檔名判斷（加上 `protected_tests`）；Rust 檔案裡的行內 `#[cfg(test)] mod` 也算。

client 啟動得比工具安裝早，導致 verify 拿到舊的 PATH 時，可以在 `.handdown.toml` 加上 `[env]`。這些環境變數只套用到 verify 指令。`${NAME}` 會換成 handdown 自己看到的值，沒有這個變數就換成空字串：

```toml
verify = "cd mobile && flutter test"

[env]
PATH = 'C:\Users\me\flutter\bin;${PATH}'   # 單引號：反斜線照字面
```

## 接上 client（全域，不建議）

想讓每個專案都能用時，才用下面的全域設定方式。一般建議改用上面的 `handdown init`。

**Claude Code**

```bash
# Windows
claude mcp add --scope user handdown -- "%USERPROFILE%\.cargo\bin\handdown.exe"
# Linux
claude mcp add --scope user handdown -- ~/.cargo/bin/handdown
```

**Codex**：在 `~/.codex/config.toml` 加上

```toml
[mcp_servers.handdown]
command = 'C:\Users\<you>\.cargo\bin\handdown.exe'   # Linux: "/home/<you>/.cargo/bin/handdown"
tool_timeout_sec = 120
```

**Antigravity**：在 MCP 設定（Manage MCP Servers → View raw config）的 `mcp_config.json` 加上

```json
{
  "mcpServers": {
    "handdown": { "command": "C:\\Users\\<you>\\.cargo\\bin\\handdown.exe" }
  }
}
```

## 提供給雲端 agent 的工具

| 工具 | 用途 |
|---|---|
| `delegate_task` | 交辦任務，參數有 `project_root`、`task`，選填 `files`、`verify`、`wait_secs`、`reasoning`（`none`/`low`/`medium`/`high`）、`max_tool_calls`、`timeout_secs`、`task_type`（`single_file`/`cross_file`/`ui`/`tests`/`refactor_fix`/`data_script`）和 `size`（`small`/`medium`/`large`）（`max_tool_calls` 和 `timeout_secs` 不能超過全域上限）。`task_type` 和 `size` 描述工作內容並會紀錄到 export；`size` 是動手前的估計。server 在有 `.handdown.toml` 的專案目錄裡執行時，沒給 `project_root` 就用該目錄，報告會註明。45 秒內完成就直接回傳報告，否則回傳 `status: running`、task id 和目前進度 |
| `continue_task` | 接續已經結束的任務：同一個 task id，保留已經改的檔案和地端模型讀過的內容。參數有 `task_id`，選填 `instruction`、`extra_tool_calls`、`wait_secs`。`gave_up` 或 `verify_failed` 而且方向對的時候用它，不必重做；`success` 之後想補一點東西也可以；任務結束在 `needs_input` 時也用它回答（`instruction` 帶你的答案，此時必填）。`revert_task` 還原的是整個任務（所有次的接續） |
| `await_task` | 繼續等一個任務，用長輪詢（最多 50 秒） |
| `cancel_task` | 中止任務，最多等 10 秒讓它收尾，已經做的修改會保留。任務已經結束時會回傳它實際的狀態 |
| `revert_task` | 還原任務改過的檔案。任務結束後又被別人改過的檔案會跳過，只在指令執行期間變動的檔案會保留；加 `force=true` 才一併處理 |
| `handdown_status` | 檢查 Strata 連不連得上，列出執行中的任務和各自的進度，以及這個 session 裡等你回答（`needs_input`）的任務 |
| `report_outcome` | 檢視已委派任務後，紀錄結果。參數有 `task_id`；`delivery`（`independent`/`assisted`/`partial`/`failed`）、`task_type`、`size`、`shortfall_cause`（`unclear_task`/`model_limit`/`task_too_large`/`verify_or_env`/`other`，任務沒有第一次就做對的主要原因；第一次就做對就不用填）和 `delegate_again`（`yes`/`split`＝先拆小再委派/`no`，會不會再委派類似任務）至少要給一項。delivery 描述最終結果如何產生，type 和 size 可修正先前的分類，但不應因為結果好壞而改。修正另存到 `corrections.jsonl`，`stats --tasks` 和 `stats --export` 會使用 |

任務還在跑的時候，回傳的文字會附上進度：

```
task: 01a2...
status: running
now: model thinking (2.1k tokens this turn)
progress: turn 18, tool calls 23/160, verify 1/3, 6m12s of 60m00s
context: 46.3k tokens
last tool: edit_file src/parser.rs
To wait without polling, run `handdown wait 01a2...` as a background command ...
```

報告範例：

```
task: 019ad3...
status: success
changed: src/lib.rs (+18 -3)
verify: `cargo test --quiet` passed
work: 8 model turns, 9/160 tool calls, 1/3 verify attempts, 1m05s
time: model 47s (72%), verify 11s (17%), tools 5s (8%), other 2s (3%)
local model: iq3_s (strata), reasoning medium, peak context 7.2k tokens, output 2.4k tokens (reasoning 1.1k)
note: parse_percent now returns Result ...
```

- `work:` 後面的 `time:` 一行顯示這次任務的時間花在哪裡：模型、工具、快照、檢查、verify 與截圖，各自附上占總時間的百分比；不到 1 秒的階段不列出。
- 報告的 `changed:` 會標出新檔與被刪的檔：`src/new.rs (new, +40)`、`src/old.rs (deleted, -30)`。搬檔會顯示成一個 `deleted` 加一個 `new`。
- 剩下的 tool calls 或時間不多時，地端模型會收到一次提醒，要它停止探索、盡快收尾。
- tool calls 用完時，只要有改檔，handdown 仍會跑一次 verify，這時報告會寫 `(run after the tool-call limit)`。verify 通過就回報 `success`，並在 `note` 註明模型沒有自己呼叫 finish、內容可能不完整，要對照 diff 檢查；verify 沒過仍是 `gave_up`。因為時間到而停止時則不跑 verify。
- verify 失敗時看到的是保留錯誤的摘要（見 verify 一節）：模型最多 120 行，報告的 `verify: … FAILED` 區塊最多 40 行。verify 失敗後、沒有任何檔案修改就再次 `finish`，會被拒絕一次且不計驗證次數。
- 地端模型也可以用它的 `ask_cloud` 工具把任務暫停來提問：任務這時結束在 `needs_input`，報告裡會有 `question:` 一行寫出問題。用 `continue_task` 回答，把答案放在 `instruction`（此時必填）；答案會送給模型，任務保留已經改的檔案。整個任務（所有次的接續）最多問 `[limits] max_questions` 次（預設 1，`0` 表示模型完全拿不到這個工具）。舊版讀不懂這個狀態的任務，所以同一台電腦上的 handdown 要一起升級。
- 第 3 次出現完全相同的呼叫（同一個工具、同一組參數、同一個結果，中間沒有任何檔案變動）時，模型會收到一次提醒，要它換個做法；第 5 次則直接停止任務，回報 `gave_up`。
- 對話用到模型 context window 的 75% 時，模型會收到一次提醒，要它盡快收尾；到 90% 時任務直接停止，回報 `gave_up`，不應再繼續（應把剩下的工作委派成新任務）。context window 取自 `[llm] context_length`，否則取自伺服器的 `/models`（`ollama` 則在模型載入後取自 `/api/ps`）；都拿不到時就沒有這個守護。伺服器因為放不進 context window 而拒絕請求時，任務也一樣這樣結束。報告裡的 `peak context X of Y tokens` 就是它用的上限。如果你的 server 回報的是多個 slot 共用的總量（llama.cpp 的 `--parallel`），請自己填 `context_length`。
- `local model:` 那一行最後的 `prompt computed … (cache hit …%)` 是地端 GPU 實際算了多少 prompt，以及 prefix cache 的命中率。只要有任何一輪沒回報 cache 資訊就整段省略。
- 超過 256 KiB 的檔案，`read_file` 沒給 `start_line` / `end_line` 就會拒絕，並叫模型先用 `grep` 找位置。`grep` 的命中行超過 300 字元會截斷。`node_modules` 不擋（有些框架的文件就放在裡面）。

## 等待委派結果（不輪詢）

每次 `await_task` 都會讓雲端 agent 把整段對話重讀一遍，長任務反覆輪詢很耗額度。改用 `handdown wait <task_id>`：它會一直等到任務結束，然後印出跟 `await_task` 一樣的報告。等待期間不會輸出任何東西。把它當成背景指令執行，就不必輪詢：

| Client | 做法 | 雲端呼叫次數 |
|---|---|---|
| Claude Code | Bash 工具設 `run_in_background: true`，指令結束時會收到通知 | 0 次輪詢 |
| Antigravity CLI | `run_command` 設 `WaitMsBeforeAsync: 500`（在專案目錄裡執行），然後結束這一輪，指令結束時會被自動叫醒 | 0 次輪詢 |
| Codex CLI | 先 `exec_command`，再用 `write_stdin`（`chars` 留空、`yield_time_ms: 300000`）等待，指令一結束就會返回 | 每 5 分鐘最多 1 次 |
| 其他 | `await_task` | 每 50 秒 1 次 |

- exit code：0 表示任務已結束（不論成功或失敗，結果寫在報告裡）；2 表示找不到這個 task id；3 表示 `--timeout-secs` 先到了。
- `handdown init` 寫進 CLAUDE.md / AGENTS.md 的說明已經包含上表，雲端 agent 會自己照做。
- `wait` 會從目前的工作目錄往上找 `<專案>/.handdown/tasks/<task_id>/`，所以在專案裡執行就找得到，sandbox 看不到全域資料目錄也沒關係。找不到時才去查全域資料目錄的索引（如果你只在 MCP client 的設定裡設了 `HANDDOWN_DATA_DIR`，要讓 `wait` 也拿到同一個環境變數）。
- 一次委派好幾件獨立任務時，用一個指令等全部：`handdown wait <id1> <id2> ...`。全部結束才返回，報告依命令列的順序印出，之間空一行；有任何 id 找不到就直接 exit 2；`--timeout-secs` 到期時 exit 3，已結束的印報告，還沒結束的印進度。同一個專案的任務本來就是排隊一個一個跑，這樣做省的是雲端被叫醒的次數，不是執行時間。

## 任務為什麼沒成功，與 stats

委派出去的任務沒有以 `success` 結束時，報告裡會多一行 `failure:`，用 handdown 確定知道的事實（最終狀態、模型為什麼被停下、驗證指令怎麼結束）標出原因，並寫出下一步：`failure: <種類> — <下一步>`。`success` 與 `needs_input` 沒有這一行。十種種類與各自的建議：

| 種類 | 發生了什麼 | 下一步 |
|---|---|---|
| `verify_failed` | verify 指令以非零 exit code 結束 | 讀下面的錯誤；若改動方向是對的，就叫 continue_task |
| `verify_timeout` | verify 超過 `verify_timeout_secs` | 讓它變快，或調高 `verify_timeout_secs`，再叫 continue_task |
| `verify_command_not_found` | verify 指令根本沒有啟動（不存在） | 修好 `.handdown.toml` 的 `verify` 或改用可用的指令；程式碼可能是好的 |
| `tool_limit` | 模型撞到 `max_tool_calls` | 用 extra_tool_calls 叫 continue_task，或把任務拆小 |
| `time_limit` | 任務時間用完了 | 叫 continue_task 繼續，或把任務拆小 |
| `repeated_call` | 模型一直重複同一個呼叫 | 用能解開它的指示叫 continue_task，或自己修 |
| `context_full` | context window 塞滿了 | 把剩下的工作委派成新任務；不要再 continue_task |
| `model_server` | model server 回應不了 | 用 handdown_status 檢查 model server，再叫 continue_task |
| `cancelled` | 任務被取消 | 叫 continue_task 恢復，或 revert_task 復原 |
| `other` | 以上都不是（例如被中斷） | 讀下面的說明 |

**每一輪都會留下來。** 每一輪結束時，handdown 會往 `<data>/stats.jsonl` 附加一行數字，並把這一輪的報告存成任務資料夾（`<專案>/.handdown/tasks/<task_id>/`）裡的 `report-<輪次>.txt`。紀錄裡只有數字與識別資訊：handdown 版號、任務 id 與專案路徑、是這個任務的第幾輪、開始與結束時間、最終狀態與失敗種類、模型名稱、輪數、工具呼叫次數、驗證次數、各階段花的時間，以及 prompt / cached token 數。較新的紀錄還會有 server、推理等級、context window、peak context、completion tokens、最大工具呼叫次數、任務類型與大小、異動檔案數、新增與刪除行數、語言，`[hardware]` 的 GPU、VRAM 和系統 RAM，以及 check 與 verify 指令在未異動檔案上重複執行的次數（`check_runs`、`check_repeats`、`verify_repeats`；`verify_attempts` 就是 verify 的執行次數）。**不含任務文字、程式碼、指令內容或指令輸出。** 程序被殺掉的那一輪不記；舊任務不回填；紀錄寫不進去（例如資料目錄唯讀）不會影響任務結果。程序被殺留下的半行會直接跳過，不會混進下一筆。

`handdown stats` 把這些紀錄彙總起來：

```bash
handdown stats                   # 這台電腦紀錄的全部
handdown stats --last 30d        # 只算最後一輪在時間範圍內結束的任務（30d 或 12h）
handdown stats --project D:\repo # 只算這個專案（或子資料夾）的任務；資料夾已刪除仍照路徑比對
handdown stats --json            # 同樣的數字，印成 JSON
handdown stats --tasks           # 按最新任務排序，附狀態、delivery 和專案
handdown stats mark TASK_ID --delivery independent --type cross_file --size medium
                                 # 用命令列記下相同的審查者判斷
handdown stats mark TASK_ID --shortfall-cause model_limit --delegate-again split
                                 # 兩個事後回報的判斷；五個欄位至少要給一項
handdown stats --export          # 在目前目錄寫出 handdown-export.json
handdown stats --export results.json
                                 # 指定檔案；已有檔案會被覆蓋
```

```
handdown stats: 12 tasks, 15 runs (last 30d)
success: 9/11 (82%), 2 of them unverified
waiting for an answer: 1
continued: 3 tasks
failures: tool_limit 1, verify_failed 1
time per task: median 4m10s, p90 12m30s
time: model 71%, verify 15%, tools 5%, other 9%
prompt cache hit: 83%
repeated on unchanged files: check 3/20 (15%), verify 2/41 (5%)
skipped 2 unreadable lines
```

- 成功率的分母不算還在等答案（`needs_input`）的任務，所以全部都在等時顯示 `-`。`unverified` 是成功的任務裡，最後一輪沒跑過 verify 的個數。
- `continued` 是有 2 輪以上的任務數；每一輪各是一筆紀錄，所以繼續過的任務同時計入 `runs` 與 `continued`。
- 失敗次數以任務最後一輪計算，多到少排；`time per task` 是每個任務所有輪次的總時間（median 與 P90 用 nearest rank）；`time:` 只列四捨五入後 ≥1% 的階段、多到少排，格式同報告的 `time:`；`prompt cache hit` 只計算伺服器有回報 cache 資訊的那幾輪。
- `repeated on unchanged files` 計算所選任務的所有輪次裡，check 指令或 verify 指令在任務 touched 檔案的內容與上一次 check（或 verify）執行前完全相同時又執行了一次的情形（上一次可以在同一個任務較早的輪次）：重複次數 / 執行次數，百分比的捨入方式與其他地方相同。只有有新數字的紀錄才算；執行次數為 0 的部分不列，兩邊都是 0 時整行省略。`--json` 帶相同的原始數字。任務從未碰過的檔案被其他人改掉，不會被偵測到。
- `skipped` 是讀不出來的行數。

`stats --tasks` 以最新任務為先，列出狀態、delivery 和專案。`stats mark` 和 `report_outcome` 工具一樣，把 delivery、任務類型、大小、shortfall cause 和 delegate again 的判斷記到 `<data>/corrections.jsonl`；使用最新的修正，不改不變的 run 紀錄。早於任務最後一輪的判斷和 delivery 一樣視為過期。

`stats --export [FILE]` 寫出分組 JSON，並把相同的 groups 印成終端機表格（只有次數，沒有百分比），最後印出 skipped 任務數和檔案路徑。沒給 `FILE` 時，覆蓋目前目錄的 `handdown-export.json`。`--last` 和 `--project` 與 summary 選擇相同的任務；`--export` 不能和 `--json` 或 `--tasks` 一起使用。

匯出格式為 2（從 `ram_gb` 和兩個判斷次數物件開始）。每個 group 由 `server`、`gpu`、`vram_gb`、`ram_gb`、`model`、`reasoning`、`context_window`、`task_type`、`size` 和 `language` 來識別。它包含排序後去重的 `handdown_versions`（不含 build hash）、`tasks`、`continued`、verify 次數（`success`、`unverified`，失敗種類只列非零者），所有五個 delivery 次數（`independent`、`assisted`、`partial`、`failed`、`unconfirmed`），以及只在 JSON 裡、所有鍵都會出現的兩個事後判斷次數物件：`shortfall_cause`（`unclear_task`、`model_limit`、`task_too_large`、`verify_or_env`、`other`）和 `delegate_again`（`yes`、`split`、`no`），各自另有 `unreported` 計算沒有（或已過期）判斷的任務，以及 `secs`、`turns`、`tool_calls`、`max_tool_calls`、`peak_context`、`completion_tokens`、`files` 和 `lines`（新增 + 刪除）的 nearest-rank medians。缺少的值是 `null`；未知的任務類型和大小是 `unspecified`。同 task id 的 runs 會合併：秒數、輪數、工具呼叫次數和 completion tokens 相加，files 和 lines 取最後一輪，`max_tool_calls` 取最後一輪，`peak_context` 取所有輪次的最大值。檔案的 `note` 說明 verify 是任務當時的結果，delivery、shortfall_cause 和 delegate_again 則是事後回報。

export 不包含專案名稱與路徑、任務文字、task id 和時間。外觀像路徑的 model 名稱會縮短成最後一個元件（`D:\m\x.gguf`、`/home/a/x.gguf`、`~/m/x`、`x.gguf`），`Qwen/Qwen3-32B` 這類 id 會保留。沒有任何一輪含 `server` 的舊紀錄任務，以及最後狀態是 `needs_input` 的任務會被略過並計入 skipped；skipped 次數只印在終端機，不寫進 JSON。沒有可 export 的內容時不寫檔案，命令會說明原因。group 排序固定。

資料目錄在 Windows 是 `%LOCALAPPDATA%\handdown\data`，Linux 是 `~/.local/share/handdown/`（可用 `HANDDOWN_DATA_DIR` 改掉）。exit code：0（沒有符合的紀錄也是）；讀不到紀錄檔時 1；`--last` 不是 `30d` / `12h` 的格式或輸出旗標衝突時 2。

## 多個 client 同時用

每個 client session 會各自啟動一個 handdown 程序。Strata 一次只處理一個請求，其他請求會排隊。多個任務同時跑時，請求會輪流處理，Strata 的 prefix cache 不會因此被洗掉（實測過）。同一個 session 內，同一個專案的任務會依序執行。

執行中的任務每 15 秒會在狀態檔寫一次 heartbeat。因此另一個 client 的 `await_task`、`handdown wait` 都能等它結束。heartbeat 超過 60 秒沒更新時，等待的一方還會再觀察 20 秒，確認 heartbeat 一直沒恢復，才判定跑它的程序已經不在，把任務標成 `interrupted`。這段觀察期是為了避免電腦睡眠喚醒後，把還活著的任務誤判成中斷。要取消任務，只能從啟動它的那個 client 取消。

## 從 llm-bridge 升級

v0.10.0 以前叫 llm-bridge。不會自動搬移。

1. 舊的安裝網址和 `llm-bridge-update` 拿不到新版。用 [README](../README.zh-TW.md#安裝) 第 1 步的指令安裝。
2. 全域設定不會帶過來：重跑 `handdown config`，或把舊的 `config.toml` 複製到 `handdown config --show` 顯示的新位置。
3. 每個專案：
   - 把 `.llm-bridge.toml` 改名成 `.handdown.toml`；
   - 截圖指令裡的 `LLM_BRIDGE_SHOTS` 改成 `HANDDOWN_SHOTS`；
   - 執行 `llm-bridge uninit`，再執行 `handdown init`（原本用 `--local` 的照樣加）。
4. 重開已經開著的 Claude Code、Codex、Antigravity session。重開之前它們還在跑舊版，舊版不會保護 `.handdown.toml`。
5. llm-bridge 開始的任務，不能用 handdown 續做或還原。
6. 確認都正常後，可以刪掉舊的 `llm-bridge` 和 `llm-bridge-update` 執行檔、舊的 `llm-bridge` 設定與資料資料夾，以及各專案的 `.llm-bridge/`。
