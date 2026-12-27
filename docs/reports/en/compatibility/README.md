# Engine compatibility tests

**English** | [繁體中文](../../compatibility/README.md)

[All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

These reports answer one question: **does handdown work with a given inference engine?** Real tasks are run on that engine, and we record what failed and what handdown changed. Measuring savings is not the aim and engine speed is not compared; where a report has a cloud-only comparison, it says so. Do not compare these numbers with the other three kinds of report.

## Studies

| Date and report | Engine and model | What ran | Result |
| --- | --- | --- | --- |
| [2026-12-27 · Local model only](2026-12-27-ollama-local-only.md) | Ollama 0.40.26, `Qwen4-35B-A3B Q4_K_M` (`win-5060ti`) | A script delegated 11 tasks directly, no cloud agent | Before the fixes: `6/11` (context 65,536, failures rerun at 131,072); 3 problems found and fixed |
| [2026-12-27 · Cloud delegating](2026-12-27-ollama-cloud-delegation.md) | Same, with the fixes (context 131,072) | A cloud agent delegated 11 tasks, compared with cloud only | Verification `11/11`; the cloud agent edited code on every task, the local model reported success on `5`; 3% more cloud usage than cloud only |
