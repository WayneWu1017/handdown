#!/usr/bin/env python3
"""Export the benchmark reports under docs/reports to machine-readable JSON.

usage: export_benchmarks.py [--check] [--output-dir DIR]

Writes pretty JSON (UTF-8, LF, no BOM) to docs/benchmarks/data/
{field-tests,ab-experiments}.json. `--check` compares with the files on disk
and exits non-zero on drift or missing files. `--output-dir` overrides the
output directory (used by the tests, which never touch the repository).
"""
import argparse
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
FIELD_README = "docs/reports/field/README.md"
FIELD_DIR = "docs/reports/field"
AB_DIR = "docs/reports/ab-experiment"

# Report file, experiment ID, version, ID of the reused B group if any.
AB_REPORTS = [
    ("2026-12-15-delegation-vs-cloud-only.md", "initial", "0.11.0", None),
    ("2026-12-15-rerun-v0.11.1.md", "rerun", "0.11.1", "initial"),
    ("2026-12-18-rerun-adjacent-ab.md", "paired", "0.12.1+e549065", None),
    ("2026-12-18-pilot-private-projects.md", "pilot", "0.12.1+e549065", None),
]
# Experiments with one cloud-only group and two delegated groups. They are exported to their own file, so
# readers of ab-experiments.json keep seeing only delegated-versus-cloud pairs.
# Report file, experiment ID, version.
THREE_WAY_REPORTS = [
    ("2026-12-23-cloud-vs-muse-vs-qwen4.md", "two-models", "0.16.1"),
]
THREE_WAY_ARMS = {"A-M": "muse-glimmer-nvfp4", "A-Q": "qwen4-35b-a3b"}
INITIAL_NOTE = (
    "The appendix omits four T8 rows. Both totals use the published group figures."
)

# These 12 batches lack delivery classification. The field review
# (docs/benchmarks/real-world.md, the rows marked †) reconstructed their
# deliveries after the fact. The review only publishes a total delivery count
# for them (no independent/assisted split), so their evidence stays
# "retrospective" and their deliveries are counted without a split.
RETROSPECTIVE_DELIVERIES = {
    "2026-12-02-v0.1.0-rust-tauri-svelte.md",
    "2026-12-03-old-nextjs-typescript.md",
    "2026-12-03-old-python-flutter-go.md",
    "2026-12-03-v0.1.0-rust-tauri-svelte.md",
    "2026-12-04-v0.1.0-rust-tauri-windows-service.md",
    "2026-12-07-v0.2.0-vue-typescript.md",
    "2026-12-09-v0.3.0-rust-tauri-vanilla.md",
    "2026-12-09-v0.4.0-rust-tauri-svelte.md",
    "2026-12-10-v0.4.0-rust-tauri-vanilla.md",
    "2026-12-11-v0.5.1-rust-tauri-svelte.md",
    "2026-12-12-v0.6.0-rust-tokio-mcp.md",
    "2026-12-13-v0.7.0-rust-tokio-mcp.md",
}

# Delivery classes recorded per task row as `原生狀態 / 交付分類`, in report order.
DELIVERY_CLASSES = ("獨立成功", "協作成功", "部分完成", "完全失敗")
NATIVE_STATUSES = {"success", "verify_failed", "gave_up", "running", "needs_input", "cancelled", "timed_out", "error"}
_TASK_ROW = re.compile(r"(?:Task|任務)\s+(\d+[a-z]?)")
_RESULT_WITH_CLASS = re.compile(r"`([a-z_]+)\s*/\s*([^`/]+?)\s*`")
_RESULT_PLAIN = re.compile(r"`([a-z_]+)`")


def _code(value: str) -> str | None:
    value = value.strip().strip("`")
    return None if value == "—" else value


def _num(text: str, where: str) -> int:
    try:
        return int(text.replace(",", "").strip("`"))
    except ValueError:
        raise ValueError(f"{where}: expected a number, got '{text}'")


def _cells(line: str) -> list[str]:
    line = line.strip()
    if not line.startswith("|") or not line.endswith("|"):
        raise ValueError(f"malformed table row: '{line}'")
    return [c.strip() for c in line[1:-1].split("|")]


