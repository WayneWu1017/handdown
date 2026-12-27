# Setting up handdown: a guide for the cloud agent

English | [繁體中文](https://github.com/WayneWu1017/handdown/blob/main/docs/setup-with-agent.zh-TW.md)

**You are the cloud agent** (Claude Code, Codex or Antigravity), and your user wants handdown set up. handdown is an MCP server that lets you hand coding tasks to a local model. It does not install, start or manage the model server ("engine"): you and the user choose one and set it up, then point handdown at it.

Read this whole page before you start (fetch the raw text rather than a summary of it). Then work through the steps in order, and talk to the user in their language.

**Supported systems.** handdown runs only on Windows and Linux (x86_64), on the computer where you and the project are. On anything else, such as macOS or an ARM processor, tell the user and do not run the install scripts. This limit is about handdown itself: an engine on another computer is reached over the network and does not have to run on those systems.

## Rules

- **Get a yes before you download or install anything**, and before you change settings or write files into a project. Say what will happen and how large the download is.
- **Never ask for an API key in the chat**, and do not print one. Do not open handdown's config file or any other file that holds keys.
- **Keep what already works.** Do not talk the user into another engine or model.
- **Say what has not been tested.** Only Strata and Basalt have been tested with handdown.
- **Check, do not guess.** If you cannot find something out, ask.

## 1. Look at what is there

These commands only read. Run the ones that fit the system.

| What | Windows (PowerShell) | Linux |
|---|---|---|
| GPU and VRAM | `nvidia-smi --query-gpu=name,memory.total,memory.free --format=csv` | same |
| RAM (bytes on Windows) | `(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory` | `free -h` |
| Free disk space | `Get-PSDrive -PSProvider FileSystem` | `df -h` |
| Listening ports | `Get-NetTCPConnection -State Listen` | `ss -ltn` |
| handdown, if installed | `handdown --version` and `handdown config --show` | same |

- Little free VRAM often just means an engine already has a model loaded.
- If `nvidia-smi` is missing or fails, ask the user which GPU and how much VRAM they have.
- `handdown` may be installed but not on your PATH: try `~/.cargo/bin/handdown` (`%USERPROFILE%\.cargo\bin\handdown.exe` on Windows).
- **Find a running engine** by asking for its model list: first at the `base_url` that `handdown config --show` printed, then at the usual ports below. A list of models means an engine is there. HTTP 401 or 403 means one is there and wants an API key; if handdown already has it, step 6's `handdown_status` lists the models, otherwise ask the user which model it serves. Anything else, such as HTTP 404, is probably another program on that port.

  ```bash
  curl -s -m 5 http://127.0.0.1:8080/v1/models       # on Windows use curl.exe
  ```

  | Port | Usually |
  |---|---|
  | 47831 | Strata (handdown's default for `strata`) |
  | 8080 | Basalt, llama.cpp, Strata started from a terminal |
  | 11434 | Ollama |
  | 1234 | LM Studio |
  | 8000 | vLLM |

  Ports can be changed, so finding nothing does not prove that nothing is running. If none of these ports has it, use the "Listening ports" command in the table to see which programs are listening and ask each for `/v1/models`. If you still find nothing, or an engine process is running but listens on no port (its server may not have been started), ask the user. Basalt's key is the one its server was started with through `--api-key` ([API document](https://github.com/jesdga95/basalt/blob/main/docs/api.md)).
- **Models already downloaded:** the model lists above, plus `ollama list` or `lms ls` where those tools exist. For other engines, ask.

## 2. Ask the user

Ask only what step 1 did not answer:

- Does the local model run on this computer or on another one? If another, what is its address? (The commands in step 1 only describe this computer. Ask for the other one's GPU, VRAM and RAM, or have the user run them there.)
- Is there an engine they already use or prefer?
- Which matters more, speed or success rate?
- How large a download is acceptable?

## 3. Choose the engine and model

**If an engine and a model already work, keep them** and go to step 5. Tell the user if that engine is one that has not been tested.

For a new installation:

| Engine | `--server` | Tested with handdown | Official documentation |
|---|---|---|---|
| Strata | `strata` | **yes** | [repository](https://github.com/Niko1221/Strata), [install](https://github.com/Niko1221/Strata/blob/main/docs/INSTALL.md) |
| Basalt | `basalt` | **yes** | [repository](https://github.com/jesdga95/basalt) |
| Ollama | `ollama` | no | [quickstart](https://docs.ollama.com/quickstart), [tool calling](https://docs.ollama.com/capabilities/tool-calling) |
| llama.cpp | `llamacpp` | no | [install](https://github.com/ggml-org/llama.cpp/blob/master/docs/install.md), [tool calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md) |
| LM Studio | `lmstudio` | no | [app](https://lmstudio.ai/docs/app), [tool use](https://lmstudio.ai/docs/developer/openai-compat/tools) |
| vLLM | `vllm` | no | [install](https://docs.vllm.ai/en/latest/getting_started/installation/), [tool calling](https://docs.vllm.ai/en/latest/features/tool_calling/) |
| Any other OpenAI-compatible server | `other` | no | its own |

Read the engine's own documentation for its current hardware, system and driver requirements before you recommend it. Some engines support only certain GPUs.

- **The model must support tool calling**, and the engine must have it turned on (llama.cpp needs `--jinja`; vLLM needs `--enable-auto-tool-choice` and a matching `--tool-call-parser`).
- **Judge whether a model can run from the engine, VRAM and RAM together.** Several engines keep part of a model in RAM, so a model larger than the VRAM is not ruled out.
- **A measurement on the same hardware beats the published requirements.** What has been measured is in the [model comparisons](https://github.com/WayneWu1017/handdown/blob/main/docs/reports/en/model-comparison/README.md) and [field reports](https://github.com/WayneWu1017/handdown/blob/main/docs/reports/en/field/README.md). Without a match, go by the engine's requirements and say that this combination is unmeasured.
- **A model that loads is not necessarily fast enough.** Tell the user so. A task takes many model turns, so a slow model can make one take hours.
- **The context window needs to be large.** A task's context commonly grows to tens of thousands of tokens. Check what the engine actually serves, not only what the model supports.
- **Ollama serves only 4,096 tokens when the GPU has less than 24 GB of VRAM** ([context length](https://docs.ollama.com/context-length)), which is too little, and a request cannot raise it. Set the environment variable `OLLAMA_CONTEXT_LENGTH` for the Ollama server and restart it; ask the user first. Start at `131072` if the memory allows: in one test, real project tasks did not fit in 65,536. `ollama ps` shows the window in use.
- **Ollama model tags ending in `-nvfp4`, `-mlx` or `-mxfp8` may need MLX**, which failed on Windows. Pick a GGUF tag such as `-q4_K_M` there.

## 4. Install

Tell the user what you will download, how large it is and where it will go, and wait for a yes.

**The engine and model:** follow the engine's official documentation. Some engines can also configure a cloud agent to use the local model. handdown does not need that, and it would change what you yourself run on: it only needs the server's address.

**handdown**, if step 1 did not find it (no need to clone or to install Rust):

```bash
# Linux
curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex
```

It installs into `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin`) and adds that to PATH, which terminals that are already open do not see. Call it by its full path until you have been restarted. If a command in this guide is rejected as unknown, run `handdown-update`.

Before going on, check that the engine answers at `<base_url>/models`.

## 5. Write the settings

Run `handdown config --show` first and note the values, so they can be restored. Then tell the user what you are going to set.

```bash
handdown config --server <type> --base-url <URL ending in /v1> --model <name exactly as /models lists it>
```

- **Always pass `--base-url`** with the address you just checked. Changing `--server` without it resets the address to that type's default, which may not be the port in use. Strata's install document gives port 8080, while handdown's default for `strata` is 47831.
- **Remote server:** also record its hardware with `--gpu "<name>" --vram-gb <number>`, plus `--ram-gb <number>` for its system RAM. For a local server handdown detects NVIDIA GPUs and RAM itself; give the flags only if it cannot. `--ram-gb` needs a version newer than 0.19.0; if it is rejected, run `handdown-update` or leave it out.
- **API key.** If the server needs one, the user enters it, not you. Ask them to run `handdown config` **in a terminal of their own** (not through you: the questions need a real terminal, and the key would pass through the chat). The questions are printed in Chinese and come in this order; pressing Enter keeps the current value:
  1. server type (a number)
  2. `base_url`
  3. **API key** (nothing is shown while typing)
  4. model name
  5. GPU, VRAM and RAM (only asked when they are unknown)
  6. Exa key for web search (optional; Enter skips it)

  The `config:` line at the top of `handdown config --show` is the file in use. If your environment sets `HANDDOWN_CONFIG`, the user's terminal may not, and their answers would go to another file: ask them to run `handdown config --show` first and compare that line.
- **A key left over from another server** is sent to the new one. If `--show` says `api_key: set` and the new server needs none, ask the user, then clear it with `--api-key ""`. Before you clear it, tell them it cannot be brought back for them: `--show` never prints the key, so returning to the old server means typing it in again.

`handdown config --show` should now print what you intended.

**Enable it in a project.** Nothing works until this is done. Ask which project, and whether its files may go into git:

```bash
handdown init              # run inside the project
handdown init --local      # the same, but nothing goes into git
```

Before you run it, tell the user which files it writes (the command also lists each one):

- Both write `.handdown.toml`, `.mcp.json`, and MCP and skill settings under `.claude/`, `.codex/` and `.agents/`.
- `init` also adds the delegation instructions to `CLAUDE.md` and `AGENTS.md`.
- `init --local` leaves those two alone, and instead updates `.git/info/exclude`, creates `.worktreeinclude` and installs `.git/hooks/post-checkout` (so that new worktrees get the setup).

Check the `verify` line in the project's `.handdown.toml`: run it yourself and make sure it passes on the project as it is. Ask the user before changing it. If `init` says `No verify command detected`, find the project's test command, run it yourself, and after the user agrees write `verify = "<command>"` in `.handdown.toml`.

**Restart.** Your session does not have handdown's tools until the client is restarted, and Claude Code and Codex must also trust the project. Ask the user to restart you in that project, and give them a line to paste so the new session can continue, for example:

> Continue setting up handdown from step 6 of https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.md. So far: (engine, model, what was installed and changed, the settings from before).

## 6. Verify

1. Call `handdown_status`. It should say `reachable: yes`, and the configured model should be in its `models:` list.
2. Reachable does not mean the model can use tools. Delegate a small throwaway task with `delegate_task`:
   - `task`: `Create the file handdown-smoke-test.txt in the project root containing exactly the word ok.`
   - `verify`: `findstr ok handdown-smoke-test.txt` on Windows, `grep ok handdown-smoke-test.txt` on Linux
3. `status: success` with the file listed under `changed` shows that tool calling works. Then call `revert_task` to remove the file.

If it fails, read the report's `failure:` line and see the [usage guide](https://github.com/WayneWu1017/handdown/blob/main/docs/usage.md#connecting-other-servers). A model that answers in text without ever calling a tool usually means tool calling is off in the engine or missing from the model. If the server rejects `reasoning_effort`, see [thinking levels](https://github.com/WayneWu1017/handdown/blob/main/docs/usage.md#thinking-levels-speed-and-quality).

## 7. Report

Tell the user:

- what was installed, where, and how much was downloaded;
- the settings now in effect (without the key);
- **what has not been tested**: the engine, the model, this hardware;
- how to undo it:
  - settings: `handdown config` with the values noted in step 5. The API key is not among them: if it was cleared or replaced, the user types the old one in again with `handdown config` in their own terminal;
  - project: `handdown uninit` inside it;
  - handdown itself: delete `handdown` and `handdown-update` from `~/.cargo/bin`;
  - engine and models: the engine's own documentation. Delete downloaded models only if the user asks.

If they tried an untested engine, ask them to report how it went at <https://github.com/WayneWu1017/handdown/issues>, whether it worked or not. Do not file anything for them without asking.
