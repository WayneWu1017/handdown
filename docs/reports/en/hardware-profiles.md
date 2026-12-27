# Inference hosts, engines and models

**English** | [繁體中文](../hardware-profiles.md)

[All reports](README.md) · [Hardware overview](../../benchmarks/hardware.md)

Each report identifies the **inference host**, **engine** and **model configuration** separately. The development machine can affect compilation time during `verify`. These profiles describe the machine running inference.

## Inference hosts

| Host | OS | CPU | RAM | GPU |
| --- | --- | --- | --- | --- |
| `win-5060ti` | Windows 11 | AMD Ryzen 7 9700X 8-Core | 93.6 GB | NVIDIA GeForce RTX 5060 Ti 16 GB |
| `win-5090` | Windows 11 | Intel Core Ultra 9 285K | 63.3 GB | NVIDIA GeForce RTX 5090 32 GB |

## Engines

| Code | Engine and version | Per-request model selection | Notes |
| --- | --- | --- | --- |
| `strata` | Strata desktop | No. An unloaded model returns 404. Switch it manually in Strata. | Version unrecorded. |
| `basalt` | Basalt, a Strata fork for Blackwell GPUs | Yes, via the request’s `model` field. | Field and comparison runs span v0.7.1–v0.7.3. On Windows, models could not stay parked in RAM (reloading took ~35s qwen4 to flash-next and ~27s reverse). Some 2026-12-07 to 12-10 runs used a local `effort_end` patch (`BASALT_EFFORT_END=1`; see [upstream issue #1881](https://github.com/jesdga95/basalt/issues/1881) and sections 2.6–2.7 of the [2026-12-08 study](model-comparison/2026-12-08-isolating-version-engine-quant.md)). |
| `ollama` | Ollama | Yes, via the request’s `model` field. | Compatibility tests used 0.40.26 on Windows. `OLLAMA_CONTEXT_LENGTH` sets the context size; the default is 4,096 under 24 GB of VRAM. |

## Model configurations

| Code | Engine | Model and quantization | Settings | Parameters |
| --- | --- | --- | --- | --- |
| `flash-next-iq3s` | `strata` | `Qwen3.8-Flash-Next IQ3_S` | `KV int8`, `n_ctx: 262144` | about 125B |
| `qwen4-q4kxl` | `strata` | `Qwen4-35B-A3B UD-Q4_K_XL` | `KV int8`, `n_ctx: 262144` | 35B (A3B, about 3B active per token) |
| `qwen4-gsq-iq3s` | `strata` | `Qwen4-35B-A3B GSQ-RCO-IQ3_S` | `KV int8`, `n_ctx: 262144` | 35B (A3B) |
| `qwen4-nvfp4` | `basalt` | `Qwen4-35B-A3B NVFP4` (`Qwen4-35B-A3B-NVFP4.basalt`) | `KV int8`, `n_ctx: 262144` | 35B (A3B) |
| `flash-next-iq2xs` | `basalt` | `Qwen3.8-Flash-Next IQ2_XS` (`Qwen3.8-FN-UD-IQ2_XS.basalt`, 79.9 GB) | `KV int8`, `n_ctx: 262144` | about 125B (same base model as `flash-next-iq3s`) |
| `flash-next-iq3xxs` | `basalt` | `Qwen3.8-Flash-Next UD-IQ3_XXS` (`Qwen3.8-FN-UD-IQ3_XXS.basalt`, 87.6 GB) | `KV int8`, `n_ctx: 262144` | about 125B (same base model as `flash-next-iq3s`) |
| `flash-next-gsq` | `basalt` | `Qwen3.8-Flash-Next GSQ-RCO IQ3_S` (`Qwen3.8-FN-GSQ-RCO-IQ3_S.basalt`, 87.6 GB, converted from the GGUF used by Strata, same weights as `flash-next-iq3s`) | `KV int8`, `n_ctx: 262144` (retest in [2026-12-08 study](model-comparison/2026-12-08-isolating-version-engine-quant.md) §2.7 added `tail-role-token: 8678`) | about 125B (same base model as `flash-next-iq3s`) |
| `muse-glimmer-nvfp4` | `basalt` | `Muse-Glimmer-1.5-30B NVFP4` | `KV int8`, `n_ctx: 262144` | 30B |
| `mistral-5-nano-preview-mxfp4` | `basalt` | `Mistral-5-Nano-Preview MXFP4` | `KV int8`, `n_ctx: 262144` | 95.2B (A7B, about 6.7B active per token) |
| `qwen4-ollama-q4km` | `ollama` | `Qwen4-35B-A3B Q4_K_M` (`qwen4:35b-a3b-q4_K_M`) | context as listed in each report | 35B (A3B) |

The author replaced the MTP weights in `Qwen4-35B-A3B-NVFP4.basalt` under the same filename on 2026-12-07 at 22:08 UTC. Affected reports distinguish the two revisions.

## Historical reports

Reports before 2026-12-07 originally listed only the host and model configuration. They all used Strata. Their headers now include engine and model codes based on those records.