def _is_sep(cells: list[str]) -> bool:
    return all(re.fullmatch(r":?-{2,}:?", c) for c in cells if c)


def _find_table(lines: list[str], pred) -> int:
    """Index of the first table row satisfying pred, or fail."""
    for i, line in enumerate(lines):
        if line.strip().startswith("|") and pred(_cells(line)):
            return i
    raise ValueError("no matching table found")


def _rows_after_table(lines: list[str], header_i: int) -> list[list[str]]:
    """Data rows of the table starting at header_i, in source order."""
    if header_i + 1 >= len(lines) or not _is_sep(_cells(lines[header_i + 1])):
        raise ValueError("table has no separator row after the header")
    out = []
    for line in lines[header_i + 2 :]:
        if not line.strip().startswith("|"):
            return out
        cells = _cells(line)
        if _is_sep(cells):
            raise ValueError("unexpected separator row inside the table")
        out.append(cells)
    return out


def _field_summary_counts(text: str, source: str) -> dict:
    """The report's 交付與保留產出摘要 table as {label: count}; rows whose value
    is not a plain count (percentages, line counts) are skipped."""
    lines = text.split("\n")
    try:
        header = _find_table(lines, lambda c: c[:1] == ["評估指標"])
    except ValueError:
        return {}
    counts = {}
    for cells in _rows_after_table(lines, header):
        if len(cells) != 2:
            raise ValueError(f"{source}: summary row needs 2 cells, got {len(cells)}: '{cells}'")
        try:
            counts[cells[0]] = _num(cells[1], source)
        except ValueError:
            continue
    return counts


def _task_rows(text: str, source: str) -> list[dict]:
    """Individual task rows of the section 1 table: the table whose header
    starts with a 任務 column. Returns one record per row with the native
    status and, when the report classifies delivery, the delivery class."""
    lines = text.split("\n")
    try:
        header = _find_table(lines, lambda c: c[0] == "任務")
    except ValueError:
        raise ValueError(f"{source}: no task table found")
    rows, seen = [], set()
    for cells in _rows_after_table(lines, header):
        label = cells[0].strip().strip("*").strip()
        match = _TASK_ROW.fullmatch(label)
        if not match:
            if rows:
                break  # the first non-task row ends the task rows (合計 rows, footnotes)
            raise ValueError(f"{source}: unrecognized task row label '{cells[0]}'")
        task = match[1]
        if task in seen:
            raise ValueError(f"{source}: duplicate task row {task}")
        seen.add(task)
        if len(cells) < 4:
            raise ValueError(f"{source}: task row needs 4 cells, got {len(cells)}: '{cells}'")
        result = cells[3]
        status = classification = None
        if m := _RESULT_WITH_CLASS.search(result):
            status, classification = m.group(1), m.group(2).strip()
        elif m := _RESULT_PLAIN.search(result):
            status = m.group(1)
        if status is None:
            raise ValueError(f"{source}: cannot parse the result cell '{result}'")
        if status not in NATIVE_STATUSES:
            raise ValueError(f"{source}: unknown native status '{status}' in '{result}'")
        if classification is not None and classification not in DELIVERY_CLASSES:
            raise ValueError(f"{source}: unknown delivery classification '{classification}' in '{result}'")
        rows.append({"task": task, "passed": status == "success", "classification": classification})
    if not rows:
        raise ValueError(f"{source}: the task table has no rows")
    return rows


