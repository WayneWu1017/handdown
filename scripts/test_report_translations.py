"""Structure and data-parity checks for the bilingual reports under docs/reports.

Every Chinese report (docs/reports/...) must have an English counterpart at the
identical relative path under docs/reports/en. The reports are read-only; only
the small inline fixtures below are synthesized."""
import re
import unittest
from pathlib import Path
from urllib.parse import unquote

REPO_ROOT = Path(__file__).resolve().parent.parent
REPORTS = REPO_ROOT / "docs" / "reports"
ENGLISH = REPORTS / "en"

LINK = re.compile(r"\]\(([^)\s]+)\)")
SEPARATOR = re.compile(r"^:?-{3,}:?$")
INTERNAL_MARKER = re.compile(r"heptabase-card-id|recorded-task-ids")
DATED = re.compile(r"\d{4}-\d{2}-\d{2}.*\.md")
FENCE = re.compile(r"^```[^\n]*\n(.*?)^```", re.S | re.M)
NUM = re.compile(r"[+-]?\d+(?:\.\d+)*%?")
STATUSES = ("success", "verify_failed", "gave_up", "cancelled", "running", "needs_input", "error")
DELIVERY = {
    "獨立成功": "independent success",
    "協作成功": "assisted success",
    "部分完成": "partially completed",
    "完全失敗": "failed",
}
TASK_ID = re.compile(r"[A-Za-z]{1,2}\d+")


