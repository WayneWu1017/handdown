#!/usr/bin/env python3
"""Aggregate the model database submissions under data/models/submissions into
data/models/database.json.

usage: aggregate_models.py [--check | --validate]

Each submission is a `stats --export` format 2 JSON (plus the optional top-level
`source` and `report` keys of a converted field report). Groups of export
submissions (`source` absent) whose `handdown_versions` is empty or carries any
version below 0.20.0 are skipped and counted; converted field reports are kept
whatever their versions are. Model codes are replaced through
data/models/aliases.json; unknown names are kept as they are. `--check`
compares the rendered database with data/models/database.json on disk and fails
on drift or a missing file. `--validate` only loads and aggregates every
submission (exit 0 or 1), writes nothing and never reads database.json; a file
whose name does not start with `YYYY-MM-DD-` is a contributed `stats --export`
file and may not carry `source` or `report`.
"""
import argparse
import json
import re
import sys
from pathlib import Path

from export_benchmarks import REPO_ROOT

SUBMISSION_DIR = Path("data/models/submissions")
ALIASES_PATH = Path("data/models/aliases.json")
DATABASE_PATH = Path("data/models/database.json")

# The top-level keys of a submission. `source` marks a converted field report.
TOP_LEVEL_KEYS = {"format", "note", "groups", "source", "report"}

# Group, verify and median keys mirror src/stats/export.rs. `verify` carries
# `success` and `unverified` plus the failure kinds of src/stats/failure.rs
# (minus `cancelled`, which is counted separately).
GROUP_KEYS = {
    "server": str,
    "gpu": str | None,
    "vram_gb": int | None,
    "ram_gb": int | None,
    "model": str,
    "reasoning": str | None,
    "context_window": int | None,
    "task_type": str,
    "size": str,
    "language": str | None,
    "handdown_versions": list,
    "tasks": int,
    "continued": int,
    "verify": dict,
    "delivery": dict,
    "shortfall_cause": dict,
    "delegate_again": dict,
    "median": dict,
}
VERIFY_KEYS = {"success", "unverified"} | {
    "verify_failed", "verify_timeout", "verify_command_not_found", "tool_limit", "time_limit",
    "repeated_call", "context_full", "model_server", "cancelled", "other",
}
DELIVERY_KEYS = ("independent", "assisted", "partial", "failed", "unconfirmed")
SHORTFALL_KEYS = ("unclear_task", "model_limit", "task_too_large", "verify_or_env", "other", "unreported")
DELEGATE_KEYS = ("yes", "split", "no", "unreported")
COUNT_KEYS = {
    "delivery": DELIVERY_KEYS,
    "shortfall_cause": SHORTFALL_KEYS,
    "delegate_again": DELEGATE_KEYS,
}
MEDIAN_KEYS = ("secs", "turns", "tool_calls", "max_tool_calls", "peak_context",
               "completion_tokens", "files", "lines")

# A converted field report is named after its report; any other file is a contributed
# export and may not claim to be one (its pre-v0.20 groups would then be kept).
REPORT_NAME = re.compile(r"^\d{4}-\d{2}-\d{2}-")

# `results` is keyed by (gpu, vram_gb, model, task_type, size); `setups` additionally
# by (ram_gb, server, reasoning, context_window). Nulls sort first.


def _sort_key(value):
    return (0, "") if value is None else (1, value)


def _version_tuple(version: str) -> tuple | None:
    parts = version.partition("+")[0].split(".")
    if len(parts) == 3 and all(p.isdigit() for p in parts):
        return tuple(int(p) for p in parts)
    return None


def _is_old(versions: list) -> bool:
    """Whether a group is from before v0.20.0 (an empty version list counts)."""
    if not versions:
        return True
    for version in versions:
        parsed = _version_tuple(version)
        if parsed is None or parsed < (0, 20, 0):
            return True
    return False


def _reject(name: str, where: str, message: str):
    raise ValueError(f"{name}: {where}: {message}")


def _check_keys(name: str, where: str, value: dict, allowed) -> None:
    if not isinstance(value, dict):
        _reject(name, where, f"expected an object, got {type(value).__name__}")
    unknown = sorted(set(value) - set(allowed))
    if unknown:
        _reject(name, where, f"unknown key(s) {', '.join(repr(k) for k in unknown)}")