def classify_delivery(text: str, source: str, tasks: int) -> dict:
    """Delivery counts derived from the individual task rows. The report's own
    summary table is only a cross-check; rows without a delivery class leave
    the batch unclassified instead of assuming a delivery."""
    rows = _task_rows(text, source)
    if len(rows) != tasks:
        raise ValueError(f"{source}: the task table lists {len(rows)} rows but the batch table says {tasks}")
    passed = sum(1 for r in rows if r["passed"])
    independent = sum(1 for r in rows if r["classification"] == "獨立成功")
    assisted = sum(1 for r in rows if r["classification"] == "協作成功")
    partial = sum(1 for r in rows if r["classification"] == "部分完成")
    # The intersection counted straight from the rows: delivered without a
    # native pass is never derived as delivered minus passed.
    without_pass = sum(1 for r in rows if not r["passed"] and r["classification"] in ("獨立成功", "協作成功"))
    failed = sum(1 for r in rows if r["classification"] == "完全失敗")
    classified = independent + assisted + partial + failed
    if 0 < classified < len(rows):
        raise ValueError(f"{source}: only {classified} of {len(rows)} task rows carry a delivery classification")
    if classified == len(rows):
        summary = _field_summary_counts(text, source)
        if "委派任務數" in summary and summary["委派任務數"] != tasks:
            raise ValueError(f"{source}: the summary counts {summary['委派任務數']} tasks, not {tasks}")
        for label, counted in (("獨立成功", independent), ("協作成功", assisted),
                               ("部分完成", partial), ("完全失敗", failed)):
            if label in summary and summary[label] != counted:
                raise ValueError(f"{source}: the summary counts {counted} {label} tasks, not {summary[label]}")
    return {
        "passed": passed,
        "delivered": independent + assisted if classified == len(rows) else None,
        "assisted": assisted if classified == len(rows) else None,
        "without_pass": without_pass if classified == len(rows) else None,
        "partial": partial if classified == len(rows) else None,
        "evidence": "classified" if classified == len(rows) else "unknown",
    }


def parse_field_readme(text: str, root: Path | None = None) -> dict:
    """One record per row of the batch table; each batch's source is the
    unique report file its stack cell links to."""
    root = root or REPO_ROOT
    lines = text.split("\n")
    header = _find_table(lines, lambda c: len(c) >= 3 and c[:2] == ["日期", "版本"] and c[2].startswith("技術棧"))
    batches = []
    for cells in _rows_after_table(lines, header):
        if len(cells) != 7:
            raise ValueError(f"batch row needs 7 cells, got {len(cells)}: '{cells}'")
        date, version, stack_cell, cloud, machine_cell, pass_cell, _ = cells
        if date != "未記錄" and not re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:[–-]\d{2}(?:-\d{2})?)?", date):
            raise ValueError(f"cannot parse the date cell '{date}'")
        version = version.strip("`")
        if not re.fullmatch(r"Old|v\d+\.\d+\.\d+", version):
            raise ValueError(f"cannot parse the version cell '{version}'")
        link = re.search(r"\[([^\]]+)\]\(([^)#]+)\)", stack_cell)
        if not link:
            raise ValueError(f"the stack cell has no Markdown link: '{stack_cell}'")
        stack = re.sub(r"（[^）]*）$", "", link.group(1)).replace("原生前端", "vanilla JS")
        stack = re.sub(r"\s*(?:跨端應用|全端網頁|桌面應用|網頁應用|伺服器應用|全端應用|文件與測試)$", "", stack)
        name = link.group(2)
        if not re.fullmatch(r"[\w.-]+\.md", name):
            raise ValueError(f"expected a field report filename: {name}")
        source = f"{FIELD_DIR}/{name}"
        if not (root / source).is_file():
            raise ValueError(f"the linked report does not exist: {source}")
        machine, engines, models = machine_cell.split("/")
        pass_m = re.fullmatch(r"`?(\d+)\s*/\s*(\d+)`?", pass_cell)
        if not pass_m or not 0 <= int(pass_m[1]) <= int(pass_m[2]) or int(pass_m[2]) == 0:
            raise ValueError(f"cannot parse the pass rate cell '{pass_cell}'")
        passed, tasks = int(pass_m.group(1)), int(pass_m.group(2))
        if name in RETROSPECTIVE_DELIVERIES:
            # The review reconstructed these deliveries after the fact and
            # could not reliably split them by how the code reached delivery.
            delivery = {"delivered": tasks, "assisted": None,
                        "without_pass": tasks - passed, "evidence": "retrospective"}
        else:
            derived = classify_delivery((root / source).read_text(encoding="utf-8"), source, tasks)
            if derived["passed"] != passed:
                raise ValueError(
                    f"{source}: the task rows show {derived['passed']} passes but the batch table says {passed}"
                )
            delivery = derived
        batches.append(
            {
                "source": source,
                "date": None if date == "未記錄" else date,
                "version": version,
                "stack": stack,
                "cloud": _code(cloud),
                "machine": _code(machine),
                "engines": [_code(e) for e in engines.split(",")],
                "models": [_code(m) for m in models.split(",")],
                "passed": passed,
                "tasks": tasks,
                "delivered": delivery["delivered"],
                "assisted": delivery["assisted"],
                "delivered_without_native_pass": delivery["without_pass"],
                "evidence": delivery["evidence"],
            }
        )
    if not batches:
        raise ValueError("the batch table has no rows")
    if len({b["source"] for b in batches}) != len(batches):
        raise ValueError("duplicate field report")
    return {"source": FIELD_README, "batches": batches}


