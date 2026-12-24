# handdown optional features

English | [繁體中文](optional-features.zh-TW.md)

None of these is needed to get started; see the [usage guide](usage.md) for the basics.

## Web search (optional)

With an [Exa](https://exa.ai) API key the local model gets two more tools, so it can look up an error message or a library's documentation while it works:

- `web_search`: searches the trusted sites and returns titles, addresses and short extracts.
- `web_fetch`: reads one page of a trusted site from Exa's cache.

```bash
handdown config --exa-key KEY         # "" clears it; note: a key on the command line stays in shell history
handdown config --show                # says whether a key is set, never the key
```

Restart any open Claude Code / Codex session afterwards. `handdown_status` shows `web search: on (Exa)`, or why it is off. Without a key nothing changes.

**What leaves your computer.** handdown contacts only Exa (`[web] base_url`), never the addresses the model names. Exa receives the search words (at most 300 characters) and the page addresses, with everything after `?` and `#` removed. The model is told to send only error messages, package names and API names, never code, paths or secrets, but that is an instruction to a model, not a guarantee. The report lists every query and address that was sent:

```
web: 1 search, 1 page
  search: tokio spawn_blocking panic
  fetch: https://docs.rs/tokio/latest/tokio/
```

A call that handdown refuses (an untrusted address, a query over 300 characters, a limit already reached) is listed too, as `(refused, not sent)`. An address outside the trusted sites can mean that text the model read is steering it, so check the diff. At most 5 refused calls are listed.

**Trusted sites.** By default `doc.rust-lang.org`, `docs.rs`, `developer.mozilla.org`, `docs.python.org`, `nodejs.org`, `typescriptlang.org`, `react.dev`, `go.dev`, `learn.microsoft.com`, `stackoverflow.com` and `github.com`, including their subdomains. Pages must be `https`, and only pages Exa already has cached can be read. In the global config you can replace the list and change the limits:

```toml
[web]
sites = ["docs.rs", "github.com/tokio-rs"]   # replaces the built-in list; [] turns web search off

[limits]
max_web_searches = 5   # per run of a task; 0 = no search tool
max_web_fetches = 5    # per run of a task; 0 = no page tool
```

To turn it off for one project, put `web = false` in that project's `.handdown.toml`. A project file cannot add a key or a site. Each run of a task counts its own searches and pages, so `continue_task` starts again from zero; a refused call is not counted. Exa bills each request: at the default limits one task costs a few US cents at most, and Exa gives free credits every month (check [their pricing](https://exa.ai/pricing)).

**The risk that stays.** Anyone can post on Stack Overflow and GitHub, and text there can try to steer the model (prompt injection). handdown marks everything from the web as untrusted and keeps the model away from files that run commands or instruct agents, but code the model writes is still run by `verify` and `check` (build scripts and tests included) with your own permissions. Turn web search off for projects where that is not acceptable.

## Screenshot check (optional)

For front-end work handdown can notice that a change broke a screen. Give the project a command that takes screenshots:

```toml
screenshot = "node scripts/shot.mjs"
```

handdown runs it before the local model starts and again when the task is about to succeed (after verify passes). Screens whose picture changed are shown to the local model, before and after, together with the task, in a separate request. If it finds something broken, the model gets one chance to fix it; if the second check still finds it, the task still succeeds and the report starts with a warning:

```
status: success
WARNING: screenshot check still reports broken screens (1 of 10); look before accepting
  library.png: the size column and download buttons are no longer visible
    before: .handdown/tasks/<task_id>/shots/before/library.png
    after: .handdown/tasks/<task_id>/shots/after/library.png
...
screens: 10 checked, 8 unchanged, 1 changed and look fine (ready.png), 1 broken (library.png)
```

It needs a model and server that accept images (for Basalt, turn vision on). Without that the report says `screens: not checked (...)` and the task is not affected. The screenshot check has only been tested with Basalt; another engine that cannot read images may list each changed screen as `not judged` instead.

What the command must do:

- Write `.png` files straight into the folder in the environment variable `HANDDOWN_SHOTS`. The same file name means the same screen.
- Fix the window size and the data. A screen with a clock, random content or animation counts as changed every time, which costs time and adds false alarms.
- Stop whatever it starts, such as a dev server.

It runs like verify (same shell, same `[env]`, project root) and is limited by `check_timeout_secs`. A screen can be anything the script can capture: a page, a dialog, a scrolled view, a desktop app with a fake backend. A minimal script for static pages:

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

Good to know:

- It catches obvious breakage (missing content, overlaps, cut-off text, lost styling), not differences from a design. In tests with Qwen4-35B it caught 8 to 10 of 10 planted defects and raised at most 1 false alarm per 10 good screens.
- A screen that is new in this change has nothing to compare with: the report lists it without judging it.
- The command runs code the local model may have edited, like verify, and the model can edit the script too. Check the changed files in the report.
- If the command already fails before the change, the screens are not checked. If it fails only after the change, that counts as a broken screen.

## codegraph (optional)

After you build an index with `codegraph init` in the project, handdown starts `codegraph serve --mcp` automatically and gives the local model 6 more query tools: `codegraph_node`, `callers`, `callees`, `impact`, `search`, `explore`. They query precisely by symbol name, so the model does not have to read whole files. Projects without `.codegraph/` fall back to `grep` plus `read_file`.

The codegraph executable is detected automatically: first on PATH, then `%LOCALAPPDATA%\codegraph\current\bin\codegraph.cmd` on Windows and `~/.local/share/codegraph/current/bin/codegraph` on Linux. If none is found, set the full path in `[codegraph] command` in the global config.
