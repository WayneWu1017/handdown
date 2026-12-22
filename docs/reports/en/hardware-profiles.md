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
| `basalt-0.7.1` | Basalt v0.7.1, a Strata fork for Blackwell GPUs | Yes, via the request’s `model` field. Verified with llm-bridge on 2026-12-07. | On Windows, models could not stay parked in RAM. Reloading took about 35 seconds from qwen4 to flash-next and 27 seconds in reverse. |
| `basalt-0.7.1-effortend` | Basalt v0.7.1 with a local patch to `serve/service.py`. The `effort_end` option puts a non-default reasoning instruction in the last system turn, matching Strata’s `effort_position: end`. | Yes, as in `basalt-0.7.1`. | **The patch requires `BASALT_EFFORT_END=1` at launch.** Without the flag, behavior matches `basalt-0.7.1`. Neither llm-bridge nor its reports indicate whether it was active. The release lacked the option. See [upstream issue #1881](https://github.com/jesdga95/basalt/issues/1881) and sections 2.6 and 2.7 of the [2026-12-08 study](model-comparison/2026-12-08-isolating-version-engine-quant.md). |
| `basalt-0.7.2-effortend` | Basalt v0.7.2 with the same local `effort_end` patch | Yes, as in `basalt-0.7.1`. | Used in the 2026-12-09 to 2026-12-10 field trials. Requires the patch and `BASALT_EFFORT_END=1` at launch. |
| `basalt-0.7.3` | Basalt v0.7.3. The local files had the `effort_end` patch. The launch flag was unconfirmed. | Yes, as in `basalt-0.7.1`. | Used from 2026-12-12 to 2026-12-15 on `win-5060ti` and `win-5090`. The `v0.7.0` batch lacked confirmation of `BASALT_EFFORT_END=1`. Patch installation on `win-5090` was also unconfirmed. |
| `basalt` | Basalt, version unknown | Yes | The 2026-12-14 to 2026-12-15 field records from `win-5090` omitted the version. |

## Model configurations

| Code | Engine | Model and quantization | Engine alias | Settings | Parameters |
| --- | --- | --- | --- | --- | --- |
| `flash-next-iq3s` | `strata` | `Qwen3.8-Flash-Next IQ3_S` | `iq3_s` | `n_ctx: 262144` | about 125B |
| `qwen4-q4kxl` | `strata` | `Qwen4-35B-A3B UD-Q4_K_XL` | `qwen4-35b-a3b-ud-q4_k_xl` | `n_ctx: 262144` | 35B (A3B, about 3B active per token) |
| `qwen4-gsq-iq3s` | `strata` | `Qwen4-35B-A3B GSQ-RCO-IQ3_S` | `qwen4-35b-a3b-gsq-rco-iq3_s` | `n_ctx: 262144` | 35B (A3B) |
| `qwen4-nvfp4` | `basalt-0.7.1` | `Qwen4-35B-A3B NVFP4` (`Qwen4-35B-A3B-NVFP4.basalt`) | `qwen4` | KV `int8`, `max-context: 262144` | 35B (A3B) |
| `flash-next-iq2xs` | `basalt-0.7.1` | `Qwen3.8-Flash-Next IQ2_XS` (`Qwen3.8-FN-UD-IQ2_XS.basalt`, 79.9 GB) | `flash-next` | KV `int8`, `max-context: 262144` | about 125B (same base model as `flash-next-iq3s`) |
| `flash-next-iq3xxs` | `basalt-0.7.1` | `Qwen3.8-Flash-Next UD-IQ3_XXS` (`Qwen3.8-FN-UD-IQ3_XXS.basalt`, 87.6 GB) | `flash-next-xxs` | KV `int8`, `max-context: 262144` | about 125B (same base model as `flash-next-iq3s`) |
| `flash-next-gsq` | `basalt-0.7.1` | `Qwen3.8-Flash-Next GSQ-RCO IQ3_S` (`Qwen3.8-FN-GSQ-RCO-IQ3_S.basalt`, 87.6 GB, converted from the GGUF used by Strata, same weights as `flash-next-iq3s`) | `flash-next-gsq` | KV `int8`, `max-context: 262144` | about 125B (same base model as `flash-next-iq3s`) |
| `flash-next-gsq-effortend` | `basalt-0.7.1-effortend` | Same as `flash-next-gsq` (`Qwen3.8-FN-GSQ-RCO-IQ3_S.basalt`) | `flash-next-gsq` | KV `int8`, `max-context: 262144`, `tail-role-token: 8678` (`system` token ID, used only to retain prompt cache checkpoints) | about 125B (Same as `flash-next-gsq`) |
| `qwen4-35b-a3b` | `basalt` | `Qwen4-35B-A3B` (quantization unconfirmed) | Unrecorded | `n_ctx: 262144` | 35B (A3B) |
| `muse-glimmer-nvfp4` | `basalt` | `Muse-Glimmer-1.5-30B NVFP4` | `Muse-Glimmer-1.5-30B-NVFP4` | `n_ctx: 262144` | 30B |

The author replaced the MTP weights in `Qwen4-35B-A3B-NVFP4.basalt` under the same filename on 2026-12-07 at 22:08 UTC. Affected reports distinguish the two revisions.

## Historical reports

Reports before 2026-12-07 originally listed only the host and model configuration. They all used Strata. Their headers now include engine and model codes based on those records.
