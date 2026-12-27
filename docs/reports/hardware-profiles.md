# 推論機台規格對照表（Hardware Profiles）

[English](en/hardware-profiles.md) | **繁體中文**

[Hardware and model settings in English](../benchmarks/hardware.md)

一次測試由三件事決定：**推論機**（硬體）、**推論引擎**（軟體與版本）、**模型設定**（模型、量化與引擎設定）。三者分開登記，報告用代號引用。開發機僅影響專案本身的 `verify` 編譯時間，不固定列入機台對照。

## 推論機

只放硬體。

| 推論機代號 | 作業系統 | CPU | 記憶體 | GPU |
| --- | --- | --- | --- | --- |
| `win-5060ti` | Windows 11 | AMD Ryzen 7 9700X 8-Core | 93.6 GB | NVIDIA GeForce RTX 5060 Ti 16 GB |
| `win-5090` | Windows 11 | Intel Core Ultra 9 285K | 63.3 GB | NVIDIA GeForce RTX 5090 32 GB |

## 推論引擎

| 引擎代號 | 引擎與版本 | 依請求換模型 | 備註 |
| --- | --- | --- | --- |
| `strata` | Strata 桌面版 | 否（未載入的模型回 404；要在 Strata 介面手動換） | 版本待補 |
| `basalt` | Basalt（Strata 的分支，Blackwell 專用引擎） | 是（依請求的 `model` 欄位） | 現場與比較測試涵蓋 v0.7.1–v0.7.3；Windows 上無法把模型停放在 RAM，每次換模型都重新載入（qwen4 → flash-next 約 35 秒，反向約 27 秒）。2026-12-07 至 12-10 部分早期測試曾套用本機 `effort_end` patch（`BASALT_EFFORT_END=1`；已向上游提 [issue #1881](https://github.com/jesdga95/basalt/issues/1881)，原因與驗證見 [2026-12-08 報告](model-comparison/2026-12-08-isolating-version-engine-quant.md) §2.6、§2.7） |
| `ollama` | Ollama | 是（依請求的 `model` 欄位） | 相容性測試用 0.40.26（Windows）。context 大小由 `OLLAMA_CONTEXT_LENGTH` 決定，24 GB VRAM 以下預設 4,096 |

## 模型設定

| 模型代號 | 引擎 | 模型與量化 | 引擎設定 | 參數量 |
| --- | --- | --- | --- | --- |
| `flash-next-iq3s` | `strata` | `Qwen3.8-Flash-Next IQ3_S` | `KV int8`，`n_ctx: 262144` | 約 125B |
| `qwen4-q4kxl` | `strata` | `Qwen4-35B-A3B UD-Q4_K_XL` | `KV int8`，`n_ctx: 262144` | 35B（A3B，每個 token 啟用約 3B） |
| `qwen4-gsq-iq3s` | `strata` | `Qwen4-35B-A3B GSQ-RCO-IQ3_S` | `KV int8`，`n_ctx: 262144` | 35B（A3B） |
| `qwen4-nvfp4` | `basalt` | `Qwen4-35B-A3B NVFP4`（`Qwen4-35B-A3B-NVFP4.basalt`） | `KV int8`，`n_ctx: 262144` | 35B（A3B） |
| `flash-next-iq2xs` | `basalt` | `Qwen3.8-Flash-Next IQ2_XS`（`Qwen3.8-FN-UD-IQ2_XS.basalt`，79.9 GB） | `KV int8`，`n_ctx: 262144` | 約 125B（同 `flash-next-iq3s` 的基底模型） |
| `flash-next-iq3xxs` | `basalt` | `Qwen3.8-Flash-Next UD-IQ3_XXS`（`Qwen3.8-FN-UD-IQ3_XXS.basalt`，87.6 GB） | `KV int8`，`n_ctx: 262144` | 約 125B（同 `flash-next-iq3s` 的基底模型） |
| `flash-next-gsq` | `basalt` | `Qwen3.8-Flash-Next GSQ-RCO IQ3_S`（`Qwen3.8-FN-GSQ-RCO-IQ3_S.basalt`，87.6 GB，由 Strata 用的 GGUF 轉出，權重與 `flash-next-iq3s` 相同） | `KV int8`，`n_ctx: 262144`（[2026-12-08 報告](model-comparison/2026-12-08-isolating-version-engine-quant.md) §2.7 patch 重測另加 `tail-role-token: 8678`） | 約 125B（同 `flash-next-iq3s` 的基底模型） |
| `muse-glimmer-nvfp4` | `basalt` | `Muse-Glimmer-1.5-30B NVFP4` | `KV int8`，`n_ctx: 262144` | 30B |
| `mistral-5-nano-preview-mxfp4` | `basalt` | `Mistral-5-Nano-Preview MXFP4` | `KV int8`，`n_ctx: 262144` | 95.2B（A7B，每個 token 啟用約 6.7B） |
| `qwen4-ollama-q4km` | `ollama` | `Qwen4-35B-A3B Q4_K_M`（`qwen4:35b-a3b-q4_K_M`） | context 依各報告所列 | 35B（A3B） |

> 備註：`Qwen4-35B-A3B-NVFP4.basalt` 作者曾於 2026-12-07 22:08 UTC 以同名檔案重傳更新 MTP 權重；受影響批次會在個別報告標註新舊權重版本。

## 舊報告怎麼讀

2026-12-07 之前的報告只寫了推論機與模型設定，沒有獨立的引擎欄位，這些報告一律用 Strata 跑，各報告標頭的 `引擎` 與 `模型` 已依當時所寫的內容補上代號。