def parse_ab_appendix(text: str, source: str, arms: tuple = ("A", "B")) -> list[dict]:
    """Appendix rows (task, arm, [attempt,] weighted tokens, seconds) in source
    order. The appendix is the table whose header has a 組 column."""
    lines = text.split("\n")
    header_i = _find_table(lines, lambda c: "組" in c and "加權用量" in c)
    header = _cells(lines[header_i])
    if header[:2] != ["題", "組"] or "牆鐘（秒）" not in header:
        raise ValueError(f"{source}: the appendix header is not recognised: '{header}'")
    rows, seen = [], set()
    for cells in _rows_after_table(lines, header_i):
        if len(cells) != len(header):
            raise ValueError(f"{source}: appendix row needs {len(header)} cells, got {len(cells)}: '{cells}'")
        task, arm = cells[0], cells[1]
        if not re.fullmatch(r"[TW]\d+", task) or arm not in arms:
            raise ValueError(f"{source}: unknown task/arm '{task}/{arm}' in appendix row")
        attempt = _num(cells[header.index("次")], source) if "次" in header else 1
        if attempt < 1:
            raise ValueError(f"{source}: invalid attempt {attempt}")
        if (task, arm, attempt) in seen:
            raise ValueError(f"{source}: duplicate appendix row {task}/{arm} attempt {attempt}")
        seen.add((task, arm, attempt))
        rows.append(
            {
                "task": task,
                "arm": arm,
                "attempt": attempt,
                "weighted_tokens": _num(cells[header.index("加權用量")], source),
                "seconds": _num(cells[header.index("牆鐘（秒）")], source),
            }
        )
    if not rows:
        raise ValueError(f"{source}: the appendix table has no rows")
    return rows


def _arm_sum(rows: list[dict], arm: str) -> int:
    total = sum(r["weighted_tokens"] for r in rows if r["arm"] == arm)
    if total == 0:
        raise ValueError(f"no rows for arm {arm}")
    return total


def _arm_seconds(rows: list[dict], arm: str) -> int:
    total = sum(r["seconds"] for r in rows if r["arm"] == arm)
    if total == 0:
        raise ValueError(f"no times for arm {arm}")
    return total


