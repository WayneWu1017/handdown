"""Offline tests for the demo scripts. No Pillow and no model needed."""
import unittest

from demo.events import cloud_events, collapse, local_events, merge, scrub
from demo.record import accept


def ev(actor, kind, text="", ok=None):
    return {"actor": actor, "kind": kind, "text": text, "ok": ok}


def call(name, arguments):
    return {"role": "assistant",
            "tool_calls": [{"function": {"name": name, "arguments": arguments}}]}


class Events(unittest.TestCase):
    def test_local_tool_call_and_failed_verify(self):
        msgs = [
            call("read_file", '{"path":"duration.py"}'),
            {"role": "tool", "content": "Verification `python -m pytest -q` failed. "
                                        "Fix the problem, then call finish again."},
            call("finish", "{}"),
        ]
        self.assertEqual([(e["kind"], e["text"], e["ok"]) for e in local_events(msgs)],
                         [("tool", "read_file duration.py", None),
                          ("verify", "python -m pytest -q", False)])

    def test_cloud_delegate(self):
        stream = [{"type": "assistant", "message": {"content": [
            {"type": "text", "text": "ok"},
            {"type": "tool_use", "name": "mcp__handdown__delegate_task", "input": {}}]}}]
        self.assertEqual(cloud_events(stream), [ev("cloud", "delegate", "delegate_task")])

    def test_merge_order(self):
        cloud = [ev("user", "prompt"), ev("cloud", "delegate"), ev("cloud", "review")]
        local = [ev("local", "tool", "a"), ev("local", "tool", "b")]
        self.assertEqual([e["kind"] + e["text"] for e in merge(cloud, local)],
                         ["prompt", "delegate", "toola", "toolb", "review"])

    def test_scrub_removes_both_path_styles(self):
        root = r"C:\Users\someone\demo"
        out = scrub(r"C:\Users\someone\demo\a.py C:/Users/someone/demo/b.py "
                    r"D:\other\c.py /home/someone/d.py x@example.com", root)
        self.assertEqual(out, "a.py b.py c.py d.py <email>")

    def test_collapse_keeps_verify(self):
        tool = ev("local", "tool", "grep x")
        bad = ev("local", "verify", "pytest", False)
        out = collapse([tool] * 20 + [bad], max_local=8)
        self.assertIn(bad, out)
        self.assertEqual(len(out), 9)
        self.assertEqual([e["text"] for e in out if e["kind"] == "more"], ["… 13 more"])


class Record(unittest.TestCase):
    def test_accept(self):
        ok = "status: success\nverify: `python -m pytest -q` passed"
        edit = [{"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "Edit", "input": {}}]}}]
        self.assertTrue(accept([], ok))
        self.assertFalse(accept(edit, ok))
        self.assertFalse(accept([], "status: verify_failed"))


if __name__ == "__main__":
    unittest.main()
