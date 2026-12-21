# Paired comparison on `0.12.1` with two unmerged changes, 7 tasks × 2 runs × 2 arms

**English** | [繁體中文](../../ab-experiment/2026-12-18-rerun-adjacent-ab.md)

> [Cloud comparisons](README.md) · [All reports](../README.md) · [Hardware profiles](../hardware-profiles.md)

The first comparison ran both workflows on [2026-12-15](2026-12-15-delegation-vs-cloud-only.md). The [next trial](2026-12-15-rerun-v0.11.1.md) repeated only arm A. Here we ran both arms again, scheduling the delegated and cloud-only attempts close together to measure savings under similar conditions.

**Results.** All `28` runs across `7` tasks passed without hanging. Total price-weighted usage fell by **`27.2%`** with delegation. The median saving per task was **`23.5%`**. Savings differed from the two previous batches by `−2.5` to `−7` percentage points and stayed within `±5` points of the first. We saw no clear trend or measurable reduction from the two changes described below.

- **Test date**: `2026-12-18`
- **handdown version**: `0.12.1` plus two **not-yet-merged** changes, built locally after merging (`handdown 0.12.1 (e549065)`; this commit exists only locally):
  - [PR #63](https://github.com/WayneWu1017/handdown/pull/63): the diff cap in the final report was raised from `40` lines to `600` lines, and the cloud is told "the `diff:` is the whole change."
  - [PR #64](https://github.com/WayneWu1017/handdown/pull/64): stop background processes the command left behind when it ends, and no longer wait on output pipes they hold.
- **Other conditions**: same as the previous two batches. Inference host `win-5060ti`, engine `basalt`, local model `Qwen4-35B-A3B NVFP4`, `claude-sonnet-5-5`, the same task descriptions and arm A delegation instruction (per-task hashes match the previous two batches), the same weighting formula and verification process. For the method, see [the first report §1](2026-12-15-delegation-vs-cloud-only.md#1-method). **Claude Code is `2.1.351`** (the previous two batches were `2.1.347`).
- **Scale**: `7` tasks × `2` runs × arms A and B = `28` cells, with A and B executed adjacently within the same time window (about `40` minutes). All `28` cells are valid; none were stopped manually.
- **One task fewer**: the previous two batches' T2 (C++ control) was not run. Its environment check (putting in the real solution should turn it green) failed on this machine; I did not investigate the cause, so it is excluded. In the comparisons with the previous two batches below, **the previous batches' numbers have all been recomputed on just the same `7` tasks**, so they differ from the original reports.

## 1. Results

### Per task

| Task | A weighted median | B weighted median | Net saving | First batch | `0.11.1` A (B from first batch) | A / B wall clock (seconds) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| T8 Python service (large) | 53,540 | 164,114 | **67.4%** | 64.0% | 67.8% | 140 / 62 |
| T5 themes and localization (medium) | 68,353 | 110,376 | **38.1%** | 50.4% | 17.8% | 65 / 46 |
| T3 Go cache (medium) | 61,152 | 83,314 | 26.6% | 36.8% | 17.6% | 52 / 33 |
| T6 metrics statistics (large) | 65,948 | 86,150 | 23.5% | 26.9% | 39.0% | 87 / 40 |
| T1 Go override (small) | 79,617 | 88,816 | 10.4% | 11.5% | 31.8% | 207 / 31 |
| T7 Rust supervisor (large) | 109,435 | 101,829 | −7.5% | −29.9% | 30.5% | 222 / 69 |
| T4 API client (medium) | 68,484 | 61,166 | −12.0% | −33.1% | −5.6% | 55 / 28 |

Each workflow ran just `2` attempts per task. Much of the variation between tasks may be noise (see §3).

> **Reading T7.** The first-batch figure above follows the original recap. It differs from the first report’s raw logs. See the [recalculation from the individual runs](../../../benchmarks/cloud-savings.md#did-the-same-tasks-save-tokens-each-time).

### Totals

| | First batch (`0.11.0`) | `0.11.1` (A rerun, B from first batch) | This batch (A, B adjacent) |
| --- | ---: | ---: | ---: |
| Median net saving across tasks (same `7` tasks) | `26.9%` | `30.5%` | **`23.5%`** |
| Aggregate weighted-usage net saving (same `7` tasks, per-cell average) | `29.7%` | `34.2%` | **`27.2%`** |
| Arm A average weighted usage per cell | `73,413` | `68,671` | `72,361` |
| Arm B average weighted usage per cell | `104,368` | `104,368` | `99,395` |
| Arm A pass rate | `13/14` (`1` cell aborted) | `14/14` | `14/14` |
| Arm B pass rate | `14/14` | (reused) | `14/14` |
| Arm A cells that delegated | — | — | `14/14` (`1` delegation per run) |

Other: arm A output tokens `38,180`, arm B `88,128` (A about `57%` less); reported amounts by `claude` (API prices) US$`2.03` for arm A, US$`2.78` for arm B; wall clock arm A totals `1,658` seconds, arm B `616` seconds (about `2.5` times excluding T7); no test files modified, no timeouts. All cache writes were at the 1-hour tier (all `736,861` tokens), consistent with the previous two batches.

### Compared with the previous two batches

- Against the first batch: median `−3.4` points, aggregate `−2.5` points, within `±5`, **no visible change**.
- Against `0.11.1`: median `−7.0` points, aggregate `−7.0` points, beyond `±5`. But that batch's B was reused from the first batch at a different time; this batch's B is about `5%` cheaper than the first batch's (`99,395` vs `104,368`), and A is about `5%` more expensive than `0.11.1`'s (`72,361` vs `68,671`). Both sides are within the range of noise, **so this cannot be judged a regression**, and there is no evidence that this batch's changes reduced cloud usage.

### Whether each of the two changes had an effect

- **#63 (report carries the full diff):** the mechanism worked, but usage did not drop. In `10` of the `14` cells the final report carried an inline diff, and in only `1` of those cells was a `git diff` run afterwards; without inline diffs in `0.11.1` the ratio was `6/16`. But the number of rounds after the report averaged `2.9` (also `2.9` if you look only at the `10` cells with the diff), no fewer than `0.11.1`, and arm A usage did not drop either. That round after the report (reading the report, answering) still happens; the diff now enters the context via the report instead of via `git diff`, and that round's tokens are about the same. Also, in `4` cells (T7 twice, T8 twice) the final report carried no inline diff because their diffs exceeded `600` lines (added lines: T7 `5,214`, `5,335`; T8 `903`, `595`; the latter also exceed the cap once deleted lines and headers are added).
- **#64 (stop leftover processes):** this batch **never triggered it**. No record in the local tasks shows the "stopped leftover processes" note even once; both T7 runs completed normally (`194`, `250` seconds). All that can be said is: it did not slow down normal tasks. The problem it addresses is described in the next section.

## 2. Observations

These are facts, not judgments.

- **Before this batch, an arm A experiment validating #63 had one cell hang for nearly two hours** (T7, `2026-12-17`). The code the local model wrote started and monitored a child process; after the test finished it left `supervisor_probe.exe` and `fake_basalt.exe` running, holding the executables the build needs to overwrite, so every subsequent build failed with `Access is denied`, and the local model failed verification `3` times in a row. That cell was finally cut off by the `3000`-second cap, and then the experiment harness's own final verification hung too (it reads output through a pipe; the leftover processes held the pipe, and even its own `1800`-second timeout did not help), and the whole batch died; I continued only after killing those two leftover processes. That cell is recorded as a hand abort and is not included in any numbers.
- **Reproduction (Windows):** `run_verify("start /b ping -n 25 127.0.0.1", timeout 10 seconds)` waits out the full timeout in all three forms (no redirection, `>nul`, `>nul 2>&1`) before returning, and `ping.exe` is still alive after the timeout. Cause: on Windows, child processes inherit the pipe's write end; command-line redirection cannot block that; the shell has already exited, and `taskkill /T` cannot find the grandchild process. #64 fixes exactly this.
- **This batch's driver differs from the previous two batches in two places** (only on the experiment harness's driver side, not affecting cloud usage): the final verification now writes its output to a file instead of using a pipe, and leftover test processes under `D:\w` are cleaned up before and after each cell.
- **Neither T7 run hung in this batch**, but T7's results have varied widely across the previous two batches (`−29.9%`, `30.5%`, and this time `−7.5%`), and I don't know which part is due to the local model writing different code.

## 3. Limitations

All the limitations of the first report §5 apply, plus:

- **These are the results of "`0.12.1` plus two unmerged changes,"** not of any release. To answer whether #63 alone has an effect, another batch with A and B differing only by this one change would be needed; this batch cannot do that.
- **T2 is missing**, so all comparisons with the previous two batches recompute on just the `7` tasks and differ from the original reports.
- **Only `2` runs per cell, no statistical tests.** The single-task movement measured in the previous report was `−32%` to `+66%`, and this batch is the same (e.g., T5's net saving across the three batches is `50.4%`, `17.8%`, `38.1%`).
- **The Claude Code version differs** (`2.1.351` vs `2.1.347`); this factor was not isolated.
- "Pass" only means the verification command went green; no one has read the quality of the code the local model wrote.

## 4. Recommendations

Judgment, not measured fact.

1. **Keep the README's "about 30%" figure unchanged.** The aggregate net saving across the three batches on the same `7` tasks is `29.7%`, `34.2%`, `27.2%`; there is no new evidence that would change the number.
2. **Don't ship #63 for savings.** It does make the cloud skip running `git diff`, but neither batch's data shows usage dropping. Whether to merge depends on whether you want this behavior (the report carries up to `600` extra lines of diff), but don't claim savings in the release notes.
3. **#64 is a correctness fix, not a usage fix**, on the strength of the near-two-hour hang described in the previous section and the reproducible case. It can be merged independently.
4. **Large, multi-file tasks with a clear verification command are stably worth it (T8, T5, T6); small tasks and tasks the cloud finishes in a few rounds are not (T4, T1).** This is the third time the same direction has appeared.

## Appendix of individual runs

Weighted usage (cache writes all at the 1-hour tier).

| Task | Arm | Run | Weighted usage | Verification | Delegations | Local status | Wall time (s) |
| --- | --- | ---: | ---: | --- | ---: | --- | ---: |
| T7 | A | 1 | 123,498 | Pass | 1 | `success` | 194 |
| T7 | A | 2 | 95,372 | Pass | 1 | `success` | 250 |
| T7 | B | 1 | 100,105 | Pass | — | — | 71 |
| T7 | B | 2 | 103,553 | Pass | — | — | 66 |
| T3 | A | 1 | 54,346 | Pass | 1 | `success` | 58 |
| T3 | A | 2 | 67,958 | Pass | 1 | `success` | 46 |
| T3 | B | 1 | 84,286 | Pass | — | — | 36 |
| T3 | B | 2 | 82,342 | Pass | — | — | 31 |
| T1 | A | 1 | 56,709 | Pass | 1 | `success` | 139 |
| T1 | A | 2 | 102,526 | Pass | 1 | `verify_failed` | 276 |
| T1 | B | 1 | 87,931 | Pass | — | — | 31 |
| T1 | B | 2 | 89,702 | Pass | — | — | 31 |
| T8 | A | 1 | 51,572 | Pass | 1 | `success` | 164 |
| T8 | A | 2 | 55,507 | Pass | 1 | `success` | 116 |
| T8 | B | 1 | 152,797 | Pass | — | — | 57 |
| T8 | B | 2 | 175,431 | Pass | — | — | 67 |
| T4 | A | 1 | 62,509 | Pass | 1 | `success` | 55 |
| T4 | A | 2 | 74,458 | Pass | 1 | `success` | 54 |
| T4 | B | 1 | 61,566 | Pass | — | — | 27 |
| T4 | B | 2 | 60,766 | Pass | — | — | 28 |
| T6 | A | 1 | 62,106 | Pass | 1 | `success` | 55 |
| T6 | A | 2 | 69,790 | Pass | 1 | `success` | 120 |
| T6 | B | 1 | 81,562 | Pass | — | — | 37 |
| T6 | B | 2 | 90,738 | Pass | — | — | 44 |
| T5 | A | 1 | 72,582 | Pass | 1 | `success` | 56 |
| T5 | A | 2 | 64,125 | Pass | 1 | `success` | 75 |
| T5 | B | 1 | 120,674 | Pass | — | — | 50 |
| T5 | B | 2 | 100,079 | Pass | — | — | 41 |
