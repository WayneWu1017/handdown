#!/usr/bin/env python3
"""Export the benchmark reports under docs/reports to machine-readable JSON.

usage: export_benchmarks.py [--check] [--output-dir DIR]

Writes pretty JSON (UTF-8, LF, no BOM) to docs/benchmarks/data/
{field-tests,ab-experiments,three-way-experiments}.json. `--check` compares
with the files on disk and exits non-zero on drift or missing files.
`--output-dir` overrides the output directory (used by the tests, which never
touch the repository). AB reports are discovered from their filenames; their
IDs, versions, titles and summaries come from the reports and READMEs.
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
AB_EN_DIR = "docs/reports/en/ab-experiment"
AB_README = f"{AB_DIR}/README.md"
AB_EN_README = f"{AB_EN_DIR}/README.md"

# Historical names whose IDs are part of the public data schema or refer to a
# reused baseline. New reports use the filename slug as their ID instead.
AB_IDS = {
    "2026-12-15-delegation-vs-cloud-only.md": "initial",
    "2026-12-15-rerun-v0.11.1.md": "rerun",
    "2026-12-18-rerun-adjacent-ab.md": "paired",
    "2026-12-18-pilot-private-projects.md": "pilot",
    "2026-12-23-cloud-vs-muse-vs-qwen4.md": "two-models",
    "2026-12-23-mistral-5-nano.md": "mistral",
}
AB_BASELINES = {
    "2026-12-15-rerun-v0.11.1.md": "initial",
    # A later model run on the multi-arm tasks, against that report's cloud-only runs.
    "2026-12-23-mistral-5-nano.md": "two-models",
}
INITIAL_NOTE = (
    "The appendix omits four T8 rows. Both totals use the published group figures."
)

# These 12 batches lack delivery classification. The field review
# (docs/benchmarks/real-world.md, the rows marked †) reconstructed their
# deliveries after the fact. The review only publishes a total delivery count
# for them (no independent/assisted split), so their evidence stays
# "retrospective" and their deliveries are counted without a split.
RETROSPECTIVE_NATIVE_PASSES = {
    "2026-12-02-v0.1.0-rust-tauri-svelte.md": (4, 7),
    "2026-12-03-old-nextjs-typescript.md": (3, 7),
    "2026-12-03-old-python-flutter-go.md": (1, 3),
    "2026-12-03-v0.1.0-rust-tauri-svelte.md": (3, 3),
    "2026-12-04-v0.1.0-rust-tauri-windows-service.md": (11, 11),
    "2026-12-07-v0.2.0-vue-typescript.md": (3, 3),
    "2026-12-09-v0.3.0-rust-tauri-vanilla.md": (13, 14),
    "2026-12-09-v0.4.0-rust-tauri-svelte.md": (5, 6),
    "2026-12-10-v0.4.0-rust-tauri-vanilla.md": (13, 20),
    "2026-12-11-v0.5.1-rust-tauri-svelte.md": (4, 5),
    "2026-12-12-v0.6.0-rust-tokio-mcp.md": (5, 10),
    "2026-12-13-v0.7.0-rust-tokio-mcp.md": (1, 5),
}
RETROSPECTIVE_DELIVERIES = set(RETROSPECTIVE_NATIVE_PASSES)

# Delivery classes recorded per task row as `原生狀態 / 交付分類`, in report order.
DELIVERY_CLASSES = ("獨立成功", "協作成功", "部分完成", "完全失敗")
NATIVE_STATUSES = {"success", "verify_failed", "gave_up", "running", "needs_input", "cancelled", "timed_out", "error"}
_TASK_ROW = re.compile(r"(?:Task|任務)\s+(\d+[a-z]?)")
_RESULT_WITH_CLASS = re.compile(r"`([a-z_]+)\s*/\s*([^`/]+?)\s*`")
_RESULT_PLAIN = re.compile(r"`([a-z_]+)`")
_REPORT_NAME = re.compile(r"(\d{4}-\d{2}-\d{2})-(.+)\.md")
_VERSION = re.compile(r"\d+\.\d+\.\d+(?:\+[0-9a-f]+)?")
_MODEL_CODE = re.compile(r"[a-z][a-z0-9]*(?:-[a-z0-9]+)+")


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
    ratio_header = _cells(lines[header])[5]
    uses_delivery_col = ratio_header == "協作通過率"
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
        pass_m = re.fullmatch(r"`?(\d+)\s*/\s*(\d+)`?†?", pass_cell)
        if not pass_m or not 0 <= int(pass_m[1]) <= int(pass_m[2]) or int(pass_m[2]) == 0:
            raise ValueError(f"cannot parse the pass rate cell '{pass_cell}'")
        col_num, tasks = int(pass_m.group(1)), int(pass_m.group(2))
        if name in RETROSPECTIVE_DELIVERIES:
            # The review reconstructed these deliveries after the fact and
            # could not reliably split them by how the code reached delivery.
            hist_passed, hist_tasks = RETROSPECTIVE_NATIVE_PASSES[name]
            if tasks != hist_tasks:
                raise ValueError(f"{source}: retrospective task count {tasks} != {hist_tasks}")
            if uses_delivery_col:
                if col_num != tasks:
                    raise ValueError(f"{source}: retrospective delivery {col_num} != {tasks}")
                passed = hist_passed
            else:
                passed = col_num
            delivery = {"delivered": tasks, "assisted": None,
                        "without_pass": tasks - passed, "evidence": "retrospective"}
        else:
            derived = classify_delivery((root / source).read_text(encoding="utf-8"), source, tasks)
            if uses_delivery_col:
                if derived["delivered"] != col_num:
                    raise ValueError(
                        f"{source}: the task rows show {derived['delivered']} deliveries but the batch table says {col_num}"
                    )
                passed = derived["passed"]
            else:
                if derived["passed"] != col_num:
                    raise ValueError(
                        f"{source}: the task rows show {derived['passed']} passes but the batch table says {col_num}"
                    )
                passed = col_num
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


def parse_ab_appendix(text: str, source: str, arms: tuple | None = None) -> list[dict]:
    """Appendix rows (task, arm, [attempt,] weighted tokens, seconds) in source
    order. The appendix is the table whose header has a 組 column. With no arm
    allow-list, A, B and dynamically named A-* arms are accepted."""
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
        valid_arm = re.fullmatch(r"(?:A|B|A-[A-Z0-9]+)", arm)
        if not re.fullmatch(r"[TW]\d+", task) or not valid_arm or (arms is not None and arm not in arms):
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


def _plain_markdown(text: str) -> str:
    """Render the small amount of inline Markdown used in README cells as text."""
    text = re.sub(r"\[([^]]+)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"\*\*([^*]+)\*\*", r"\1", text)
    return text.replace("`", "").strip()


def _report_parts(name: str) -> tuple[str, str]:
    match = _REPORT_NAME.fullmatch(name)
    if not match:
        raise ValueError(f"expected a dated AB report filename: {name}")
    return match.group(1), match.group(2)


def discover_ab_reports(root: Path | None = None) -> list[Path]:
    """Dated AB reports in chronological filename order."""
    root = root or REPO_ROOT
    reports = [path for path in (root / AB_DIR).glob("????-??-??-*.md")]
    for path in reports:
        _report_parts(path.name)
    return sorted(reports, key=lambda path: path.name)


def parse_ab_version(text: str, source: str) -> str:
    """Read the handdown version, including locally built commit suffixes."""
    bullet = re.search(
        r"(?m)^\s*- \*\*(?:handdown 版本|handdown version|日期與版本|Date and version)\*\*\s*[:：]?\s*(.+)$",
        text,
        re.IGNORECASE,
    )
    if not bullet:
        raise ValueError(f"{source}: no handdown version bullet")
    value = bullet.group(1)
    version = _VERSION.search(value)
    if not version:
        raise ValueError(f"{source}: cannot parse the handdown version")
    result = version.group(0)
    commit = re.search(r"handdown\s+\d+\.\d+\.\d+\s+\(([0-9a-f]{7,40})\)", value, re.IGNORECASE)
    local_build = re.search(r"尚未合併|not[- ]yet[- ]merged|built locally|本機合併後建置", value, re.IGNORECASE)
    if commit and local_build and "+" not in result:
        result += "+" + commit.group(1)[:7]
    return result


def _report_h1(text: str, fallback: str) -> str:
    for line in text.splitlines():
        if line.startswith("# "):
            title = _plain_markdown(line[2:])
            # The H1 often includes the scale after a vertical bar or dash.
            return re.split(r"\s*[｜|]\s*", title, maxsplit=1)[0].strip() or fallback
    return fallback


def parse_ab_readmes(zh_text: str, en_text: str, reports: list[Path], root: Path | None = None) -> dict[str, dict]:
    """Bilingual titles and findings, indexed by report filename.

    Rows are matched by their report link rather than row position. Missing or
    unlinked reports fall back to the report H1/slug and an empty summary.
    """
    root = root or REPO_ROOT
    entries_by_language = {}
    for language, text in (("zh-tw", zh_text), ("en", en_text)):
        entries = {}
        for line in text.splitlines():
            if not line.strip().startswith("|"):
                continue
            cells = _cells(line)
            if len(cells) < 5:
                continue
            for cell in cells:
                matched = False
                for label, target in re.findall(r"\[([^]]+)\]\(([^)]+)\)", cell):
                    name = Path(target.split("#", 1)[0].split("?", 1)[0]).name
                    if not _REPORT_NAME.fullmatch(name):
                        continue
                    title = _plain_markdown(label)
                    title = re.sub(rf"^{re.escape(name[:10])}(?:\s*·\s*)?", "", title).strip()
                    if title and title[0].isascii() and title[0].islower():
                        title = title[0].upper() + title[1:]
                    entries[name] = (_plain_markdown(cells[-1]), title)
                    matched = True
                    break
                if matched:
                    break
        entries_by_language[language] = entries
    result = {}
    for path in reports:
        name = path.name
        slug = _report_parts(name)[1]
        localized = {}
        for language in ("en", "zh-tw"):
            summary, title = entries_by_language[language].get(name, ("", ""))
            if not title:
                report_dir = AB_EN_DIR if language == "en" else AB_DIR
                report_path = root / report_dir / name
                if not report_path.is_file():
                    report_path = root / AB_DIR / name
                report_text = report_path.read_text(encoding="utf-8")
                title = _report_h1(report_text, slug.replace("-", " "))
            localized[language] = {"title": title, "summary": summary}
        result[name] = {
            "date": name[:10],
            "title": {lang: localized[lang]["title"] for lang in ("en", "zh-tw")},
            "summary": {lang: localized[lang]["summary"] for lang in ("en", "zh-tw")},
        }
    return result


def _model_codes(value: str) -> list[str]:
    """Extract handdown profile IDs, excluding display names in parentheses."""
    codes = [code for code in re.findall(r"`([^`]+)`", value) if _MODEL_CODE.fullmatch(code)]
    if codes:
        return codes
    value = re.sub(r"\([^)]*\)", "", value)
    return _MODEL_CODE.findall(value)


def _report_models(text: str, source: str, appendix_arms: tuple[str, ...]) -> dict[str, str]:
    """Resolve delegated arm codes from the report's model metadata and totals."""
    model_match = re.search(r"\*\*(?:地端模型|Local models?)\*\*\s*[:：]\s*(.*)", text, re.IGNORECASE)
    metadata_codes = _model_codes(model_match.group(1)) if model_match else []
    lines = text.splitlines()
    totals = {}
    for i, line in enumerate(lines):
        if not re.match(r"###\s+3\.1\s+", line):
            continue
        header = i + 1
        while header < len(lines) and not lines[header].strip().startswith("|"):
            header += 1
        if header >= len(lines):
            continue
        for cells in _rows_after_table(lines, header):
            arm = cells[0].split()[0] if cells else ""
            if re.fullmatch(r"(?:B|A-[A-Z0-9]+)", arm):
                totals[arm] = " | ".join(cells)
            elif totals:
                break
        break
    # A follow-up report may repeat the baseline's arms in its totals for comparison.
    arms = tuple(arm for arm in totals if arm != "B" and arm in appendix_arms) or tuple(
        arm for arm in appendix_arms if arm != "B"
    )
    if not arms:
        raise ValueError(f"{source}: no delegated arms")
    models = {}
    unused = list(metadata_codes)
    # A totals row can carry the profile ID itself. Otherwise pair metadata
    # codes by model label, falling back to their documented order.
    for arm in arms:
        row_codes = _model_codes(totals.get(arm, ""))
        if row_codes:
            code = row_codes[0]
            models[arm] = code
            if code in unused:
                unused.remove(code)
    for arm in arms:
        if arm in models:
            continue
        label = totals.get(arm, "").lower()
        match = next((code for code in unused if code.split("-")[0].lower() in label), None)
        if match is None and len(unused) == len(arms) - len(models):
            match = unused[0]
        if match is None:
            raise ValueError(f"{source}: cannot match local model code to arm {arm}")
        models[arm] = match
        unused.remove(match)
    if set(models) != set(appendix_arms) - {"B"} or len(set(models.values())) != len(models):
        raise ValueError(f"{source}: delegated arms and model codes do not match")
    return {arm: models[arm] for arm in appendix_arms if arm != "B"}


