"""Offline unittests for convert_field_reports.py: the real reports are read-only
sources and the generated submissions go to data/models/submissions through the
CLI only; the unit fixtures are inline fake reports."""
import contextlib
import io
import json
import shutil
import tempfile
import unittest
from pathlib import Path

import convert_field_reports as cfr
from convert_field_reports import convert_report, included
from export_benchmarks import REPO_ROOT, dump

HEADER = """- **推論機**：`win-5060ti`
- **引擎**：`basalt`
- **模型**：`qwen4-nvfp4`（`reasoning: medium`）
"""

MIXED_MODEL_HEADER = """- **推論機**：`win-5060ti`
- **引擎**：`basalt`
- **模型**：`qwen4-nvfp4`（`reasoning: medium`，任務 2 為 `low`）
"""

TASK_TABLE_HEADER = (
    "| 任務 | 任務類型 | 模組角色（已去識別化） | 結果 | 耗時 | Turns / Tool Calls | "
    "Peak Context | 地端輸出 Tokens（Reasoning） | Prompt / Cache 命中率 | 產出規模 |\n"
    "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n"
)

# 標頭三行 + 任務表 + 合計列；列包含三種標籤寫法與各種原生狀態。
REPORT = (
    "# 測試報告｜Vue / TypeScript\n\n" + HEADER + "\n"
    "## 1. 任務執行與地端數據\n\n" + TASK_TABLE_HEADER +
    "| Task 1 | `跨檔整合` | 模組 A（Vue） | `success / 協作成功` | `1m30s` | `10 / 20` | `12.3k` | `5.0k` | `40%` | `+100 / -5` |\n"
    "| 任務 2 | `資料 / 腳本` | 腳本 B | `success` | `2m0s` | `— / 15` | `—` | `—` | `—` | `+40 / -1` |\n"
    "| 3 設定欄位 | `UI / 樣式` | 介面 C | `gave_up`（工具上限） | `50s` | `5 / 8` | `3.0k` | `1.0k` | `10%` | `+7 / -0` |\n"
    "| Task 4 | `補測試` | 測試 D | 未完成（主動取消；`cancel_task` 延遲回傳） | `1m00s` | `2 / 3` | `1.0k` | `0.5k` | `5%` | `+1 / -0` |\n"
    "| **合計（4 任務）** | — | — | — | — | — | — | — | — | — |\n"
    "\n## 2. 其他\n"
)

ONE_ROW = (
    "# 測試報告\n\n" + HEADER + "\n" + TASK_TABLE_HEADER +
    "| Task 1 | `跨檔整合` | 模組 | `success` | `1m30s`（+run 2 `10s`） | `10 / 20` | `12.3k` | `5.0k` | `40%` | `+100 / -5` |\n"
)

AT_LEAST = (
    "# 測試報告\n\n" + HEADER + "\n" + TASK_TABLE_HEADER +
    "| Task 1 | `跨檔整合` | 模組 | `success` | `≥2m0s` | `10 / 20` | `12.3k` | `5.0k` | `40%` | `+100 / -5` |\n"
)

NAME = "2026-01-02-v0.9.0-x.md"


