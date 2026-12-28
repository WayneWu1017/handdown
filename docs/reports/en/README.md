# handdown research reports

**English** | [繁體中文](../README.md)

[Benchmark highlights](../../benchmarks.md) · [Hardware profiles](hardware-profiles.md) · [Project home](../../../README.md)

[handdown](../../../README.md) lets a cloud coding agent such as Claude Code, Codex or Antigravity delegate work to a local model. These reports document what the local model produced, what the cloud agent had to change and how we measured the result. Older studies use the previous project name, `llm-bridge`.

## Choose a question

| Question | Reports | What we measured |
| --- | --- | --- |
| Did the local code make it into the finished work? | [Field reports](field/README.md) | Real development tasks, including verification failures, cloud fixes and retained code. These projects had no cloud-only control. |
| Did delegation change cloud usage or time? | [Delegation vs. cloud only](ab-experiment/README.md) | The same cloud model worked from matching starting points. We measured usage from Claude Code sessions and reran the verification commands. |
| How much does delegating save once a plan is agreed? | [From an implementation plan](plan-flow/README.md) | Both workflows started a new session from the same plan. Usage was measured as in the delegation experiments, plus hidden behaviour tests. |
| What changed when we switched local models or engines? | [Local model comparisons](model-comparison/README.md) | A script called the delegation tool directly. These trials measured local performance without a cloud agent. |
| Does handdown work with a given inference engine? | [Engine compatibility](compatibility/README.md) | The same tasks run once on that engine, with the failures and the handdown changes they led to. Measuring savings is not the aim. |

## Reading the evidence

The four designs answer different questions. Keep their pass rates and usage figures separate. A local task can fail its own verification and still contribute useful code after review. Only the controlled cloud comparisons measure the difference in cloud usage between workflows.

Most conditions have only a few repetitions. Results depend on the task instructions and the [host, engine and model settings](hardware-profiles.md). Changing engines can change kernels, quantization and speculative decoding together.

Field reports identify private projects by their technology stack and task type. The local model comparisons also include reproducible work from the public llm-bridge repository. Every English report links to its Traditional Chinese original.