def _check_count_map(name: str, where: str, value, keys) -> None:
    _check_keys(name, where, value, keys)
    for key in value:
        item = value[key]
        if isinstance(item, bool) or not isinstance(item, int) or item < 0:
            _reject(name, where, f"'{key}' must be a non-negative integer, got {item!r}")


def _check_group(name: str, group, i: int) -> None:
    where = f"groups[{i}]"
    _check_keys(name, where, group, GROUP_KEYS)
    for key, expected in GROUP_KEYS.items():
        if key not in group:
            _reject(name, where, f"missing key '{key}'")
            continue
        value = group[key]
        if expected == int | None:
            ok = value is None or (isinstance(value, int) and not isinstance(value, bool) and value >= 0)
        elif expected is list:
            ok = isinstance(value, list) and all(isinstance(v, str) for v in value)
            if ok:
                for version in value:
                    if _version_tuple(version) is None:
                        _reject(name, where, f"'handdown_versions' has the unparseable version '{version}'")
        else:
            ok = isinstance(value, expected) and not isinstance(value, bool)
        if not ok:
            _reject(name, where, f"'{key}' must be {expected}, got {value!r}")
    # `export` writes every key of these maps and of `median`; only `verify` omits zeros.
    for key, keys in (*COUNT_KEYS.items(), ("median", MEDIAN_KEYS)):
        missing = [k for k in keys if k not in group[key]]
        if missing:
            _reject(name, f"{where}.{key}", f"missing key(s) {', '.join(map(repr, missing))}")
    for key, keys in COUNT_KEYS.items():
        _check_count_map(name, f"{where}.{key}", group[key], keys)
    _check_count_map(name, f"{where}.verify", group["verify"], VERIFY_KEYS)
    median = group["median"]
    _check_keys(name, f"{where}.median", median, MEDIAN_KEYS)
    for key, value in median.items():
        if value is not None and (isinstance(value, bool) or not isinstance(value, int) or value < 0):
            _reject(name, where, f"'median.{key}' must be null or a non-negative integer, got {value!r}")


def load(path: Path) -> dict:
    """Read and validate one submission file. Raises ValueError naming the file."""
    name = Path(path).name
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except OSError as e:
        raise ValueError(f"{name}: cannot read: {e}") from None
    except ValueError as e:
        raise ValueError(f"{name}: not valid JSON: {e}") from None
    _check_keys(name, "submission", data, TOP_LEVEL_KEYS)
    if data.get("format") != 2:
        _reject(name, "format", f"must be 2, got {data.get('format')!r}")
    if not isinstance(data.get("note", ""), str):
        _reject(name, "note", f"must be a string, got {data['note']!r}")
    contributed = not REPORT_NAME.match(name)
    for key in ("source", "report"):
        if key not in data:
            continue
        if not isinstance(data[key], str):
            _reject(name, key, f"must be a string, got {data[key]!r}")
        if contributed:
            _reject(name, key, "belongs to a converted field report only (named YYYY-MM-DD-<name>.json)")
    groups = data.get("groups")
    if not isinstance(groups, list):
        _reject(name, "groups", f"must be a list, got {type(groups).__name__}")
    for i, group in enumerate(groups):
        _check_group(name, group, i)
    return data


