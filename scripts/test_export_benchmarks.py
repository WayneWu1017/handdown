"""Offline unittests for export_benchmarks.py: the real reports are read-only
sources; every export goes to a temporary directory (the CLI is never run
without --output-dir)."""
import contextlib
import io
import json
import re
import tempfile
import unittest
from pathlib import Path

import export_benchmarks as eb


def cli(argv: list[str]) -> int:
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        return eb.main(["export_benchmarks.py", *argv])


def load(tmp: Path, name: str) -> dict:
    return json.loads((tmp / name).read_text(encoding="utf-8"))


class ExportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls._tmp = tempfile.TemporaryDirectory()
        cls.tmp = Path(cls._tmp.name)
        if cli(["--output-dir", str(cls.tmp)]) != 0:
            raise RuntimeError("Could not export the source reports")
        cls.field = load(cls.tmp, "field-tests.json")
        cls.ab = {e["id"]: e for e in load(cls.tmp, "ab-experiments.json")["experiments"]}

    @classmethod
    def tearDownClass(cls):
        cls._tmp.cleanup()

    def arm_sum(self, exp_id: str, arm: str) -> int:
        return sum(r["weighted_tokens"] for r in self.ab[exp_id]["runs"] if r["arm"] == arm)

    def test_checked_in_exports_match_reports(self):
        self.assertEqual(eb.main(["export_benchmarks.py", "--check"]), 0)

    def test_hardware_and_study_references(self):
        data = eb.REPO_ROOT / "docs/benchmarks/data"
        hw = load(data, "hardware.json")
        study = load(data, "model-comparisons.json")
        source = (eb.REPO_ROOT / hw["source"]).read_text(encoding="utf-8")
        ids = {}
        for key in ("machines", "profiles", "engines"):
            ids[key] = {row["id"] for row in hw[key]}
            self.assertEqual(len(ids[key]), len(hw[key]))
            for code in ids[key]:
                self.assertIn(f"| `{code}` |", source)
        for profile in hw["profiles"]:
            self.assertIn(profile["reference_engine"], ids["engines"])
        for batch in self.field["batches"]:
            self.assertIn(batch["machine"], ids["machines"] | {None})
            self.assertLessEqual(set(batch["engines"]), ids["engines"] | {None})
            self.assertLessEqual(set(batch["models"]), ids["profiles"] | {None})
        self.assertIn(study["machine"], ids["machines"])
        self.assertTrue((eb.REPO_ROOT / study["summary_source"]).is_file())
        for row in study["results"]:
            self.assertTrue((eb.REPO_ROOT / row["source"]).is_file())
            self.assertIn(row["model"], ids["profiles"])
            for language in ("rust", "typescript"):
                self.assertLessEqual(row[language]["passed"], row[language]["runs"])

    def test_field_page_matches_every_batch(self):
        page = (eb.REPO_ROOT / "docs/benchmarks/real-world.md").read_text(encoding="utf-8")
        for b in self.field["batches"]:
            link = "../reports/en/" + b["source"].removeprefix("docs/reports/")
            self.assertIn(f"]({link}) | {b['passed']}/{b['tasks']} |", page)

    def test_field_records(self):
        batches = self.field["batches"]
        self.assertEqual(self.field["source"], "docs/reports/field/README.md")
        self.assertTrue(batches)
        for b in batches:
            self.assertRegex(b["version"], r"Old|v\d+\.\d+\.\d+")
            self.assertTrue(b["date"] is None or re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:[–-]\d{2}(?:-\d{2})?)?", b["date"]))
            self.assertTrue(b["stack"] and not re.search(r"[（`]", b["stack"]), b["stack"])
            self.assertTrue(b["engines"] and all(e is None or "`" not in e for e in b["engines"]))
            self.assertTrue(b["passed"] <= b["tasks"])
        self.assertIn(None, [b["date"] for b in batches], "unrecorded dates stay null")
        self.assertTrue(any(b["date"] and b["date"] != b["date"][:10] for b in batches),
                        "date ranges stay original strings")

    def test_field_source_is_the_linked_report(self):
        for b in self.field["batches"]:
            self.assertTrue(b["source"].startswith("docs/reports/field/"), b["source"])
            self.assertTrue((eb.REPO_ROOT / b["source"]).is_file(), b["source"])
        self.assertEqual(len({b["source"] for b in self.field["batches"]}), len(self.field["batches"]))

    def test_delivery_totals(self):
        batches = self.field["batches"]
        self.assertEqual(len(batches), 29)
        self.assertEqual(sum(b["tasks"] for b in batches), 164)
        self.assertEqual(sum(b["passed"] for b in batches), 115)
        self.assertEqual(sum(b["delivered"] for b in batches if b["delivered"] is not None), 162)
        self.assertEqual(sum(b["delivered_without_native_pass"] for b in batches
                             if b["delivered_without_native_pass"] is not None), 47)

    def test_evidence_groups(self):
        batches = self.field["batches"]
        classified = [b for b in batches if b["evidence"] == "classified"]
        self.assertEqual(len(classified), 17)
        self.assertEqual(sum(b["tasks"] for b in classified), 70)
        self.assertEqual(sum(b["assisted"] for b in classified), 57)
        self.assertEqual(sum(b["delivered_without_native_pass"] for b in classified), 19)
        for b in classified:
            self.assertIsNotNone(b["delivered"])
            self.assertIsNotNone(b["assisted"])
        retrospective = [b for b in batches if b["evidence"] == "retrospective"]
        self.assertEqual(len(retrospective), 12)
        self.assertEqual({Path(b["source"]).name for b in retrospective}, eb.RETROSPECTIVE_DELIVERIES)
        self.assertEqual(sum(b["tasks"] for b in retrospective), 94)
        self.assertEqual(sum(b["delivered_without_native_pass"] for b in retrospective), 28)
        for b in retrospective:
            self.assertEqual(b["assisted"], None, "the review has no assisted split")
            self.assertEqual(b["delivered"], b["tasks"], "the review delivered every task")

    def test_review_marks_the_retrospective_batches(self):
        page = (eb.REPO_ROOT / "docs/benchmarks/real-world.md").read_text(encoding="utf-8")
        marked = {m.group(1) for m in re.finditer(
            r"\(\.\./reports/en/field/([^)]+)\) \| \d+/\d+ \| \d+/\d+†", page)}
        self.assertEqual(marked, eb.RETROSPECTIVE_DELIVERIES)
        for b in self.field["batches"]:
            link = "../reports/en/" + b["source"].removeprefix("docs/reports/")
            row = re.search(r"\]\(" + re.escape(link) + r"\) \| (\d+)/(\d+) \| (\d+)/(\d+)(†?) \|", page)
            self.assertIsNotNone(row, b["source"])
            marked_retrospective = row[5] == "†"
            self.assertEqual(marked_retrospective, b["evidence"] == "retrospective", b["source"])
            if marked_retrospective:
                self.assertEqual(int(row[3]), b["tasks"], b["source"])

    def test_delivery_shape(self):
        for b in self.field["batches"]:
            with self.subTest(source=b["source"]):
                self.assertIn(b["evidence"], ("classified", "retrospective", "unknown"))
                if b["evidence"] == "unknown":
                    self.assertIsNone(b["delivered"])
                    self.assertIsNone(b["assisted"])
                    self.assertIsNone(b["delivered_without_native_pass"])
                else:
                    self.assertLessEqual(b["delivered"], b["tasks"])
                    self.assertLessEqual(b["delivered_without_native_pass"], b["tasks"] - b["passed"])

    def test_ab_shape(self):
        snapshots = {
            "initial": ("0.11.0", None, 28, 29.0),
            "rerun": ("0.11.1", "initial", 16, 33.6),
            "paired": ("0.12.1+e549065", None, 28, 27.2),
            "pilot": ("0.12.1+e549065", None, 22, 50.1),
        }
        for key, expected in snapshots.items():
            exp = self.ab[key]
            self.assertEqual((exp["version"], exp["baseline_id"], len(exp["runs"]), exp["savings_pct"]), expected)
        for exp in self.ab.values():
            for run in exp["runs"]:
                self.assertIsInstance(run["weighted_tokens"], int)
                self.assertIsInstance(run["seconds"], int)

    def test_dated_reports_are_linked(self):
        for folder, name in (("ab-experiment", "cloud-savings"), ("field", "real-world"),
                             ("model-comparison", "model-comparison")):
            page = (eb.REPO_ROOT / f"docs/benchmarks/{name}.md").read_text(encoding="utf-8")
            reports = (eb.REPO_ROOT / "docs/reports" / folder).glob("????-??-??-*.md")
            for report in reports:
                self.assertIn(f"](../reports/en/{folder}/{report.name})", page)
                if folder == "ab-experiment":
                    exported = {Path(e["source"]).name for e in self.ab.values()}
                    exported |= {name for name, _, _ in eb.THREE_WAY_REPORTS}
                    self.assertIn(report.name, exported)

    def test_three_way_totals(self):
        (exp,) = load(self.tmp, "three-way-experiments.json")["experiments"]
        self.assertEqual(len(exp["runs"]), 60)
        self.assertEqual({d["arm"]: d["savings_pct"] for d in exp["delegated"]}, {"A-M": 65.0, "A-Q": 66.5})

    def test_initial_uses_published_totals(self):
        exp = self.ab["initial"]
        self.assertNotEqual(exp["delegated_tokens"], self.arm_sum("initial", "A"))
        self.assertNotEqual(exp["cloud_tokens"], self.arm_sum("initial", "B"))
        self.assertIn("published", exp["notes"])
        # The listed rows lack T8, so times come from the report's totals too.
        self.assertEqual((exp["delegated_seconds"], exp["cloud_seconds"]), (3144, 702))

    def test_elapsed_time_totals(self):
        seconds = {key: (e["delegated_seconds"], e["cloud_seconds"]) for key, e in self.ab.items()}
        self.assertEqual(seconds, {
            "initial": (3144, 702),
            "rerun": (1776, 702),
            "paired": (1658, 617),
            "pilot": (1887, 827),
        })

    def test_rerun_paired_pilot(self):
        rerun = self.ab["rerun"]
        self.assertFalse(any(r["arm"] == "B" for r in rerun["runs"]), "B was not rerun")
        self.assertEqual(rerun["delegated_tokens"], self.arm_sum("rerun", "A"))
        self.assertEqual(rerun["cloud_tokens"], self.ab["initial"]["cloud_tokens"])
        paired = self.ab["paired"]
        self.assertEqual(paired["delegated_tokens"], self.arm_sum("paired", "A"))
        self.assertEqual(paired["cloud_tokens"], self.arm_sum("paired", "B"))
        pilot = self.ab["pilot"]
        self.assertTrue(all(r["attempt"] == 1 for r in pilot["runs"]), "pilot has no attempt column")
        self.assertEqual(pilot["delegated_tokens"], self.arm_sum("pilot", "A"))
        self.assertEqual(pilot["cloud_tokens"], self.arm_sum("pilot", "B"))
        for exp in self.ab.values():
            self.assertEqual(exp["savings_pct"],
                             round((exp["cloud_tokens"] - exp["delegated_tokens"])
                                   / exp["cloud_tokens"] * 100, 1))

    def test_output_is_utf8_lf_pretty(self):
        for name in ("field-tests.json", "ab-experiments.json"):
            raw = (self.tmp / name).read_bytes()
            self.assertNotIn(b"\r\n", raw)
            self.assertFalse(raw.startswith(b"\xef\xbb\xbf"))
            self.assertIn('\n  "', raw.decode("utf-8"))


