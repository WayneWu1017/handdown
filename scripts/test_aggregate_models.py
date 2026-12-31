"""Offline unittests for aggregate_models.py: one fixture submission is merged
in memory, and the load() rejection tests write temporary JSON files; the
repository's submissions stay read-only here."""
import contextlib
import io
import json
import shutil
import tempfile
import unittest
from pathlib import Path

from aggregate_models import aggregate, load
from export_benchmarks import REPO_ROOT

# The key sets mirror src/stats/export.rs: `verify` carries `success`, `unverified`
# and the failure kinds of src/stats/failure.rs; the four count maps keep their
# fixed keys.
FAILURE_KINDS = ("success", "unverified", "verify_failed", "verify_timeout", "verify_command_not_found",
                 "tool_limit", "time_limit", "repeated_call", "context_full", "model_server",
                 "cancelled", "other")
DELIVERY_KEYS = ("independent", "assisted", "partial", "failed", "unconfirmed")
SHORTFALL_KEYS = ("unclear_task", "model_limit", "task_too_large", "verify_or_env", "other", "unreported")
DELEGATE_KEYS = ("yes", "split", "no", "unreported")
TOP_LEVEL_KEYS = {"format", "note", "groups", "source", "report"}
MEDIAN_KEYS = ("secs", "turns", "tool_calls", "max_tool_calls", "peak_context",
               "completion_tokens", "files", "lines")


def counts(keys, unreported=0):
    return {k: (unreported if k == "unreported" else 0) for k in keys}


def sub(**overrides) -> dict:
    """One export-format (format 2, no `source`) submission with a single group.
    Top-level overrides (note, source, report, format) go to the submission, the
    rest to its single group."""
    group = {
        "server": "basalt",
        "gpu": "NVIDIA GeForce RTX 5060 Ti",
        "vram_gb": 16,
        "ram_gb": 94,
        "model": "qwen4-nvfp4",
        "reasoning": "medium",
        "context_window": None,
        "task_type": "cross_file",
        "size": "unspecified",
        "language": None,
        "handdown_versions": ["0.20.0"],
        "tasks": 1,
        "continued": 0,
        "verify": {"success": 1},
        "delivery": counts(DELIVERY_KEYS),
        "shortfall_cause": counts(SHORTFALL_KEYS, unreported=1),
        "delegate_again": counts(DELEGATE_KEYS, unreported=1),
        "median": {k: None for k in MEDIAN_KEYS},
    }
    submission = {"format": 2, "note": "test", "groups": [group]}
    for key, value in overrides.items():
        if key in TOP_LEVEL_KEYS:
            submission[key] = value
        elif key == "median":
            group[key].update(value)
        else:
            group[key] = value
    return submission


def field(**overrides) -> dict:
    """A converted field-report submission: pre-v0.20 versions are kept, not skipped."""
    overrides.setdefault("handdown_versions", ["0.9.0"])
    return sub(source="field_report", report="docs/reports/field/2026-01-02-v0.9.0-x.md", **overrides)


def write(tmp: Path, name: str, data) -> Path:
    path = tmp / name
    path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    return path


# Three submissions on one setup with median secs 300, 100 and null.
THREE = [
    sub(median={"secs": 300}),
    sub(median={"secs": 100}),
    sub(median={"secs": None}),
]

# Many submissions and groups spread over setups and result cells, with nulls in
# every key that may be null, so the sort order is exercised.
MANY = [
    sub(task_type="ui", median={"secs": 50}),
    sub(task_type="ui", server="strata", ram_gb=63, vram_gb=32,
        gpu="NVIDIA GeForce RTX 5090", handdown_versions=["0.21.0"]),
    field(task_type="cross_file", reasoning=None,
          context_window=262144, language="python", median={"secs": 700}),
    field(task_type="data_script", reasoning="low", context_window=None,
          language=None, handdown_versions=[], median={"secs": 90}),
    sub(model="unknown-model", server="strata", ram_gb=63, vram_gb=32,
        gpu="NVIDIA GeForce RTX 5090", task_type="cross_file", reasoning=None,
        context_window=None, language=None, median={"secs": None}),
    sub(server="strata", ram_gb=63, vram_gb=32,
        gpu="NVIDIA GeForce RTX 5090", task_type="tests", median={"secs": 20}),
]


