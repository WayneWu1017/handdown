# handdown 選配功能

[English](optional-features.md) | 繁體中文

這些都不是開始使用的必要條件；基本用法見[使用說明](usage.zh-TW.md)。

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

## codegraph（選配）

在專案裡執行 `codegraph init` 建好索引後，handdown 會自動啟動 `codegraph serve --mcp`，讓地端模型多 6 個查詢工具：`codegraph_node`、`callers`、`callees`、`impact`、`search`、`explore`。這些工具用符號名稱精確查詢，地端模型不用整個檔案讀進來。沒有 `.codegraph/` 的專案會自動改用 `grep` 加 `read_file`。

codegraph 執行檔會自動偵測：先找 PATH，再找 Windows 的 `%LOCALAPPDATA%\codegraph\current\bin\codegraph.cmd` 和 Linux 的 `~/.local/share/codegraph/current/bin/codegraph`。都找不到時，在全域設定的 `[codegraph] command` 填入完整路徑。
