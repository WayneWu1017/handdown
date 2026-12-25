#!/usr/bin/env python3
"""Convert the pre-v0.20 field reports under docs/reports/field into model
database submissions.

usage: convert_field_reports.py [--check]

One submission JSON per report (the `stats --export` format 2 plus the top-level
`source` and `report` keys) is written to data/models/submissions/<report stem>.json.
Only reports whose filename version is at most v0.19 (or `old`) are converted;
newer field reports are exported directly and must not be converted. `--check`
compares with the files on disk and fails on drift, missing files or stray
field-report submissions.

Sizes follow delegate_task's definition, applied to the finished line count of
the report row. data/models/task_files.json gives the number of files a row
touched, for the rows where the report does not and the size depends on it.
"""
import argparse
import json
import re
import statistics
import sys
from pathlib import Path

from export_benchmarks import (
    FIELD_DIR,
    REPO_ROOT,
    _field_summary_counts,
    _find_table,
    _rows_after_table,
    dump,
)

SUBMISSION_DIR = Path("data/models/submissions")
FILE_COUNTS = Path("data/models/task_files.json")

NOTE = ("Converted from a field report; verify is the native status in the report, "
        "delivery is its delivery classification.")

# The inference machines of the field reports and their (gpu, vram_gb, ram_gb).
MACHINES = {
    "win-5060ti": ("NVIDIA GeForce RTX 5060 Ti", 16, 94),
    "win-5090": ("NVIDIA GeForce RTX 5090", 32, 63),
}

TASK_TYPES = {
    "單檔實作": "single_file",
    "跨檔整合": "cross_file",
    "UI / 樣式": "ui",
    "補測試": "tests",
    "重構 / 修 Bug": "refactor_fix",
    "資料 / 腳本": "data_script",
}

DELIVERY_CLASSES = {
    "獨立成功": "independent",
    "協作成功": "assisted",
    "部分完成": "partial",
    "完全失敗": "failed",
}

_VERSION_RE = re.compile(r"v(\d+\.\d+\.\d+)")
_OLD_RE = re.compile(r"-old-", re.IGNORECASE)
_LABEL_RE = re.compile(r"(?:Task\s+\d+[a-z]?(?:（[^）]*）)?|任務\s+\d+[a-z]?(?:（[^）]*）)?|\d+\s+\S.*)")
_RESULT_WITH_CLASS = re.compile(r"`([a-z_]+)\s*/\s*([^`/]+?)\s*`")
_RESULT_PLAIN = re.compile(r"`([a-z_]+)`")
_DURATION = re.compile(r"(?:(\d+)m)?(\d+)s")
_PLUS_MINUS = re.compile(r"\+(\d[\d,]*)\s*/\s*-(\d[\d,]*)")


def _bullet(text: str, label: str, name: str) -> str:
    m = re.search(rf"^\s*-\s*\*\*{label}\*\*\s*[:：]\s*(.+)$", text, re.MULTILINE)
    if not m:
        raise ValueError(f"{name}: missing the {label} header line")
    return m.group(1)


def _header(text: str, name: str) -> dict:
    machine_code = _bullet(text, "推論機", name).strip().strip("`").strip()
    if machine_code not in MACHINES:
        raise ValueError(f"{name}: unknown machine '{machine_code}'")
    gpu, vram_gb, ram_gb = MACHINES[machine_code]
    server = _bullet(text, "引擎", name)
    server_code = re.search(r"`([^`]+)`", server)
    if not server_code:
        raise ValueError(f"{name}: cannot parse the engine code from '{server}'")
    model_line = _bullet(text, "模型", name)
    model_code = re.search(r"`([^`]+)`", model_line)
    if not model_code:
        raise ValueError(f"{name}: cannot parse the model code from '{model_line}'")
    model = model_code.group(1)
    found = {level for level in ("low", "medium", "high") if level in model_line.lower()}
    reasoning = found.pop() if len(found) == 1 else None
    context_window = 262144 if ("262.1k" in model_line or "262144" in model_line) else None
    return {
        "server": server_code.group(1),
        "gpu": gpu,
        "vram_gb": vram_gb,
        "ram_gb": ram_gb,
        "model": model,
        "reasoning": reasoning,
        "context_window": context_window,
    }


def _filename_version(name: str) -> list[str]:
    """The handdown versions of a report filename; `old` means none."""
    if _OLD_RE.search(name):
        return []
    match = _VERSION_RE.search(name)
    if not match:
        raise ValueError(f"{name}: cannot parse the version out of the filename")
    return [match.group(1)]


def included(name: str) -> bool:
    """Whether a report is pre-v0.19 (including the `old` reports) and therefore
    converted instead of exported directly."""
    if not _VERSION_RE.search(name):
        return True  # an `old` report carries no version
    match = _VERSION_RE.search(name)
    major, minor, _ = (int(part) for part in match.group(1).split("."))
    return (major, minor) <= (0, 19)