class AggregateTests(unittest.TestCase):
    def test_merges_aliases_and_counts(self):
        a = sub(model="qwen4", tasks=3, verify={"success": 2, "cancelled": 1})
        b = sub(model="Qwen4-35B-A3B-NVFP4", tasks=2, verify={"tool_limit": 2})
        db, skipped = aggregate([a, b], {"qwen4": "Qwen4-35B-A3B-NVFP4"})
        r, = db["results"]
        self.assertEqual((r["submissions"], r["tasks"], r["cancelled"]), (2, 4, 1))
        self.assertEqual(r["verify"], {"success": 2, "unverified": 0, "failed": 2})
        self.assertEqual(skipped, 0)

    def test_secs_is_a_range_of_medians(self):
        self.assertEqual(aggregate(THREE, {})[0]["setups"][0]["secs"], {"min": 100, "max": 300})

    def test_old_or_mixed_exports_are_skipped_but_field_reports_are_kept(self):
        db, skipped = aggregate([sub(handdown_versions=["0.19.0", "0.20.0"]),
                                 sub(handdown_versions=["0.20.0"]),
                                 field()], {})
        self.assertEqual(skipped, 1)
        self.assertEqual(db["results"][0]["submissions"], 2)

    def test_unknown_key_is_rejected_with_the_file_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for bad in ({**sub(), "project": "x"}, sub(task="do it")):
                path = write(tmp, "bad.json", bad)
                with self.assertRaisesRegex(ValueError, "bad.json"):
                    load(path)

    def test_order_does_not_depend_on_input_order(self):
        self.assertEqual(aggregate(MANY, {}), aggregate(MANY[::-1], {}))

    def test_wrong_nested_key_names_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for where in ("verify", "median"):
                bad = sub()
                bad["groups"][0][where]["surprise"] = 1
                path = write(tmp, "nested.json", bad)
                with self.assertRaisesRegex(ValueError, "nested.json"):
                    load(path)

    def test_a_contributed_file_may_not_claim_to_be_a_field_report(self):
        # A contributed file (any name without the YYYY-MM-DD- prefix) has no source or report;
        # a report-named file still may.
        with tempfile.TemporaryDirectory() as tmp:
            for key in ("source", "report"):
                with self.assertRaisesRegex(ValueError, "octocat.json"):
                    load(write(Path(tmp), "octocat.json", sub(**{key: "x"})))
            self.assertEqual(load(write(Path(tmp), "2026-01-02-v0.9.0-x.json", field()))["source"], "field_report")

    def test_a_format_other_than_two_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = write(Path(tmp), "format.json", {**sub(), "format": 1})
            with self.assertRaisesRegex(ValueError, "format.json"):
                load(path)

    def test_a_missing_nested_key_names_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            for where, key in (("delivery", "partial"), ("delegate_again", "yes"), ("median", "secs")):
                bad = sub()
                del bad["groups"][0][where][key]
                with self.assertRaisesRegex(ValueError, "missing.json"):
                    load(write(Path(tmp), "missing.json", bad))

    def test_one_file_with_two_groups_in_a_cell_counts_as_one_submission(self):
        two = sub()
        two["groups"].append({**two["groups"][0], "language": "rust"})
        db, _ = aggregate([two], {})
        r, = db["results"]
        s, = db["setups"]
        self.assertEqual((r["submissions"], r["tasks"], s["submissions"], s["tasks"]), (1, 2, 1, 2))

    def test_wrong_value_type_names_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for mutate in (lambda s: s.__setitem__("groups", {}),
                           lambda s: s.__setitem__("note", 3),
                           lambda s: s["groups"][0].__setitem__("tasks", 2.5),
                           lambda s: s["groups"][0].__setitem__("vram_gb", True),
                           lambda s: s["groups"][0].__setitem__("median", None),
                           lambda s: s["groups"][0].__setitem__("verify", {"success": -1})):
                bad = sub()
                mutate(bad)
                path = write(tmp, "types.json", bad)
                with self.assertRaisesRegex(ValueError, "types.json"):
                    load(path)

    def test_non_ascii_note_is_accepted(self):
        note = "現場報告轉來；驗證是報告當下的狀態，交付是事後回報。"
        with tempfile.TemporaryDirectory() as tmp:
            path = write(Path(tmp), "note.json", sub(note=note))
            self.assertEqual(load(path)["note"], note)
        db, _ = aggregate([sub(note=note)], {})
        self.assertEqual(db["format"], 1)

    def test_empty_verify_counts(self):
        # `verify` with no keys is valid (Rust skips zero counts); `note`, `report`
        # and `source` may be absent too.
        bare = {"format": 2, "groups": [sub()["groups"][0]]}
        bare["groups"][0]["verify"] = {}
        with tempfile.TemporaryDirectory() as tmp:
            data = load(write(Path(tmp), "bare.json", bare))
            db, _ = aggregate([data], {})
            self.assertEqual(db["results"][0]["verify"], {"success": 0, "unverified": 0, "failed": 0})

    def test_alias_replaces_only_the_model_code(self):
        db, _ = aggregate([sub(model="qwen4-nvfp4")], {"qwen4-nvfp4": "Qwen4-35B-A3B-NVFP4"})
        r, = db["results"]
        self.assertEqual(r["model"], "Qwen4-35B-A3B-NVFP4")
        self.assertEqual(db["setups"][0]["model"], "Qwen4-35B-A3B-NVFP4")


