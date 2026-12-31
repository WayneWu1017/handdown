# Local model comparisons

**English** | [繁體中文](../../model-comparison/README.md)

[All reports](../README.md) · [Hardware profiles](../hardware-profiles.md) · [Comparison matrix](../../../benchmarks/model-comparison.md)

A script invoked the delegation tool directly on a fixed set of tasks. These trials measured the local model’s behavior without a cloud agent. They provide no cloud usage measurements. Keep the results separate from [field reports](../field/README.md).

## Studies

The studies through 2026-12-08 used Rust tasks from llm-bridge and tasks from an anonymized Next.js / React / TypeScript project.

| Date and report | Models and settings | Verified runs | Findings |
| --- | --- | --- | --- |
| [2026-12-05 · Real tasks](2026-12-05-model-comparison-real-tasks.md) | Qwen3.8-Flash-Next IQ3_S (125B) and Qwen4-35B-A3B UD-Q4_K_XL | Flash-Next 12/12, Qwen4 9/12 | Qwen4 was about 3.5× as fast and did well with explicit specifications. It failed more often on tasks with many edge cases. |
| [2026-12-07 · Switching models on Basalt](2026-12-07-basalt-model-switching.md) | Qwen4-35B-A3B NVFP4 and Qwen3.8-Flash-Next IQ2_XS, selected with the `model` parameter of `delegate_task` | Qwen4 12/12, Flash-Next 11/12 | Both passed the simpler tasks. Qwen4 was about 5–8× as fast. Flash-Next produced more output and failed one Rust run. Size and quantization differed, and the previous study used a different engine. |
| [2026-12-08 · Version, engine and quantization](2026-12-08-isolating-version-engine-quant.md) | Same newer llm-bridge build. Strata ran Qwen4 UD-Q4_K_XL and Flash-Next IQ3_S. Basalt ran Flash-Next UD-IQ3_XXS and the same GSQ-RCO IQ3_S weights converted to `.basalt`. | Strata Qwen4 12/12 (previously 9/12), Strata Flash-Next 12/12, Basalt IQ3_XXS 11/12, Basalt GSQ-RCO IQ3_S 10/12 | Qwen4 improved with the newer build. Flash-Next produced about twice as much output on Basalt across quantizations, including IQ2_XS. It spent more tokens reasoning per turn. A limited replay implicated the placement of the reasoning instruction, last on Strata and first on Basalt. |
| [2026-12-22 · Muse vs Qwen4 and tool limits](2026-12-22-muse-vs-qwen4-tool-limits.md) | Muse-Glimmer-1.5-30B NVFP4 and Qwen4-35B-A3B NVFP4 on one Basalt. Tasks from an anonymized ASP.NET Core / Vue 3 project. | Default limits: Muse 6/6, Qwen4 2/6. The 4 failed Qwen4 tasks passed 4/4 with higher limits. | Qwen4 needed 171–317 tool calls on multi-file tasks, above the default 120. Muse never reached that limit. Passing output still had bugs: of 6 behavior tests added afterwards, Muse passed 2 and Qwen4 3. |
| 2026-12-31 | `Muse-Glimmer-1.5-30B NVFP4` vs `Qwen4-35B-A3B NVFP4` (same Basalt) | 18 tasks from 5 private projects (anonymized) | Passed verification: Muse `18/18`, Qwen4 `15/18`; usable as is after review: Muse `7/18`, Qwen4 `4/18` | With diffs reviewed after verification, both are usable as is on fewer than half; Qwen4 also had 4 unfinished or unusable. See the [report](2026-12-31-muse-vs-qwen4-reviewed.md) |