def _load_ab_reports(root: Path | None = None) -> list[dict]:
    """Parse every discovered report and attach its README metadata."""
    root = root or REPO_ROOT
    reports = discover_ab_reports(root)
    zh_readme = (root / AB_README).read_text(encoding="utf-8")
    en_readme = (root / AB_EN_README).read_text(encoding="utf-8")
    descriptions = parse_ab_readmes(zh_readme, en_readme, reports, root)
    loaded = []
    for path in reports:
        name = path.name
        source = f"{AB_DIR}/{name}"
        text = path.read_text(encoding="utf-8")
        exp_id = AB_IDS.get(name, _report_parts(name)[1])
        description = descriptions[name]
        loaded.append({
            "source": source,
            "name": name,
            "id": exp_id,
            "baseline_id": AB_BASELINES.get(name),
            "version": parse_ab_version(text, source),
            "text": text,
            "rows": parse_ab_appendix(text, source),
            **description,
        })
    return loaded


def build_ab_experiments(root: Path | None = None) -> dict:
    root = root or REPO_ROOT
    experiments = []
    baselines = {}
    baseline_seconds = {}
    for report in _load_ab_reports(root):
        source, exp_id = report["source"], report["id"]
        text, baseline_id = report["text"], report["baseline_id"]
        rows = report["rows"]
        arms = {row["arm"] for row in rows}
        is_pair = arms == {"A", "B"} or (arms == {"A"} and baseline_id)
        delegated_arms = arms - {"B"}
        is_multi = ("B" in arms and len(delegated_arms) >= 2 or "B" not in arms and baseline_id) and all(
            re.fullmatch(r"A-[A-Z0-9]+", arm) for arm in delegated_arms
        )
        if not is_pair and not is_multi:
            raise ValueError(f"{source}: expected a two-arm or multi-arm report, got {sorted(arms)}")
        if is_multi:
            continue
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
            # publishes instead of the sums of the listed rows.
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
            "version": report["version"],
            **{key: report[key] for key in ("date", "title", "summary")},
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