def aggregate(submissions: list[dict], aliases: dict[str, str]) -> tuple[dict, int]:
    """Merge the submissions into the database and count the skipped groups.

    A submission without `source` is an export submission; its groups with an
    empty or pre-v0.20.0 `handdown_versions` are skipped. Model codes are
    replaced through `aliases`; unknown names are kept as they are.
    """
    results: dict[tuple, dict] = {}
    setups: dict[tuple, dict] = {}
    skipped = 0
    # One submission file counts once per cell, however many of its groups fall there.
    seen: set[tuple] = set()
    for index, submission in enumerate(submissions):
        field_report = "source" in submission
        for group in submission["groups"]:
            if not field_report and _is_old(group["handdown_versions"]):
                skipped += 1
                continue
            model = aliases.get(group["model"], group["model"])
            cancelled = group["verify"].get("cancelled", 0)
            tasks = group["tasks"] - cancelled
            result_key = (group["gpu"], group["vram_gb"], model, group["task_type"], group["size"])
            row = results.setdefault(result_key, {
                "gpu": group["gpu"], "vram_gb": group["vram_gb"], "model": model,
                "task_type": group["task_type"], "size": group["size"],
                "submissions": 0, "tasks": 0, "cancelled": 0,
                "verify": {"success": 0, "unverified": 0, "failed": 0},
                "delivery": {k: 0 for k in DELIVERY_KEYS},
                "delegate_again": {k: 0 for k in DELEGATE_KEYS},
            })
            if (index, "result", result_key) not in seen:
                seen.add((index, "result", result_key))
                row["submissions"] += 1
            row["tasks"] += tasks
            row["cancelled"] += cancelled
            for key, count in group["verify"].items():
                if key == "cancelled":
                    continue
                bucket = "success" if key == "success" else "unverified" if key == "unverified" else "failed"
                row["verify"][bucket] += count
            for key in DELIVERY_KEYS:
                row["delivery"][key] += group["delivery"][key]
            for key in DELEGATE_KEYS:
                row["delegate_again"][key] += group["delegate_again"][key]
            setup_key = (group["gpu"], group["vram_gb"], group["ram_gb"], group["server"], model,
                         group["reasoning"], group["context_window"])
            setup = setups.setdefault(setup_key, {
                "gpu": group["gpu"], "vram_gb": group["vram_gb"], "ram_gb": group["ram_gb"],
                "server": group["server"], "model": model, "reasoning": group["reasoning"],
                "context_window": group["context_window"],
                "submissions": 0, "tasks": 0, "secs": {"min": None, "max": None},
            })
            if (index, "setup", setup_key) not in seen:
                seen.add((index, "setup", setup_key))
                setup["submissions"] += 1
            setup["tasks"] += tasks
            secs = group["median"]["secs"]
            if secs is not None:
                bounds = setup["secs"]
                bounds["min"] = secs if bounds["min"] is None else min(bounds["min"], secs)
                bounds["max"] = secs if bounds["max"] is None else max(bounds["max"], secs)
    return {
        "format": 1,
        "results": [results[key] for key in sorted(results, key=lambda k: tuple(map(_sort_key, k)))],
        "setups": [setups[key] for key in sorted(setups, key=lambda k: tuple(map(_sort_key, k)))],
    }, skipped


def render(database: dict) -> str:
    """The text of database.json: one record per line, so a diff shows which record changed."""
    def compact(value):
        return json.dumps(value, ensure_ascii=False, separators=(",", ":"))

    lists = ",\n".join(
        f'"{key}":[\n' + ",\n".join(map(compact, database[key])) + "\n]" for key in ("results", "setups"))
    return f'{{"format":{database["format"]},\n{lists}\n}}\n'


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="aggregate the model database submissions")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--check", action="store_true", help="fail on drift from the file on disk")
    group.add_argument("--validate", action="store_true",
                       help="only load and aggregate every submission; write nothing, ignore database.json")
    args = parser.parse_args(argv[1:])
    root = REPO_ROOT
    try:
        aliases = json.loads((root / ALIASES_PATH).read_text(encoding="utf-8"))
        if not isinstance(aliases, dict) or not all(
                isinstance(k, str) and isinstance(v, str) for k, v in aliases.items()):
            raise ValueError("expected a flat object of alias -> name strings")
        paths = sorted((root / SUBMISSION_DIR).glob("*.json"))
        if not paths:
            raise ValueError(f"{root / SUBMISSION_DIR}: no submissions found")
        database, skipped = aggregate([load(path) for path in paths], aliases)
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    text = render(database)
    print(f"aggregated {len(paths)} submissions; skipped {skipped} groups")
    if args.validate:
        return 0
    if args.check:
        path = root / DATABASE_PATH
        try:
            actual = path.read_text(encoding="utf-8")
        except FileNotFoundError:
            print(f"error: {path} is missing; run scripts/aggregate_models.py", file=sys.stderr)
            return 1
        if actual != text:
            print(f"error: {path} is out of date; run scripts/aggregate_models.py", file=sys.stderr)
            return 1
        return 0
    path = root / DATABASE_PATH
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"wrote {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