def _native_status(result: str, name: str, label: str) -> tuple[str, str | None]:
    """(native status, delivery classification) of a result cell. The status is the
    word before the `/` in the first backtick; without a backtick only the
    cancellation wording is accepted, anything else is an error."""
    if "取消" in result and "未完成" in result:
        return "cancelled", None
    if m := _RESULT_WITH_CLASS.search(result):
        status, classification = m.group(1), m.group(2).strip()
    elif m := _RESULT_PLAIN.search(result):
        status, classification = m.group(1), None
    else:
        raise ValueError(f"{name}: row '{label}': cannot parse the result cell '{result}'")
    if classification is not None and classification not in DELIVERY_CLASSES:
        raise ValueError(f"{name}: row '{label}': unknown delivery classification '{classification}' in '{result}'")
    return status, classification


def _verify(status: str, result: str) -> str:
    if status == "success":
        return "success"
    if status == "verify_failed":
        return "verify_failed"
    if status == "gave_up":
        return "tool_limit" if ("工具上限" in result or "限額" in result) else "other"
    if status == "cancelled":
        return "cancelled"
    return "other"


def _secs(cell: str) -> int | None:
    """Total seconds of a 耗時 cell; a cell with `≥` or no duration is uncounted."""
    if "≥" in cell:
        return None
    total = 0
    for minutes, seconds in _DURATION.findall(cell):
        total += int(minutes or 0) * 60 + int(seconds)
    return total if total else None


def _turns(cell: str) -> int | None:
    """The integer before the slash; `—` there means unrecorded."""
    match = re.search(r"\d+", cell.partition("/")[0])
    return int(match.group(0)) if match else None


def _tool_calls(cell: str) -> int | None:
    """The first integer after the slash; a bound such as `≤20` is not a count."""
    match = re.match(r"[\s`約]*(\d+)", cell.partition("/")[2])
    return int(match.group(1)) if match else None


def _count_k(cell: str) -> int | None:
    """The leading `N` or `Nk` of a cell; a cell with `≥` or starting with `—`
    is uncounted, whatever numbers its remarks carry."""
    if "≥" in cell:
        return None
    match = re.match(r"[\s`約]*(\d+(?:\.\d+)?)(k?)", cell)
    if not match:
        return None
    return round(float(match.group(1)) * (1000 if match.group(2) else 1))


def _lines(cell: str) -> int | None:
    match = _PLUS_MINUS.search(cell)
    return int(match.group(1).replace(",", "")) + int(match.group(2).replace(",", "")) if match else None


def task_size(lines: int | None, files: int | None) -> str:
    """delegate_task's size definition. A row without a line count (or with none
    changed), or a short one whose file count is unknown, stays unspecified."""
    if not lines:
        return "unspecified"
    if lines > 400 or (files or 0) >= 7:
        return "large"
    if lines > 100:
        return "medium"
    if files is None:
        return "unspecified"
    return "small" if files <= 2 else "medium"


def _median(values: list[int | None]) -> int | None:
    present = [value for value in values if value is not None]
    return statistics.median_low(present) if present else None


def _group_row(cells: list[str], name: str) -> dict | None:
    """One converted task row, or None for a `needs_input` row (skipped)."""
    label = cells[0].strip().strip("*").strip()
    if len(cells) < 5:
        raise ValueError(f"{name}: row '{label}' needs at least 5 cells, got {len(cells)}: '{cells}'")
    task_type, result = cells[1].strip().strip("`").strip(), cells[3]
    status, classification = _native_status(result, name, label)
    if status == "needs_input":
        return None
    return {
        "task_type": TASK_TYPES.get(task_type, "unspecified"),
        "verify": _verify(status, result),
        "delivery": DELIVERY_CLASSES.get(classification or "", "unconfirmed"),
        "secs": _secs(cells[4]),
        "turns": _turns(cells[5]) if len(cells) > 5 else None,
        "tool_calls": _tool_calls(cells[5]) if len(cells) > 5 else None,
        "peak_context": _count_k(cells[6]) if len(cells) > 6 else None,
        "completion_tokens": _count_k(cells[7]) if len(cells) > 7 else None,
        "lines": _lines(cells[9]) if len(cells) > 9 else None,
    }


def _group_key(group: dict) -> tuple:
    return (
        group["server"], group["gpu"], group["vram_gb"], group["ram_gb"], group["model"],
        group["reasoning"], group["context_window"], group["task_type"], group["size"], group["language"],
    )