class RepositoryTests(unittest.TestCase):
    def test_every_submission_loads_and_the_field_reports_sum_to_188(self):
        root = REPO_ROOT
        aliases = json.loads((root / "data/models/aliases.json").read_text(encoding="utf-8"))
        submissions = [load(path) for path in sorted((root / "data/models/submissions").glob("*.json"))]
        db, _ = aggregate(submissions, aliases)
        known = set(aliases)
        for row in db["results"] + db["setups"]:
            self.assertNotIn(row["model"], known)
        # Only the converted field reports are pinned at 188 tasks; a contributed
        # submission may change that total at any time.
        reports = [s for s in submissions if s.get("source") == "field_report"]
        reports, _ = aggregate(reports, aliases)
        self.assertEqual(sum(r["tasks"] + r["cancelled"] for r in reports["results"]), 188)


class MainTests(unittest.TestCase):
    def setUp(self):
        """A temporary repository root (one submission, empty aliases) installed as
        aggregate_models.REPO_ROOT; `models` is its data/models directory."""
        import aggregate_models
        self.aggregate_models = aggregate_models
        self.root = Path(tempfile.mkdtemp(prefix="aggregate-test-"))
        self.models = self.root / "data/models"
        (self.models / "submissions").mkdir(parents=True)
        (self.models / "submissions/a.json").write_text(json.dumps(sub(note="本機測試")), encoding="utf-8")
        (self.models / "aliases.json").write_text("{}", encoding="utf-8")
        self.saved = aggregate_models.REPO_ROOT
        aggregate_models.REPO_ROOT = self.root

    def tearDown(self):
        self.aggregate_models.REPO_ROOT = self.saved
        shutil.rmtree(self.root, ignore_errors=True)

    def test_check_and_write(self):
        models = self.models
        main = self.aggregate_models.main
        with contextlib.redirect_stderr(io.StringIO()) as err, contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(main(["aggregate_models.py", "--check"]), 1)
        self.assertIn("missing", err.getvalue())
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(main(["aggregate_models.py"]), 0)
        self.assertIn("skipped 0 groups", out.getvalue())
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(main(["aggregate_models.py", "--check"]), 0)
        (models / "database.json").write_text("{}", encoding="utf-8")
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(main(["aggregate_models.py", "--check"]), 1)
        # A broken submission fails with its file name, not a traceback.
        (models / "submissions/b.json").write_text(json.dumps({**sub(), "project": "x"}), encoding="utf-8")
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(main(["aggregate_models.py"]), 1)
        self.assertIn("b.json", err.getvalue())

    def test_the_database_holds_one_record_per_line(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(self.aggregate_models.main(["aggregate_models.py"]), 0)
        text = (self.models / "database.json").read_text(encoding="utf-8")
        database = json.loads(text)
        records = database["results"] + database["setups"]
        lines = [json.loads(line.rstrip(",")) for line in text.splitlines() if line.startswith('{"gpu"')]
        self.assertEqual(lines, records)
        self.assertGreater(len(records), 0)

    def test_validate_ignores_the_database_on_disk(self):
        models = self.models
        main = self.aggregate_models.main
        (models / "database.json").write_text("{}", encoding="utf-8")   # stale
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(main(["aggregate_models.py", "--validate"]), 0)
        self.assertIn("skipped 0 groups", out.getvalue())
        self.assertEqual((models / "database.json").read_text(encoding="utf-8"), "{}")
        (models / "submissions/b.json").write_text(json.dumps({**sub(), "project": "x"}), encoding="utf-8")
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(main(["aggregate_models.py", "--validate"]), 1)   # stderr names b.json
        self.assertIn("b.json", err.getvalue())


if __name__ == "__main__":
    unittest.main()
