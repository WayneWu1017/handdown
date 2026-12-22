# What ran on each GPU?

[Benchmarks](../benchmarks.md) · [Hardware data](data/hardware.json) · [Full profiles](../reports/en/hardware-profiles.md)

**Start with the whole machine.** The RTX 5060 Ti had 16 GB of VRAM and 93.6 GB of host RAM. One Flash-Next model file alone was about 83.6 GB. A successful run on this machine does not establish that the weights fit in VRAM or that a machine with less host memory will work.

## Inference machines

Both ran Windows 11. The machine running project builds and tests could differ from the inference machine.

| Machine | GPU | CPU | Host RAM | Evidence |
| --- | --- | --- | ---: | --- |
| `win-5060ti` | RTX 5060 Ti 16 GB | Ryzen 7 9700X | 93.6 GB | [Cloud comparisons](cloud-savings.md), [scripted model runs](model-comparison.md) and field reports |
| `win-5090` | RTX 5090 32 GB | Core Ultra 9 285K | 63.3 GB | [Vue and Playwright](../reports/en/field/2026-12-07-v0.2.0-vue-typescript.md), [Vue and .NET](../reports/en/field/2026-12-14-v0.8.0-dotnet-vue.md) and other field reports |

The machines ran different workloads. There is no matched GPU speed comparison.

## Tested configurations

| Machine | Engine | Model and quantization | Example |
| --- | --- | --- | --- |
| 5060 Ti | Strata | Qwen4-35B-A3B UD-Q4_K_XL and Qwen3.8-Flash-Next IQ3_S | [Same six tasks](../reports/en/model-comparison/2026-12-05-model-comparison-real-tasks.md) |
| 5060 Ti | Strata | Qwen4-35B-A3B GSQ-RCO-IQ3_S | [Rust desktop work](../reports/en/field/2026-12-09-v0.3.0-rust-tauri-vanilla.md) |
| 5060 Ti | Basalt 0.7.1 | Qwen4-35B-A3B NVFP4 and Flash-Next IQ2_XS | [Switching models](../reports/en/model-comparison/2026-12-07-basalt-model-switching.md) |
| 5060 Ti | Basalt 0.7.1 | Flash-Next UD-IQ3_XXS and GSQ-RCO IQ3_S | [Weight conversion and replay](../reports/en/model-comparison/2026-12-08-isolating-version-engine-quant.md) |
| 5090 | Strata | Flash-Next IQ3_S | [Browser tests](../reports/en/field/2026-12-07-v0.2.0-vue-typescript.md) |
| 5090 | Basalt | Qwen4-35B-A3B NVFP4 on 0.7.3, plus runs with unrecorded quantization | [ASP.NET Core](../reports/en/field/2026-12-14-v0.8.0-vue-aspnetcore.md) and [PrimeVue](../reports/en/field/2026-12-14-v0.8.0-vue-primevue.md) |
| 5090 | Basalt | Muse-Glimmer-1.5-30B NVFP4 and Qwen4-35B-A3B (quantization not recorded) | [Muse vs Qwen4 and tool limits](../reports/en/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md) |

## Settings that affect comparisons

- **Context.** The profiles list a configured ceiling of 262,144 tokens. Actual usage varies by task. The documented Basalt 0.7.1 profiles used an int8 KV cache.
- **Switching.** Strata required manual loading in these tests. Basalt selected the model per request. The [Windows switching test](../reports/en/model-comparison/2026-12-07-basalt-model-switching.md) took about 35 seconds to switch to Flash-Next and 27 seconds to switch back. Grouping work by model can avoid repeated loads.
- **Local patches.** The `-effortend` profiles used a locally patched Basalt. The 0.7.3 reports do not establish whether the option was active. Several reports record only `basalt`, so the exact version is unknown. Use the engine in each report when joining model profiles to runs.

For setup instructions and the distinction between tested and configurable servers, see [Connecting other servers](../usage.md#connecting-other-servers).