def build_ab_experiments() -> dict:
    experiments = []
    baselines = {}
    baseline_seconds = {}
    for name, exp_id, version, baseline_id in AB_REPORTS:
        source = f"{AB_DIR}/{name}"
        path = REPO_ROOT / source
        if not path.is_file():
            raise ValueError(f"missing report: {source}")
        text = path.read_text(encoding="utf-8")
        rows = parse_ab_appendix(text, source)
        delegated = _arm_sum(rows, "A")
        if baseline_id and any(r["arm"] == "B" for r in rows):
            raise ValueError(f"{source}: reused baseline conflicts with fresh B runs")
        if not baseline_id:
            arm_a = {(r["task"], r["attempt"]) for r in rows if r["arm"] == "A"}
            arm_b = {(r["task"], r["attempt"]) for r in rows if r["arm"] == "B"}
            if arm_a != arm_b:
                raise ValueError(f"{source}: unmatched attempts {sorted(arm_a ^ arm_b)}")
        cloud = baselines.get(baseline_id) if baseline_id else _arm_sum(rows, "B")
        delegated_s = _arm_seconds(rows, "A")
        cloud_s = baseline_seconds.get(baseline_id) if baseline_id else _arm_seconds(rows, "B")
        if exp_id == "initial":
            # The appendix lacks the T8 rows; use the totals the report itself
            # publishes ("加權用量加總：A `...`、B `...`") instead of the sums
            # of the listed rows, and never invent the missing rows.
            m = re.search(r"加權用量加總：A `([\d,]+)`、B `([\d,]+)`", text)
            if not m:
                raise ValueError(f"{source}: cannot find the published group totals")
            delegated, cloud = _num(m.group(1), source), _num(m.group(2), source)
            m = re.search(r"全部 A 組合計約 `([\d,]+)` 秒，B 組約 `([\d,]+)` 秒", text)
            if not m:
                raise ValueError(f"{source}: cannot find the published group times")
            delegated_s, cloud_s = _num(m.group(1), source), _num(m.group(2), source)
        if not cloud:
            raise ValueError(f"{source}: missing cloud-only baseline")
        if exp_id in baselines:
            raise ValueError(f"{source}: duplicate experiment ID {exp_id}")
        baselines[exp_id] = cloud
        baseline_seconds[exp_id] = cloud_s
        pct = round((cloud - delegated) / cloud * 100, 1)
        experiment = {
            "source": source,
            "id": exp_id,
            "version": version,
            "delegated_tokens": delegated,
            "cloud_tokens": cloud,
            "savings_pct": pct,
            "delegated_seconds": delegated_s,
            "cloud_seconds": cloud_s,
            "baseline_id": baseline_id,
            "runs": rows,
        }
        if exp_id == "initial":
            experiment["notes"] = INITIAL_NOTE
        experiments.append(experiment)
    return {"experiments": experiments}


def build_three_way_experiments() -> dict:
    experiments = []
    for name, exp_id, version in THREE_WAY_REPORTS:
        source = f"{AB_DIR}/{name}"
        rows = parse_ab_appendix((REPO_ROOT / source).read_text(encoding="utf-8"), source,
                                 arms=("B", *THREE_WAY_ARMS))
        attempts = {arm: {(r["task"], r["attempt"]) for r in rows if r["arm"] == arm} for arm in ("B", *THREE_WAY_ARMS)}
        for arm in THREE_WAY_ARMS:
            if attempts[arm] != attempts["B"]:
                raise ValueError(f"{source}: unmatched attempts for {arm}: {sorted(attempts[arm] ^ attempts['B'])}")
        cloud, cloud_s = _arm_sum(rows, "B"), _arm_seconds(rows, "B")
        delegated = [
            {
                "arm": arm,
                "model": model,
                "delegated_tokens": _arm_sum(rows, arm),
                "savings_pct": round((cloud - _arm_sum(rows, arm)) / cloud * 100, 1),
                "delegated_seconds": _arm_seconds(rows, arm),
            }
            for arm, model in THREE_WAY_ARMS.items()
        ]
        experiments.append({"source": source, "id": exp_id, "version": version, "cloud_tokens": cloud,
                            "cloud_seconds": cloud_s, "delegated": delegated, "runs": rows})
    return {"experiments": experiments}


def dump(data: dict) -> str:
    return json.dumps(data, ensure_ascii=False, indent=2) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="export the benchmark reports to JSON")
    parser.add_argument("--check", action="store_true", help="fail on drift from the files on disk")
    parser.add_argument("--output-dir", metavar="DIR", help="write elsewhere (default docs/benchmarks/data)")
    args = parser.parse_args(argv[1:])
    out_dir = Path(args.output_dir) if args.output_dir else REPO_ROOT / "docs" / "benchmarks" / "data"
    try:
        rendered = {
            "field-tests.json": dump(parse_field_readme((REPO_ROOT / FIELD_README).read_text(encoding="utf-8"))),
            "ab-experiments.json": dump(build_ab_experiments()),
            "three-way-experiments.json": dump(build_three_way_experiments()),
        }
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    if args.check:
        for name, expected in rendered.items():
            try:
                actual = (out_dir / name).read_text(encoding="utf-8")
            except FileNotFoundError:
                print(f"error: {out_dir / name} is missing; run scripts/export_benchmarks.py", file=sys.stderr)
                return 1
            if actual != expected:
                print(f"error: {out_dir / name} is out of date; run scripts/export_benchmarks.py", file=sys.stderr)
                return 1
        return 0
    for name, text in rendered.items():
        path = out_dir / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        print(f"wrote {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