def build_three_way_experiments(root: Path | None = None) -> dict:
    root = root or REPO_ROOT
    experiments = []
    for report in _load_ab_reports(root):
        source = report["source"]
        rows = report["rows"]
        arms = tuple(dict.fromkeys(row["arm"] for row in rows))
        baseline_id = report["baseline_id"]
        is_pair = set(arms) == {"A", "B"} or (set(arms) == {"A"} and baseline_id)
        if is_pair:
            continue
        delegated_arms = set(arms) - {"B"}
        if baseline_id:
            experiments.append(_follow_up(report, experiments))
            continue
        if "B" not in arms or len(delegated_arms) < 2 or not all(
            re.fullmatch(r"A-[A-Z0-9]+", arm) for arm in delegated_arms
        ):
            raise ValueError(f"{source}: multi-arm report needs B and at least two A-* arms")
        models = _report_models(report["text"], source, arms)
        delegated_arms = tuple(models)
        if set(delegated_arms) != set(arms) - {"B"}:
            raise ValueError(f"{source}: totals arms do not match appendix arms")
        attempts = {arm: {(r["task"], r["attempt"]) for r in rows if r["arm"] == arm}
                    for arm in ("B", *delegated_arms)}
        for arm in delegated_arms:
            if attempts[arm] != attempts["B"]:
                raise ValueError(f"{source}: unmatched attempts for {arm}: {sorted(attempts[arm] ^ attempts['B'])}")
        cloud, cloud_s = _arm_sum(rows, "B"), _arm_seconds(rows, "B")
        delegated = [
            {
                "arm": arm,
                "model": models[arm],
                "delegated_tokens": _arm_sum(rows, arm),
                "savings_pct": round((cloud - _arm_sum(rows, arm)) / cloud * 100, 1),
                "delegated_seconds": _arm_seconds(rows, arm),
            }
            for arm in delegated_arms
        ]
        experiments.append({
            "source": source,
            "id": report["id"],
            "version": report["version"],
            **{key: report[key] for key in ("date", "title", "summary")},
            "cloud_tokens": cloud,
            "cloud_seconds": cloud_s,
            "delegated": delegated,
            "runs": rows,
        })
    return {"experiments": experiments}


