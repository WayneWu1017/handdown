# Comparisons from an implementation plan

**English** | [繁體中文](../../plan-flow/README.md)

> Back to [all reports](../README.md) · [hardware profiles](../hardware-profiles.md)

These reports answer one question: **after agreeing on an implementation plan with the cloud agent, how much cloud usage does delegating the work save?** Unlike the [delegation experiments](../ab-experiment/README.md), both workflows start from the same plan, so the figures are not directly comparable.

| Date | Local model | Tasks x runs | Cloud usage saved |
| --- | --- | --- | --- |
| [2026-12-28](2026-12-28-plan-flow.md) | `Qwen4-35B-A3B NVFP4` (`win-5090`, `basalt`) | `3 x 2` | Sonnet 5.5 `75.0%`; Sonnet 5.6 `27.9%` (`low`), `24.8%` (default) |
