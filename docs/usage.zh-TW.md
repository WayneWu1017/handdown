# handdown 使用說明

[English](usage.md) | 繁體中文

安裝與快速開始見 [README](../README.zh-TW.md)。這份是設定、server、client 和工具的完整說明。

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

它只改全域設定檔 `[llm]` 的這四個鍵，有輸入 Exa 金鑰時再寫 `[web] exa_api_key`（見[上網搜尋](#上網搜尋選配)），有輸入 GPU、VRAM 或 RAM 時寫 `[hardware]`（在 Exa 金鑰之前問，只有 server 在遠端或偵測不到時才問）；檔案裡的註解和其他設定都保留。互動模式問 model 之前會先向 server 查一次模型清單當提示。寫完會對 `<base_url>/models` 試連一次：連不上只警告，值照樣存。`limits`、`reasoning_effort` 等其他設定要手動編輯（見下面的範例檔）。**換 server 後，已經開著的 Claude Code / Codex 要重開才會用新設定。**

全域設定檔的 `[hardware]` 紀錄 server 使用的 GPU 名稱、總 VRAM 和系統 RAM（GiB）。請用 `handdown config --gpu/--vram-gb/--ram-gb` 設定，不必手改 TOML；GPU 名稱為空、`vram_gb = 0` 或 `ram_gb = 0` 表示未知。這些值會附在每一筆新紀錄上，也用來分組 `stats --export` 的輸出。local server 可以用 `nvidia-smi` 偵測 GPU 與 VRAM，RAM 則從系統偵測（Windows `GlobalMemoryStatusEx`、Linux `/proc/meminfo`，其他系統為未知），四捨五入到 GiB、不往上湊成 2 的次方；RAM 偵測不依賴 nvidia-smi 是否成功。手動設定的值優先，remote server 不會觸發偵測這台執行 CLI 的電腦的 GPU（它的 RAM 永遠只用設定值）。用 `handdown config` 把位址換到另一台電腦時（所有本機位址都算這一台），三個值會清除；同一次指令有給新值的以指令為準。

| | Windows | Linux |
|---|---|---|
| 全域設定 | `%APPDATA%\handdown\config\config.toml` | `~/.config/handdown/config.toml` |
| log、任務索引 | `%LOCALAPPDATA%\handdown\data\` | `~/.local/share/handdown/` |

全域設定的完整範例在 [`examples/config.toml`](../examples/config.toml)。Linux 機器要連別台電腦上的 Strata 時，改 `base_url` 就好，例如 Tailscale 位址。

每個專案可以在根目錄放一個 `.handdown.toml`，設定驗證指令（範例：[`examples/handdown.toml`](../examples/handdown.toml)）：

```toml
verify = "cargo check && cargo test --quiet"
```

**任務紀錄放在專案裡。** 每個任務的狀態、對話歷史（`continue_task` 要用）和修改前的快照（`revert_task` 要用）都在 `<專案>/.handdown/tasks/<task_id>/`。這個資料夾自帶一個內容為 `*` 的 `.gitignore`，所以不會進 git，也不需要改你自己的 `.gitignore`。地端模型讀不到、也改不了它。它跟 `.handdown.toml`（設定檔）是兩個不同的東西。`handdown uninit` 會保留 `.handdown/`，因為快照可能還用得到，不需要時自己刪掉。

驗證指令的優先順序：`delegate_task` 的 `verify` 參數 → `.handdown.toml` → 不驗證（報告會標示 unverified）。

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

**指令改到的檔案。** `run_command` 和 `run_check` 會比對執行前後的專案檔案。被改、新增、刪除、而且編輯工具沒寫過的檔案另外列在 `changed while commands ran`：handdown 分不出是指令改的還是別人同時在專案裡改的，所以 `revert_task` 會保留它們，`force` 為 true 才還原。編輯工具也寫過的檔案仍列在 `changed`；還原時只收回編輯工具的修改，`force` 才連同之前的變動一起收回。整份都是 CRLF 換行的文字檔，被指令改寫成 LF 時（Windows 上的 `gofmt -w` 就會），handdown 會換回 CRLF；除此之外沒有變動的檔案不算改動。能執行指令或指揮 agent 的檔案會直接寫回，被忽略的也一樣（被忽略的目錄內部不看）。那個改動可能是別人做的，所以寫回前會先把被蓋掉的內容存成任務資料夾裡的 `.bak` 檔，報告以 `WARNING` 行列出位置；存不下副本時，檔案保持原狀不動。`format` 指令只保留任務改過的檔案的格式化結果；其他被格式化工具動到的檔案會寫回指令執行前的內容，被蓋掉的內容會先存到任務資料夾裡，報告以 `WARNING` 行列出它們。如果有人在 format 執行期間改了其中某個檔案，它也會被寫回，請從存的副本還原。其他被忽略的檔案不追蹤，只有一個例外：在這種資料夾裡面執行的指令（工作目錄在它或它底下）裡的變動一樣會被追蹤，`revert_task` 也一樣能還原；從專案根目錄執行的指令則不追蹤這些資料夾裡的變動。編譯產物不論有沒有忽略規則都不追蹤：`node_modules`、`__pycache__`，以及帶標準 `CACHEDIR.TAG` 的資料夾（例如 Cargo 的 `target`）。指令如果改變了忽略規則，新檔案不記錄，避免 `revert_task` 刪掉本來就在的檔案。未忽略的檔案超過 100 MB 時，不提供 `run_command`，`run_check` 照常執行但不追蹤。指令執行期間你或另一個 client 改的檔案仍會出現在報告裡（`changed while commands ran` 那行和 diff）；兩個 agent 同時工作時，用各自的 git worktree。任務寫過的檔案若在兩個步驟之間被別人改過，報告會以 `also changed by someone else` 行列出，`revert_task` 不加 `force` 就不動它；指令執行期間的改動分辨不出來。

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

## 上網搜尋（選配）

設定 [Exa](https://exa.ai) 的 API 金鑰後，地端模型多兩個工具，做到一半可以查錯誤訊息或套件文件：

- `web_search`：在信任網站裡搜尋，回標題、網址和摘要。
- `web_fetch`：從 Exa 的快取讀信任網站的一個頁面。

```bash
handdown config --exa-key KEY         # "" 清除；注意：寫在指令列的金鑰會留在 shell 歷史
handdown config --show                # 只顯示有沒有設定，不顯示金鑰
```

設定後要重開已經開著的 Claude Code / Codex。`handdown_status` 會顯示 `web search: on (Exa)`，沒開的話會顯示原因。沒設金鑰，行為和以前一樣。

**哪些東西會離開你的電腦。** handdown 只連 Exa（`[web] base_url`），不會去連模型給的網址。Exa 會收到搜尋字串（最多 300 字元）和頁面網址，網址的 `?`、`#` 後面會先去掉。提示詞要求模型只送錯誤訊息、套件名、API 名，不送程式碼、路徑、密鑰，但那是對模型的要求，不是保證。送出過的字串和網址全部列在回報裡：

```
web: 1 search, 1 page
  search: tokio spawn_blocking panic
  fetch: https://docs.rs/tokio/latest/tokio/
```

被 handdown 擋掉的呼叫（不在清單的網址、超過 300 字元的查詢、次數用完）也會列出，標成 `(refused, not sent)`。出現清單外的網址，可能是模型讀到的文字在指揮它，請看一下 diff。被擋的最多列 5 筆。

**信任網站。** 預設是 `doc.rust-lang.org`、`docs.rs`、`developer.mozilla.org`、`docs.python.org`、`nodejs.org`、`typescriptlang.org`、`react.dev`、`go.dev`、`learn.microsoft.com`、`stackoverflow.com`、`github.com`，含子網域。只能讀 `https`，而且只讀得到 Exa 已經快取的頁面。清單和上限可以在全域設定改：

```toml
[web]
sites = ["docs.rs", "github.com/tokio-rs"]   # 取代預設清單；[] 等於關閉上網

[limits]
max_web_searches = 5   # 每次執行；0 = 沒有搜尋工具
max_web_fetches = 5    # 每次執行；0 = 沒有讀網頁工具
```

只想關掉某個專案的上網，在該專案的 `.handdown.toml` 寫 `web = false`。專案檔案不能新增金鑰或網站。次數按一次執行算，`continue_task` 重新從零起算；被擋掉的呼叫不算次數。Exa 按請求計費：用預設上限，一個任務最多幾美分，Exa 每月有免費額度（以[官方價格頁](https://exa.ai/pricing)為準）。

**消不掉的風險。** Stack Overflow 和 GitHub 任何人都能發文，裡面的文字可能試圖操縱模型（prompt injection）。handdown 把網路內容標示為不可信、不讓模型改能執行指令或指揮 agent 的檔案，但模型寫的程式仍會被 `verify`、`check`（含建置腳本和測試）用你自己的權限執行。不能接受的專案請關掉上網。

## 畫面檢查（選配）

做前端時，handdown 可以發現「這次改動把畫面弄壞了」。在專案裡給一行會截圖的指令：

```toml
screenshot = "node scripts/shot.mjs"
```

handdown 在地端模型動手前跑一次，任務即將成功時（`verify` 通過後）再跑一次。圖有變的畫面，會把改之前、改之後和任務說明另外發一次請求給地端模型看。判定壞掉時給地端一次修的機會；第二次仍壞，任務照樣算成功，但報告開頭放警告：

```
status: success
WARNING: screenshot check still reports broken screens (1 of 10); look before accepting
  library.png: the size column and download buttons are no longer visible
    before: .handdown/tasks/<task_id>/shots/before/library.png
    after: .handdown/tasks/<task_id>/shots/after/library.png
...
screens: 10 checked, 8 unchanged, 1 changed and look fine (ready.png), 1 broken (library.png)
```

模型和推論伺服器要能收圖片（Basalt 要開 vision）。不能收的話，報告寫 `screens: not checked (...)`，任務不受影響。畫面檢查只在 Basalt 上測過；其他引擎看不了圖時，可能改成每張有變的畫面列 `not judged`。

指令要做到：

- 把 `.png` 直接寫進環境變數 `HANDDOWN_SHOTS` 指的資料夾。同檔名代表同一個畫面。
- 固定視窗大小和資料。畫面上有時間、亂數或動畫，每次都會算「有變」，多花時間，誤報也變多。
- 自己啟動的東西（例如 dev server）要自己關掉。

執行方式和 `verify` 相同（同一套 shell、同樣的 `[env]`、在專案根目錄），時間上限是 `check_timeout_secs`。腳本截得到什麼就能檢查什麼：網頁、對話框、捲到下面的畫面、接假後端的桌面程式。靜態網頁的最小範例：

```js
// scripts/shot.mjs: one PNG per page, into the folder handdown gives
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const out = process.env.HANDDOWN_SHOTS;
if (!out) throw new Error("HANDDOWN_SHOTS is not set");
const browser = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].find(existsSync);
if (!browser) throw new Error("no Edge or Chrome found");

const pages = { home: "index.html" }; // screenshot name -> page
const profile = mkdtempSync(join(tmpdir(), "shot-"));
for (const [name, page] of Object.entries(pages)) {
  const png = join(out, `${name}.png`);
  spawnSync(browser, [
    "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
    `--user-data-dir=${profile}`, "--window-size=1280,800",
    `--screenshot=${png}`, pathToFileURL(resolve(page)).href,
  ], { timeout: 60000 });
  if (!existsSync(png)) throw new Error(`no screenshot of ${page}`);
}
try { rmSync(profile, { recursive: true, force: true }); } catch {}
```

要知道的事：

- 它抓的是明顯壞掉（內容不見、重疊、文字被切、樣式掉了），不是和設計稿的差異。用 Qwen4-35B 實測，故意弄壞的 10 張抓到 8 到 10 張，10 張好的最多誤報 1 張。
- 這次新增的畫面沒有東西可比，報告只列出、不判斷。
- 這個指令會執行地端可能改過的程式（和 `verify` 一樣），地端也改得到腳本本身。要看報告裡改了哪些檔案。
- 改之前指令就失敗的話，不檢查畫面；只在改之後才失敗，算畫面壞掉。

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
- 對話用到模型 context window 的 75% 時，模型會收到一次提醒，要它盡快收尾；到 90% 時任務直接停止，回報 `gave_up`，不應再繼續（應把剩下的工作委派成新任務）。context window 取自 `[llm] context_length`，否則取自伺服器的 `/models`；兩者都拿不到時就沒有這個守護。報告裡的 `peak context X of Y tokens` 就是它用的上限。如果你的 server 回報的是多個 slot 共用的總量（llama.cpp 的 `--parallel`），請自己填 `context_length`。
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

**每一輪都會留下來。** 每一輪結束時，handdown 會往 `<data>/stats.jsonl` 附加一行數字，並把這一輪的報告存成任務資料夾（`<專案>/.handdown/tasks/<task_id>/`）裡的 `report-<輪次>.txt`。紀錄裡只有數字與識別資訊：handdown 版號、任務 id 與專案路徑、是這個任務的第幾輪、開始與結束時間、最終狀態與失敗種類、模型名稱、輪數、工具呼叫次數、驗證次數、各階段花的時間，以及 prompt / cached token 數。較新的紀錄還會有 server、推理等級、context window、peak context、completion tokens、最大工具呼叫次數、任務類型與大小、異動檔案數、新增與刪除行數、語言，以及 `[hardware]` 的 GPU、VRAM 和系統 RAM。**不含任務文字、程式碼、指令內容或指令輸出。** 程序被殺掉的那一輪不記；舊任務不回填；紀錄寫不進去（例如資料目錄唯讀）不會影響任務結果。程序被殺留下的半行會直接跳過，不會混進下一筆。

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
skipped 2 unreadable lines
```

- 成功率的分母不算還在等答案（`needs_input`）的任務，所以全部都在等時顯示 `-`。`unverified` 是成功的任務裡，最後一輪沒跑過 verify 的個數。
- `continued` 是有 2 輪以上的任務數；每一輪各是一筆紀錄，所以繼續過的任務同時計入 `runs` 與 `continued`。
- 失敗次數以任務最後一輪計算，多到少排；`time per task` 是每個任務所有輪次的總時間（median 與 P90 用 nearest rank）；`time:` 只列四捨五入後 ≥1% 的階段、多到少排，格式同報告的 `time:`；`prompt cache hit` 只計算伺服器有回報 cache 資訊的那幾輪。
- `skipped` 是讀不出來的行數。

`stats --tasks` 以最新任務為先，列出狀態、delivery 和專案。`stats mark` 和 `report_outcome` 工具一樣，把 delivery、任務類型、大小、shortfall cause 和 delegate again 的判斷記到 `<data>/corrections.jsonl`；使用最新的修正，不改不變的 run 紀錄。早於任務最後一輪的判斷和 delivery 一樣視為過期。

`stats --export [FILE]` 寫出分組 JSON，並把相同的 groups 印成終端機表格（只有次數，沒有百分比），最後印出 skipped 任務數和檔案路徑。沒給 `FILE` 時，覆蓋目前目錄的 `handdown-export.json`。`--last` 和 `--project` 與 summary 選擇相同的任務；`--export` 不能和 `--json` 或 `--tasks` 一起使用。

匯出格式為 2（從 `ram_gb` 和兩個判斷次數物件開始）。每個 group 由 `server`、`gpu`、`vram_gb`、`ram_gb`、`model`、`reasoning`、`context_window`、`task_type`、`size` 和 `language` 來識別。它包含排序後去重的 `handdown_versions`（不含 build hash）、`tasks`、`continued`、verify 次數（`success`、`unverified`，失敗種類只列非零者），所有五個 delivery 次數（`independent`、`assisted`、`partial`、`failed`、`unconfirmed`），以及只在 JSON 裡、所有鍵都會出現的兩個事後判斷次數物件：`shortfall_cause`（`unclear_task`、`model_limit`、`task_too_large`、`verify_or_env`、`other`）和 `delegate_again`（`yes`、`split`、`no`），各自另有 `unreported` 計算沒有（或已過期）判斷的任務，以及 `secs`、`turns`、`tool_calls`、`max_tool_calls`、`peak_context`、`completion_tokens`、`files` 和 `lines`（新增 + 刪除）的 nearest-rank medians。缺少的值是 `null`；未知的任務類型和大小是 `unspecified`。同 task id 的 runs 會合併：秒數、輪數、工具呼叫次數和 completion tokens 相加，files 和 lines 取最後一輪，`max_tool_calls` 取最後一輪，`peak_context` 取所有輪次的最大值。檔案的 `note` 說明 verify 是任務當時的結果，delivery、shortfall_cause 和 delegate_again 則是事後回報。

export 不包含專案名稱與路徑、任務文字、task id 和時間。外觀像路徑的 model 名稱會縮短成最後一個元件（`D:\m\x.gguf`、`/home/a/x.gguf`、`~/m/x`、`x.gguf`），`Qwen/Qwen3-32B` 這類 id 會保留。沒有任何一輪含 `server` 的舊紀錄任務，以及最後狀態是 `needs_input` 的任務會被略過並計入 skipped；skipped 次數只印在終端機，不寫進 JSON。沒有可 export 的內容時不寫檔案，命令會說明原因。group 排序固定。

資料目錄在 Windows 是 `%LOCALAPPDATA%\handdown\data`，Linux 是 `~/.local/share/handdown/`（可用 `HANDDOWN_DATA_DIR` 改掉）。exit code：0（沒有符合的紀錄也是）；讀不到紀錄檔時 1；`--last` 不是 `30d` / `12h` 的格式或輸出旗標衝突時 2。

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
- 設了 Exa 金鑰後，還可以搜尋和讀信任網站：見[上網搜尋](#上網搜尋選配)。
- 唯讀查看相依套件原始碼：這幾個工具也接受 `dep:<套件>/<路徑>`（例如 `dep:windows-sys/src/lib.rs`），讓模型確認套件實際的 API，不用猜 module path。`list_dir` 的 `dep:` 會列出可用的套件；同一套件有多個版本時要寫 `dep:套件@版本`。範圍只有專案 `Cargo.lock` 列出、而且本機 `$CARGO_HOME/registry/src`（沒設就是 `~/.cargo`）裡已經有的 Rust registry 套件：git 與 path 依賴不列，沒 build 過的套件找不到，也不會下載。`dep:` 的搜尋不套用 `.gitignore`，`grep` 與 `glob` 超過 10 秒會中止並提示縮小範圍。寫入類工具碰到 `dep:` 一律拒絕。
- 改檔：`edit_file`（精確 search/replace，保留 CRLF/LF 換行；`old_text` 必須只出現一次，除非設了 `replace_all`：那會把這個字串在該檔案全部換掉，子字串也算，零次則回錯誤；也可以帶 `edits` 一次改一個或多個檔案的多個地方，每個項目可以有自己的 `path`（沒帶就用最外層的 `path`），上限 50 項，依序套用、全有或全無：每一項都比對成功後才會寫入）、`create_file`、`delete_file`（刪一個檔案）、`move_file`（搬移或改名一個檔案，目的地不能已存在，不會更新 import 或引用）、`move_lines`（把一個檔案的一段行剪下貼到另一個檔案，目的地不存在時會建立；必須給出首行與末行的文字，行號過期時會被拒絕；換行風格跟目的地；不會更新 import 或引用）。刪除、搬移與 move_lines 只處理單一檔案，不處理目錄與符號連結，都能被 `revert_task` 還原。
- 清單：`todo_write`（模型自己的步驟清單，整份取代；不改檔案，也不會替它驗證）。
- **沒有 shell。** 只有 server 會執行指令：設定裡的 verify、`check`，以及[具名指令](#設定)（模型只能觸發 `check` 和具名指令，不能改內容）；逾時會殺掉整個程序樹。
- 每個任務的工具呼叫輪數、驗證次數、總時間都有上限。不論結果如何，修改都會保留，不自動 commit。

## codegraph（選配）

在專案裡執行 `codegraph init` 建好索引後，handdown 會自動啟動 `codegraph serve --mcp`，讓地端模型多 6 個查詢工具：`codegraph_node`、`callers`、`callees`、`impact`、`search`、`explore`。這些工具用符號名稱精確查詢，地端模型不用整個檔案讀進來。沒有 `.codegraph/` 的專案會自動改用 `grep` 加 `read_file`。

codegraph 執行檔會自動偵測：先找 PATH，再找 Windows 的 `%LOCALAPPDATA%\codegraph\current\bin\codegraph.cmd` 和 Linux 的 `~/.local/share/codegraph/current/bin/codegraph`。都找不到時，在全域設定的 `[codegraph] command` 填入完整路徑。

## 多個 client 同時用

每個 client session 會各自啟動一個 handdown 程序。Strata 一次只處理一個請求，其他請求會排隊。多個任務同時跑時，請求會輪流處理，Strata 的 prefix cache 不會因此被洗掉（實測過）。同一個 session 內，同一個專案的任務會依序執行。

執行中的任務每 15 秒會在狀態檔寫一次 heartbeat。因此另一個 client 的 `await_task`、`handdown wait` 都能等它結束。heartbeat 超過 60 秒沒更新時，等待的一方還會再觀察 20 秒，確認 heartbeat 一直沒恢復，才判定跑它的程序已經不在，把任務標成 `interrupted`。這段觀察期是為了避免電腦睡眠喚醒後，把還活著的任務誤判成中斷。要取消任務，只能從啟動它的那個 client 取消。

## 疑難排解

- 先呼叫 `handdown_status`，確認 server 連得上。
- log 在資料目錄的 `logs/handdown.log`。每個任務另外有一份 `logs/<task_id>.jsonl`，記錄每一輪的工具呼叫、token 數和 `cache_n`。
- 想看更詳細的 log：設定環境變數 `HANDDOWN_LOG=debug`。