def strip_inline(text: str) -> str:
    """Drop Markdown link destinations (keep the labels) and formatting marks."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", text)
    return text.replace("**", "").replace("`", "")


def cells_of(line: str) -> list[str]:
    return [cell.strip() for cell in strip_inline(line).strip().strip("|").split("|")]


def code_blocks(text: str) -> list[str]:
    return FENCE.findall(text)


def parse_tables(text: str) -> list[list[list[str]]]:
    """Each table is a list of rows; each row is a list of cell texts."""
    tables, current, in_code = [], [], False
    for line in text.splitlines():
        if line.startswith("```"):
            in_code = not in_code
            continue
        if not in_code and line.startswith("|") and line.rstrip().endswith("|"):
            current.append(line)
        else:
            if len(current) >= 2 and all(SEPARATOR.fullmatch(c) for c in cells_of(current[1])):
                tables.append([cells_of(row) for row in current[2:]])
            current = []
    if len(current) >= 2 and all(SEPARATOR.fullmatch(c) for c in cells_of(current[1])):
        tables.append([cells_of(row) for row in current[2:]])
    return tables


def numeric_tokens(cell: str) -> list[str]:
    """Numbers of one cell in reading order: thousands separators stripped,
    fullwidth signs normalized, every digit kept even next to letters."""
    cell = strip_inline(cell)
    for fullwidth, normal in (("，", ","), ("＋", "+"), ("－", "-"), ("．", ".")):
        cell = cell.replace(fullwidth, normal)
    cell = re.sub(r"(?<=\d),(?=\d{3}(?!\d))", "", cell.replace("−", "-"))
    return NUM.findall(cell)


def status_tokens(cell: str) -> list[str]:
    """Native task statuses of a cell: the leading token before a delivery
    classification ('success / 協作成功', 'verify_failed / assisted success')."""
    return [status for status in STATUSES
            if re.match(rf"^{status}(?![a-z_])", cell.strip())]


def link_dests(text: str) -> list[str]:
    return [dest for dest in LINK.findall(text)
            if not dest.startswith(("http://", "https://", "mailto:", "#"))]


def all_reports() -> list[tuple[Path, Path]]:
    """(Chinese file, English file) for every Chinese Markdown file under docs/reports."""
    return [(zh, ENGLISH / zh.relative_to(REPORTS))
            for zh in sorted(p for p in REPORTS.rglob("*.md") if not p.is_relative_to(ENGLISH))]


def report_links(page: Path, root: Path) -> set[Path]:
    """Report files a page links to, as paths relative to `root`."""
    links = set()
    for dest in link_dests(page.read_text(encoding="utf-8")):
        path = dest.split("#")[0]
        if not path:
            continue
        resolved = (page.parent / path).resolve()
        if resolved.is_relative_to(root):
            links.add(resolved.relative_to(root))
    return links


def index_targets(readme: Path, folder: Path) -> set[str]:
    """Names of the dated reports the README of `folder` links to."""
    targets = set()
    for dest in link_dests(readme.read_text(encoding="utf-8")):
        resolved = (readme.parent / dest.split("#")[0]).resolve()
        if resolved.parent == folder and DATED.fullmatch(resolved.name):
            targets.add(resolved.name)
    return targets


def check_tables(zh_text: str, en_text: str) -> None:
    """Assert table shape and per-cell data parity between one report pair."""
    zh_tables, en_tables = parse_tables(zh_text), parse_tables(en_text)
    if len(zh_tables) != len(en_tables):
        raise AssertionError(f"table count differs: {len(zh_tables)} vs {len(en_tables)}")
    for number, (zh, en) in enumerate(zip(zh_tables, en_tables), start=1):
        label = f"table {number}"
        if len(zh) != len(en):
            raise AssertionError(f"{label}: row count {len(zh)} vs {len(en)}")
        for row, (z, e) in enumerate(zip(zh, en), start=1):
            where = f"{label} row {row}"
            if len(z) != len(e):
                raise AssertionError(f"{where}: column count {len(z)} vs {len(e)}")
            problems = []
            for column, (zc, ec) in enumerate(zip(z, e), start=1):
                if numeric_tokens(zc) != numeric_tokens(ec):
                    problems.append(f"column {column}: {zc!r} vs {ec!r}")
                if status_tokens(zc) != status_tokens(ec):
                    problems.append(f"column {column}: status {status_tokens(zc)} vs {status_tokens(ec)}")
                if status_tokens(zc):
                    for original, translated in DELIVERY.items():
                        if (f"/ {original}" in zc) != (f"/ {translated}" in ec.lower()):
                            problems.append(f"column {column}: delivery differs for {original}")
            # appendix rows: the task ID and the arm letter must match literally
            if len(z) > 1 and (TASK_ID.fullmatch(z[0]) or TASK_ID.fullmatch(e[0])):
                if z[0] != e[0]:
                    problems.append(f"task id {z[0]!r} vs {e[0]!r}")
                if z[1] in ("A", "B") or e[1] in ("A", "B"):
                    for original, translated in zip(z, e):
                        for label, result in (("通過", "pass"), ("失敗", "fail")):
                            if original.startswith(label) and not translated.lower().startswith(result):
                                problems.append(f"verification {original!r} vs {translated!r}")
                    if z[1] != e[1]:
                        problems.append(f"arm {z[1]!r} vs {e[1]!r}")
            if problems:
                raise AssertionError(f"{where}: " + "; ".join(problems))


class ParserTests(unittest.TestCase):
    """Inline English/Chinese fixtures for the helpers above."""

    def test_tables_shape_and_order(self):
        doc = ("# Title\n\n"
               "| 任務 | 結果 |\n| --- | --- |\n| T1 | `success` |\n\n"
               "text\n\n"
               "| A | B |\n| --- | ---: |\n| 10 | 20 |\n")
        self.assertEqual(parse_tables(doc), [[["T1", "success"]], [["10", "20"]]])
        self.assertEqual(parse_tables("no tables here"), [])

    def test_tables_ignore_pipes_inside_fences(self):
        doc = "```\n| not | a table |\n```\n| a | b |\n| --- | --- |\n| 1 | 2 |\n"
        self.assertEqual(parse_tables(doc), [[["1", "2"]]])

    def test_cells_strip_links_and_formatting(self):
        self.assertEqual(cells_of("| [T1](t.md#x) | **`2`** |"), ["T1", "2"])

    def test_code_blocks_need_matching_fences(self):
        doc = "text\n\n```bash\nnpm test\n```\n\nmore\n\n```py\nx = 1\n```\n"
        self.assertEqual(code_blocks(doc), ["npm test\n", "x = 1\n"])
        self.assertNotEqual(code_blocks(doc), code_blocks(doc.replace("npm test", "npm run test")))
        self.assertEqual(code_blocks("no fences here"), [])

    def test_numeric_tokens_normalize(self):
        self.assertEqual(numeric_tokens("`53,540`"), ["53540"])
        self.assertEqual(numeric_tokens("＋2,756 行"), ["+2756"])
        self.assertEqual(numeric_tokens("−2.5 個百分點"), ["-2.5"])
        self.assertEqual(numeric_tokens("**`23.5%`**"), ["23.5%"])
        self.assertEqual(numeric_tokens("79%–99%"), ["79%", "99%"])
        self.assertEqual(numeric_tokens("35B（A3B，啟用約 3B）"), ["35", "3", "3"])
        self.assertEqual(numeric_tokens("v0.7.3 與 2.1.347"), ["0.7.3", "2.1.347"])
        self.assertEqual(numeric_tokens("5m05s"), ["5", "05"])

    def test_numeric_tokens_drop_link_destinations_and_prose(self):
        self.assertEqual(numeric_tokens("[報告](t7.md)"), [])
        self.assertEqual(numeric_tokens("`verify_failed / 協作成功`"), [])
        self.assertEqual(numeric_tokens("no digits in this prose"), [])

    def test_numeric_tokens_drift_is_detected(self):
        self.assertNotEqual(numeric_tokens("67.4%"), numeric_tokens("67.5%"))
        self.assertNotEqual(numeric_tokens("140 / 62"), numeric_tokens("140 / 63"))
        self.assertNotEqual(numeric_tokens("+2,756"), numeric_tokens("+2,755"))
        self.assertNotEqual(numeric_tokens("−12.0%"), numeric_tokens("12.0%"))

    def test_status_tokens_read_backticked_native_status(self):
        self.assertEqual(status_tokens("success / 協作成功（雲端改一行註解）"), ["success"])
        self.assertEqual(status_tokens("verify_failed / assisted success (local error)"),
                         ["verify_failed"])
        self.assertEqual(status_tokens("gave_up ×2"), ["gave_up"])
        self.assertEqual(status_tokens("約 +84 / —（保留 +78）"), [])
        self.assertEqual(status_tokens("independent success"), [])

    def test_check_tables_passes_on_translation(self):
        zh = ("| 題 | 組 | 次 | 加權用量 | 驗證 | 地端狀態 |\n"
              "| --- | --- | ---: | ---: | --- | --- |\n"
              "| T7 | A | 1 | 123,498 | 通過 | `success` |\n")
        en = ("| Task | Arm | Run | Weighted usage | Verification | Local status |\n"
              "| --- | --- | ---: | ---: | --- | --- |\n"
              "| T7 | A | 1 | 123,498 | Pass | `success` |\n")
        check_tables(zh, en)  # must not raise

    def test_check_tables_detects_drift(self):
        header = "| 題 | A | 結果 |\n| --- | ---: | --- |\n"
        cases = [
            ("| T7 | 123,498 | `success` |", "| T7 | 123,499 | `success` |"),  # value drift
            ("| T7 | 123,498 | `success` |", "| T8 | 123,498 | `success` |"),  # task id drift
            ("| T7 | A | 通過 |", "| T7 | A | Fail |"),
            ("| T7 | A | `success / 協作成功` |", "| T7 | A | `success / independent success` |"),
            ("| T7 | A | `success` |", "| T7 | B | `success` |"),              # arm swap
            ("| T7 | `success / 協作成功` |", "| T7 | `verify_failed / success` |"),  # status swap
        ]
        for zh_row, en_row in cases:
            with self.subTest(row=zh_row):
                with self.assertRaises(AssertionError):
                    check_tables(header + zh_row + "\n", header + en_row + "\n")

    def test_check_tables_detects_shape_drift(self):
        with self.assertRaises(AssertionError):
            check_tables("| A | B |\n| --- | --- |\n| 1 | 2 |\n", "| A |\n| --- |\n| 1 |\n")
        with self.assertRaises(AssertionError):
            check_tables("| A | B |\n| --- | --- |\n| 1 | 2 |\n", "| A | B | C |\n| --- | --- | --- |\n| 1 | 2 | 3 |\n")


class ReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pairs = all_reports()

    def test_every_report_has_an_english_counterpart(self):
        self.assertEqual({en for _, en in self.pairs}, set(ENGLISH.rglob("*.md")))
        self.assertTrue(self.pairs, "no reports found under docs/reports")
        for zh, en in self.pairs:
            with self.subTest(report=str(zh.relative_to(REPORTS))):
                self.assertTrue(en.is_file(), f"missing English counterpart {en}")

    def test_reciprocal_language_switch_links(self):
        def pointing_at(page: Path, target: Path) -> list[str]:
            return [dest for dest in link_dests(page.read_text(encoding="utf-8"))
                    if (page.parent / dest.split("#")[0]).resolve() == target]

        for zh, en in self.pairs:
            with self.subTest(report=str(zh.relative_to(REPORTS))):
                self.assertEqual(len(pointing_at(zh, en)), 1, "the Chinese page must link to English")
                self.assertEqual(len(pointing_at(en, zh)), 1, "the English page must link back")

    def test_english_pages_have_no_internal_markers(self):
        for _, en in self.pairs:
            with self.subTest(report=str(en.relative_to(REPORTS))):
                self.assertNotRegex(en.read_text(encoding="utf-8"), INTERNAL_MARKER)

    def test_indexes_link_every_dated_report(self):
        folders = sorted({zh.parent for zh, _ in self.pairs} - {REPORTS})
        self.assertTrue(folders)
        for folder in folders:
            rel = folder.relative_to(REPORTS)
            dated = {p.name for p in folder.glob("*.md") if DATED.fullmatch(p.name)}
            self.assertTrue(dated, f"{rel} has no dated reports")
            for language_root in (REPORTS, ENGLISH):
                readme = language_root / rel / "README.md"
                with self.subTest(index=str(readme.relative_to(REPORTS))):
                    self.assertEqual(index_targets(readme, language_root / rel), dated)

    def test_relative_markdown_links_exist(self):
        for zh, en in self.pairs:
            for page in (zh, en):
                for dest in link_dests(page.read_text(encoding="utf-8")):
                    path = dest.split("#")[0]
                    if not path:
                        continue
                    with self.subTest(page=str(page.relative_to(REPORTS)), link=dest):
                        self.assertTrue((page.parent / path).exists(), f"missing {path}")

    def test_report_heading_links(self):
        # The reports use plain GitHub heading anchors, including same-page links.
        for pair in self.pairs:
            for page in pair:
                for link in LINK.findall(page.read_text(encoding="utf-8")):
                    path, sep, anchor = link.partition("#")
                    if not sep or "://" in path:
                        continue
                    target = page.parent / unquote(path) if path else page
                    with self.subTest(page=page.name, link=link):
                        text = target.read_text(encoding="utf-8")
                        titles = re.findall(r"^#+ (.+)$", text, re.MULTILINE)
                        slugs = {re.sub(r"[^\w -]", "", t.lower()).replace(" ", "-")
                                 for t in titles}
                        self.assertIn(unquote(anchor), slugs)

    def test_dated_reports_share_report_links_except_the_switch(self):
        for zh, en in self.pairs:
            if not DATED.fullmatch(zh.name):
                continue
            rel = zh.relative_to(REPORTS)
            with self.subTest(report=str(rel)):
                zh_links = report_links(zh, REPORTS) - {rel, Path("en") / rel}
                en_links = report_links(en, ENGLISH) - {rel, Path("en") / rel}
                self.assertEqual(zh_links, en_links,
                                 "the report body links differ beyond the language switch")

    def test_code_blocks_match_between_languages(self):
        for zh, en in self.pairs:
            with self.subTest(report=str(zh.relative_to(REPORTS))):
                self.assertEqual(code_blocks(zh.read_text(encoding="utf-8")),
                                 code_blocks(en.read_text(encoding="utf-8")))

    def test_dated_report_tables_agree(self):
        for zh, en in self.pairs:
            if not DATED.fullmatch(zh.name):
                continue
            with self.subTest(report=str(zh.relative_to(REPORTS))):
                check_tables(zh.read_text(encoding="utf-8"), en.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()