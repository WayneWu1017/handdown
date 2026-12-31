"""Run one real delegation and write demo.json: python scripts/demo/record.py

Needs the Claude Code CLI, handdown and a running local model server.
"""
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

from demo.events import (check_private, cloud_events, collapse, event,  # noqa: E402
                         local_events, merge, scrub)

PROMPT = ("Make all tests in tests/ pass. Delegate the work to the local model with handdown, "
          "then review the diff.")
CLOUD_MODEL = "claude-sonnet-5-6"
LOCAL_MODEL = "Qwen4-35B-A3B-NVFP4"
VERIFY = "python -m pytest -q"
TOOLS = ("mcp__handdown__delegate_task,mcp__handdown__await_task,mcp__handdown__continue_task,"
         "mcp__handdown__report_outcome,mcp__handdown__handdown_status,Read,"
         "Bash(handdown wait:*),Bash(git diff:*),Bash(python -m pytest:*)")
EDITS = {"Edit", "Write", "NotebookEdit"}
PASSED = re.compile(r"^verify: `(.+?)` passed", re.MULTILINE)


def accept(stream, report):
    """True when the run is what the replay draws: one delegation that passed, then the cloud
    reporting it independent, with no edit, correction round or revert."""
    calls = [block for item in stream if item.get("type") == "assistant"
             for block in item["message"]["content"] if block.get("type") == "tool_use"]
    names = [c["name"].removeprefix("mcp__handdown__") for c in calls]
    outcomes = [c["input"].get("delivery") for c, name in zip(calls, names)
                if name == "report_outcome"]
    return ("status: success" in report and bool(PASSED.search(report))
            and names.count("delegate_task") == 1 and outcomes == ["independent"]
            and not EDITS.union({"continue_task", "revert_task"}).intersection(names))


def run(command, cwd):
    subprocess.run(command, cwd=cwd, check=True, capture_output=True, text=True)


def attempt(work):
    """(stream, seconds) of one cloud run in a fresh copy of the demo project."""
    shutil.copytree(HERE / "project", work, ignore=shutil.ignore_patterns("__pycache__"))
    run(["git", "init", "-q"], work)
    run(["git", "add", "."], work)
    run(["git", "commit", "-qm", "start"], work)
    run(["handdown", "init", "--target", "claude", "--verify", VERIFY], work)
    start = time.monotonic()
    done = subprocess.run(
        ["claude", "-p", PROMPT, "--model", CLOUD_MODEL, "--output-format", "stream-json",
         "--verbose", "--mcp-config", ".mcp.json", "--strict-mcp-config",
         "--setting-sources", "project,local", "--allowedTools", TOOLS],
        cwd=work, capture_output=True, encoding="utf-8", timeout=1800)
    seconds = round(time.monotonic() - start)
    (work.parent / "stream.jsonl").write_text(done.stdout, encoding="utf-8")
    return [json.loads(line) for line in done.stdout.splitlines() if line.startswith("{")], seconds


def task_logs(work):
    """The messages of every delegated task, oldest first, and the last report."""
    messages, report = [], ""
    for task in sorted((work / ".handdown" / "tasks").glob("*")):
        messages += [json.loads(line) for line in
                     (task / "messages.jsonl").read_text(encoding="utf-8").splitlines()]
        reports = sorted(task.glob("report-*.txt"), key=lambda p: int(p.stem.split("-")[1]))
        report = reports[-1].read_text(encoding="utf-8") if reports else report
    return messages, report


def build(stream, messages, report, work):
    cloud = ([event("user", "prompt", PROMPT)] + cloud_events(stream)
             + [event("cloud", "review")])
    local = local_events(messages) + [event("local", "verify", PASSED.search(report)[1], True)]
    events = collapse(merge(cloud, local))
    for e in events:
        e["text"] = scrub(e["text"], str(work))
    check_private(events, [Path.home().name])
    return events


def main():
    for number in range(1, 4):
        scratch = Path(tempfile.mkdtemp(prefix="handdown-demo-")).resolve()
        work = scratch / "demo"
        stream, seconds = attempt(work)
        messages, report = task_logs(work)
        print(f"attempt {number}: {seconds}s, logs in {scratch}")
        if accept(stream, report):
            demo = {"total_seconds": seconds, "attempts": number, "cloud_model": CLOUD_MODEL,
                    "local_model": LOCAL_MODEL, "events": build(stream, messages, report, work)}
            (HERE / "demo.json").write_text(
                json.dumps(demo, ensure_ascii=False, indent=1) + "\n",
                encoding="utf-8", newline="\n")
            return 0
        print(report[:600] or "no delegated task")
    return 1


if __name__ == "__main__":
    sys.exit(main())