class ConvertTests(unittest.TestCase):
    def test_rows_statuses_and_delivery(self):
        g = convert_report(REPORT, "2026-01-02-v0.9.0-x.md")["groups"]
        self.assertEqual(sum(x["tasks"] for x in g), 4)   # 合計列不算
        total = lambda f, k: sum(x[f].get(k, 0) for x in g)
        self.assertEqual(total("verify", "success"), 2)
        self.assertEqual(total("verify", "tool_limit"), 1)
        self.assertEqual(total("verify", "cancelled"), 1)
        self.assertEqual(total("delivery", "assisted"), 1)
        self.assertEqual(total("delivery", "unconfirmed"), 3)
        self.assertEqual(total("delivery", "failed"), 0)

    def test_size_follows_the_delegate_task_definition(self):
        for lines, files, size in (
            (401, None, "large"), (400, 7, "large"), (400, 6, "medium"), (101, None, "medium"),
            (101, 2, "medium"), (100, 2, "small"), (100, 3, "medium"), (100, None, "unspecified"),
            (0, 1, "unspecified"), (None, 9, "unspecified"),
        ):
            with self.subTest(lines=lines, files=files):
                self.assertEqual(cfr.task_size(lines, files), size)

    def test_rows_are_grouped_by_size_using_the_file_counts(self):
        groups = convert_report(REPORT, NAME, {"任務 2": 2})["groups"]
        self.assertEqual({(x["task_type"], x["size"]) for x in groups},
                         {("cross_file", "medium"), ("data_script", "small"),
                          ("ui", "unspecified"), ("tests", "unspecified")})

    def test_a_file_count_for_a_missing_row_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "Task 9"):
            convert_report(REPORT, NAME, {"Task 9": 2})

    def test_header_values(self):
        g = convert_report(REPORT, "2026-01-02-v0.9.0-x.md")["groups"][0]
        self.assertEqual((g["gpu"], g["vram_gb"], g["ram_gb"], g["server"], g["model"]),
                         ("NVIDIA GeForce RTX 5060 Ti", 16, 94, "basalt", "qwen4-nvfp4"))
        self.assertEqual(g["handdown_versions"], ["0.9.0"])

    def test_mixed_reasoning_is_null(self):
        self.assertIsNone(convert_report(REPORT.replace(HEADER, MIXED_MODEL_HEADER),
                                         "2026-01-02-v0.9.0-x.md")["groups"][0]["reasoning"])

    def test_durations(self):
        # 單列：1m30s + 10s；≥ 的列 secs 為 null
        self.assertEqual(convert_report(ONE_ROW, NAME)["groups"][0]["median"]["secs"], 100)
        self.assertIsNone(convert_report(AT_LEAST, NAME)["groups"][0]["median"]["secs"])

    def test_unrecorded_cells_stay_null(self):
        row = ONE_ROW.replace("`10 / 20`", "`— / 15/15`").replace("`12.3k`", "`—`（累計輸入 `238.1k`）")
        m = convert_report(row, NAME)["groups"][0]["median"]
        self.assertEqual((m["turns"], m["tool_calls"], m["peak_context"]), (None, 15, None))
        bound = convert_report(ONE_ROW.replace("`10 / 20`", "`— / ≤20`"), NAME)
        self.assertIsNone(bound["groups"][0]["median"]["tool_calls"])

    def test_unknown_row_label_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "補做"):
            convert_report(REPORT.replace("| 任務 2 |", "| 補做 |"), NAME)

    def test_unknown_machine_names_the_file(self):
        with self.assertRaisesRegex(ValueError, "2026-01-02-v0.9.0-x.md"):
            convert_report(REPORT.replace("win-5060ti", "win-1234"), "2026-01-02-v0.9.0-x.md")

    def test_newer_reports_are_left_out(self):
        self.assertTrue(included("2026-12-23-v0.16.1-a.md"))
        self.assertTrue(included("2026-12-03-old-a.md"))
        self.assertFalse(included("2027-01-01-v0.20.0-a.md"))

    def test_every_report_matches_the_published_counts(self):
        batches = json.loads((REPO_ROOT / "docs/benchmarks/data/field-tests.json")
                             .read_text(encoding="utf-8"))["batches"]
        for b in batches:
            text = (REPO_ROOT / b["source"]).read_text(encoding="utf-8")
            g = convert_report(text, Path(b["source"]).name)["groups"]
            self.assertEqual(sum(x["tasks"] for x in g), b["tasks"], b["source"])
            self.assertEqual(sum(x["verify"].get("success", 0) for x in g), b["passed"], b["source"])
            if b["evidence"] == "classified":
                done = sum(x["delivery"]["independent"] + x["delivery"]["assisted"] for x in g)
                self.assertEqual(done, b["delivered"], b["source"])

    def test_check_sees_drift_in_a_temporary_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, out = Path(tmp), Path(tmp) / "submissions"
            field = root / "docs/reports/field"
            field.mkdir(parents=True)
            (field / NAME).write_text(REPORT, encoding="utf-8")
            (root / cfr.FILE_COUNTS).parent.mkdir(parents=True)
            (root / cfr.FILE_COUNTS).write_text("{}", encoding="utf-8")
            saved_root, saved_out = cfr.REPO_ROOT, cfr.SUBMISSION_DIR
            cfr.REPO_ROOT, cfr.SUBMISSION_DIR = root, out
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(cfr.main(["convert_field_reports.py"]), 0)
                names = sorted(p.name for p in out.glob("*.json"))
                self.assertTrue(names)
                for name in names:
                    data = json.loads((out / name).read_text(encoding="utf-8"))
                    self.assertEqual(data["source"], "field_report")
                    self.assertEqual(data["format"], 2)
                self.assertEqual(cfr.main(["convert_field_reports.py", "--check"]), 0)
                (out / names[0]).write_text("{}", encoding="utf-8")
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(cfr.main(["convert_field_reports.py", "--check"]), 1)
                (out / "stray.json").write_text(dump({"source": "field_report"}), encoding="utf-8")
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(cfr.main(["convert_field_reports.py", "--check"]), 1)
                (out / "stray.json").unlink()
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(cfr.main(["convert_field_reports.py"]), 0)
                self.assertEqual(cfr.main(["convert_field_reports.py", "--check"]), 0)
            finally:
                cfr.REPO_ROOT, cfr.SUBMISSION_DIR = saved_root, saved_out
                shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    unittest.main()