def convert_report(text: str, name: str, file_counts: dict[str, int] | None = None) -> dict:
    header = _header(text, name)
    versions = _filename_version(name)
    lines = text.split("\n")
    try:
        header_i = _find_table(lines, lambda c: c[:2] == ["任務", "任務類型"])
    except ValueError:
        raise ValueError(f"{name}: no task table found") from None
    unused = dict(file_counts or {})
    records = []
    for cells in _rows_after_table(lines, header_i):
        label = cells[0].strip().strip("*").strip()
        if label.startswith(("合計", "總計")):
            break
        if not _LABEL_RE.fullmatch(label):
            raise ValueError(f"{name}: unrecognized task row label '{cells[0]}'")
        record = _group_row(cells, name)
        if record is not None:
            record["size"] = task_size(record["lines"], unused.pop(label, None))
            records.append(record)
    if not records:
        raise ValueError(f"{name}: the task table has no rows")
    summary = _field_summary_counts(text, name)
    if "委派任務數" in summary and summary["委派任務數"] != len(records):
        raise ValueError(f"{name}: the summary counts {summary['委派任務數']} tasks, not {len(records)}")
    if unused:
        raise ValueError(f"{name}: {FILE_COUNTS} names rows that are not in the report: {', '.join(unused)}")
    grouped: dict[tuple[str, str], list[dict]] = {}
    for record in records:
        grouped.setdefault((record["task_type"], record["size"]), []).append(record)
    groups = []
    for (task_type, size), rows in grouped.items():
        tasks = len(rows)
        verify: dict[str, int] = {}
        for record in rows:
            verify[record["verify"]] = verify.get(record["verify"], 0) + 1
        delivery = {key: 0 for key in ("independent", "assisted", "partial", "failed", "unconfirmed")}
        for record in rows:
            delivery[record["delivery"]] += 1
        groups.append({
            **header,
            "task_type": task_type,
            "size": size,
            "language": None,
            "handdown_versions": versions,
            "tasks": tasks,
            "continued": 0,
            "verify": dict(sorted(verify.items())),
            "delivery": delivery,
            "shortfall_cause": {"unclear_task": 0, "model_limit": 0, "task_too_large": 0,
                                "verify_or_env": 0, "other": 0, "unreported": tasks},
            "delegate_again": {"yes": 0, "split": 0, "no": 0, "unreported": tasks},
            "median": {
                "secs": _median([r["secs"] for r in rows]),
                "turns": _median([r["turns"] for r in rows]),
                "tool_calls": _median([r["tool_calls"] for r in rows]),
                "max_tool_calls": None,
                "peak_context": _median([r["peak_context"] for r in rows]),
                "completion_tokens": _median([r["completion_tokens"] for r in rows]),
                "files": None,
                "lines": _median([r["lines"] for r in rows]),
            },
        })
    return {
        "format": 2,
        "note": NOTE,
        "groups": sorted(groups, key=_group_key),
        "source": "field_report",
        "report": f"{FIELD_DIR}/{name}",
    }


def _discover(root: Path) -> list[str]:
    names = sorted(path.name for path in (root / FIELD_DIR).glob("????-??-??-*.md") if included(path.name))
    if not names:
        raise ValueError(f"{root / FIELD_DIR}: no field reports found")
    return names


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="convert the field reports into model database submissions")
    parser.add_argument("--check", action="store_true", help="fail on drift from the files on disk")
    args = parser.parse_args(argv[1:])
    root = REPO_ROOT
    out_dir = root / SUBMISSION_DIR
    try:
        rendered = {}
        file_counts = json.loads((root / FILE_COUNTS).read_text(encoding="utf-8"))
        names = _discover(root)
        if unknown := set(file_counts) - {Path(name).stem for name in names}:
            raise ValueError(f"{FILE_COUNTS}: no such converted report: {', '.join(sorted(unknown))}")
        for name in names:
            stem = Path(name).stem
            rendered[f"{stem}.json"] = dump(
                convert_report((root / FIELD_DIR / name).read_text(encoding="utf-8"), name,
                               file_counts.get(stem)))
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    if args.check:
        for filename, expected in sorted(rendered.items()):
            try:
                actual = (out_dir / filename).read_text(encoding="utf-8")
            except FileNotFoundError:
                print(f"error: {out_dir / filename} is missing; run scripts/convert_field_reports.py", file=sys.stderr)
                return 1
            if actual != expected:
                print(f"error: {out_dir / filename} is out of date; run scripts/convert_field_reports.py", file=sys.stderr)
                return 1
        try:
            on_disk = {path.name for path in out_dir.glob("*.json")}
        except OSError:
            on_disk = set()
        for stray in sorted(on_disk - rendered.keys()):
            path = out_dir / stray
            try:
                data = path.read_text(encoding="utf-8")
                if json.loads(data).get("source") == "field_report":
                    print(f"error: {path} is a stray field report submission; run scripts/convert_field_reports.py",
                          file=sys.stderr)
                    return 1
            except (OSError, ValueError):
                continue
        return 0
    out_dir.mkdir(parents=True, exist_ok=True)
    for filename, text in sorted(rendered.items()):
        path = out_dir / filename
        with path.open("w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        print(f"wrote {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
