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
INITIAL_NOTE = (
    "The appendix omits four T8 rows. Both totals use the published group figures."
)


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


def parse_field_readme(text: str) -> dict:
    """One record per row of the batch table; each batch's source is the
    unique report file its stack cell links to."""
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
        stack = re.sub(r"\s*(?:跨端應用|全端網頁|桌面應用|網頁應用|伺服器應用|全端應用)$", "", stack)
        source = f"{FIELD_DIR}/{link.group(2)}"
        if not (REPO_ROOT / source).is_file():
            raise ValueError(f"the linked report does not exist: {source}")
        machine, engines, models = machine_cell.split("/")
        pass_m = re.fullmatch(r"`?(\d+)\s*/\s*(\d+)`?", pass_cell)
        if not pass_m or not 0 <= int(pass_m[1]) <= int(pass_m[2]) or int(pass_m[2]) == 0:
            raise ValueError(f"cannot parse the pass rate cell '{pass_cell}'")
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
                "passed": int(pass_m.group(1)),
                "tasks": int(pass_m.group(2)),
            }
        )
    if not batches:
        raise ValueError("the batch table has no rows")
    if len({b["source"] for b in batches}) != len(batches):
        raise ValueError("duplicate field report")
    return {"source": FIELD_README, "batches": batches}


def parse_ab_appendix(text: str, source: str) -> list[dict]:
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
        if not re.fullmatch(r"[TW]\d+", task) or arm not in ("A", "B"):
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


def build_ab_experiments() -> dict:
    experiments = []
    baselines = {}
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
        if exp_id == "initial":
            # The appendix lacks the T8 rows; use the totals the report itself
            # publishes ("加權用量加總：A `...`、B `...`") instead of the sums
            # of the listed rows, and never invent the missing rows.
            m = re.search(r"加權用量加總：A `([\d,]+)`、B `([\d,]+)`", text)
            if not m:
                raise ValueError(f"{source}: cannot find the published group totals")
            delegated, cloud = _num(m.group(1), source), _num(m.group(2), source)
        if not cloud:
            raise ValueError(f"{source}: missing cloud-only baseline")
        if exp_id in baselines:
            raise ValueError(f"{source}: duplicate experiment ID {exp_id}")
        baselines[exp_id] = cloud
        pct = round((cloud - delegated) / cloud * 100, 1)
        experiment = {
            "source": source,
            "id": exp_id,
            "version": version,
            "delegated_tokens": delegated,
            "cloud_tokens": cloud,
            "savings_pct": pct,
            "baseline_id": baseline_id,
            "runs": rows,
        }
        if exp_id == "initial":
            experiment["notes"] = INITIAL_NOTE
        experiments.append(experiment)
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