class CheckAndFailureTests(unittest.TestCase):
    def test_check_detects_missing_and_drift(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            self.assertEqual(cli(["--check", "--output-dir", str(out)]), 1, "missing files must fail")
            self.assertEqual(cli(["--output-dir", str(out)]), 0)
            self.assertEqual(cli(["--check", "--output-dir", str(out)]), 0)
            drifted = out / "ab-experiments.json"
            drifted.write_text(drifted.read_text(encoding="utf-8").replace('"0.11.0"', '"0.11.9"'),
                               encoding="utf-8")
            self.assertEqual(cli(["--check", "--output-dir", str(out)]), 1)

    def test_malformed_sources_fail_clearly(self):
        with self.assertRaises(ValueError):
            eb.parse_field_readme("# no table\n")
        header = ("| 題 | 組 | 次 | 加權用量 | 驗證 | 委派 | 地端狀態 | 牆鐘（秒） |\n"
                  "| --- | --- | ---: | ---: | --- | ---: | --- | ---: |\n")
        good = "| T1 | A | 1 | 10 | 通過 | 1 | `success` | 1 |\n"
        for bad in (good.replace("| A |", "| C |"),  # unknown arm
                    good.replace("| 10 |", "| 十 |"),  # not a number
                    good.rstrip("\n") + "\n"):  # duplicate row
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):
                    eb.parse_ab_appendix(header + good + bad, "s")