def _follow_up(report: dict, earlier: list[dict]) -> dict:
    """A report of new delegated arms only, compared with the cloud-only runs of an earlier multi-arm report."""
    source, rows = report["source"], report["rows"]
    base = next((e for e in earlier if e["id"] == report["baseline_id"]), None)
    if base is None:
        raise ValueError(f"{source}: no multi-arm baseline {report['baseline_id']}")
    arms = tuple(dict.fromkeys(row["arm"] for row in rows))
    if not all(re.fullmatch(r"A-[A-Z0-9]+", arm) for arm in arms):
        raise ValueError(f"{source}: a reused baseline takes only new A-* arms, got {sorted(arms)}")
    cloud_attempts = {(r["task"], r["attempt"]) for r in base["runs"] if r["arm"] == "B"}
    for arm in arms:
        attempts = {(r["task"], r["attempt"]) for r in rows if r["arm"] == arm}
        if attempts != cloud_attempts:
            raise ValueError(f"{source}: unmatched attempts for {arm}: {sorted(attempts ^ cloud_attempts)}")
    models = _report_models(report["text"], source, arms)
    cloud, cloud_s = base["cloud_tokens"], base["cloud_seconds"]
    return {
        "source": source,
        "id": report["id"],
        "version": report["version"],
        **{key: report[key] for key in ("date", "title", "summary")},
        "baseline_id": report["baseline_id"],
        "cloud_tokens": cloud,
        "cloud_seconds": cloud_s,
        "delegated": [
            {
                "arm": arm,
                "model": models[arm],
                "delegated_tokens": _arm_sum(rows, arm),
                "savings_pct": round((cloud - _arm_sum(rows, arm)) / cloud * 100, 1),
                "delegated_seconds": _arm_seconds(rows, arm),
            }
            for arm in models
        ],
        "runs": rows,
    }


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