TASK_TABLE = (
    "| 任務 | 任務類型 | 模組角色（已去識別化） | 結果 | 耗時 | Turns / Tool Calls |\n"
    "| --- | --- | --- | --- | --- | --- |\n"
)


def task_row(result: str, index: int = 1) -> str:
    return f"| Task {index} | `單檔實作` | 模組 | {result} | `1m` | `8 / 10` |\n"


def summary_table(rows: list[tuple[str, str]]) -> str:
    body = "".join(f"| {k} | {v} |\n" for k, v in rows)
    return "\n### 交付與保留產出摘要\n\n| 評估指標 | 結果 |\n| --- | ---: |\n" + body


def classify_report(rows: list[str], summary: list[tuple[str, str]] | None = None) -> str:
    return TASK_TABLE + "".join(rows) + summary_table(summary or [])


class DeliveryClassificationTests(unittest.TestCase):
    def test_classified_rows_count_the_intersection(self):
        report = classify_report(
            [task_row("`success / 獨立成功`", 1), task_row("`verify_failed / 協作成功`（補修）", 2),
             task_row("`gave_up / 部分完成`", 3)],
            [("委派任務數", "3"), ("獨立成功", "1"), ("協作成功", "1"), ("部分完成", "1")],
        )
        result = eb.classify_delivery(report, "s", 3)
        self.assertEqual((result["passed"], result["delivered"], result["assisted"],
                          result["partial"], result["evidence"]),
                         (1, 2, 1, 1, "classified"))

    def test_partial_never_counts_as_delivered(self):
        report = classify_report(
            [task_row("`success / 部分完成`", 1), task_row("`verify_failed / 協作成功`", 2)],
            [("獨立成功", "0"), ("協作成功", "1"), ("部分完成", "1")],
        )
        result = eb.classify_delivery(report, "s", 2)
        self.assertEqual((result["passed"], result["delivered"], result["assisted"],
                          result["partial"], result["without_pass"], result["evidence"]),
                         (1, 1, 1, 1, 1, "classified"))

    def test_unclassified_report_is_unknown_not_a_delivery(self):
        report = TASK_TABLE + task_row("`success`", 1) + task_row("`gave_up`", 2)
        result = eb.classify_delivery(report, "s", 2)
        self.assertEqual((result["delivered"], result["assisted"], result["evidence"]),
                         (None, None, "unknown"))

    def test_duplicate_task_rows_fail(self):
        with self.assertRaises(ValueError):
            eb.classify_delivery(TASK_TABLE + task_row("`success`") * 2, "s", 2)

    def test_failed_delivery_is_classified_but_not_counted(self):
        result = eb.classify_delivery(TASK_TABLE + task_row("`gave_up / 完全失敗`"), "s", 1)
        self.assertEqual((result["evidence"], result["delivered"], result["without_pass"]),
                         ("classified", 0, 0))

    def test_row_count_and_summary_must_agree(self):
        with self.assertRaises(ValueError):  # table lists 1 row, batch says 2
            eb.classify_delivery(TASK_TABLE + task_row("`success`"), "s", 2)
        with self.assertRaises(ValueError):  # summary disagrees with the rows
            eb.classify_delivery(classify_report([task_row("`success / 協作成功`")],
                                                 [("協作成功", "2")]), "s", 1)

    def test_row_passes_must_agree_with_the_batch_table(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "docs/reports/field").mkdir(parents=True)
        (root / eb.FIELD_README).write_text(
            "| 日期 | 版本 | 技術棧（報告連結） | 雲端 | 推論機 / 引擎 / 模型 | 通過率 | 一句話摘要 |\n"
            "| --- | --- | --- | --- | --- | --- | --- |\n"
            "| 2026-12-01 | `v0.1.0` | [Rust](r.md) | `—` | `m` / `e` / `p` | `0/1` | x |\n",
            encoding="utf-8",
        )
        (root / "docs/reports/field/r.md").write_text(TASK_TABLE + task_row("`success`"), encoding="utf-8")
        readme = (root / eb.FIELD_README).read_text(encoding="utf-8")
        with self.assertRaises(ValueError):
            eb.parse_field_readme(readme, root)


if __name__ == "__main__":
    unittest.main()
