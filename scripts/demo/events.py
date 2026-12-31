"""Turn the logs of one delegated run into the events the demo shows."""
import json
import re

EMAIL = re.compile(r"[\w.+-]+@[\w-]+\.[\w.-]+")
# A home folder in any spelling (Windows, Git Bash, WSL, Linux); the user name may hold spaces.
HOME = re.compile(r"(?<![\w.])(?:[A-Za-z]:|/mnt/[a-z]|/[a-z])?[\\/](?:Users|home)[\\/]+"
                  r"[^\\/\"'`\r\n]+((?:[\\/]+[^\\/\s\"'`]+)*)[\\/]*", re.IGNORECASE)
# Any other drive, share or temporary path.
ABSOLUTE = re.compile(r"(?:\b[A-Za-z]:[\\/]|\\\\[^\\/\s]+\\|(?<![\w.])/tmp/)[^\s\"'`]*")
PRIVATE_PATH = re.compile(r"\b[A-Za-z]:[\\/]|\\\\[\w.-]+\\")
VERIFY_FAILED = re.compile(r"^Verification `(.+?)` failed")
DETAIL_KEYS = ("path", "pattern", "command", "from", "name")


def event(actor, kind, text="", ok=None):
    return {"actor": actor, "kind": kind, "text": text, "ok": ok}


def scrub(text, project_root):
    """`text` without the project's location, other absolute paths or addresses."""
    parts = [re.escape(p) for p in re.split(r"[\\/]+", project_root.rstrip("\\/"))]
    text = re.sub(r"[\\/]+".join(parts) + r"[\\/]*", "", text, flags=re.IGNORECASE)
    text = HOME.sub(lambda m: last_part(m[1]) or "~", text)
    text = ABSOLUTE.sub(lambda m: last_part(m[0]), text)
    return EMAIL.sub("<email>", text)


def last_part(path):
    return re.split(r"[\\/]+", path.rstrip("\\/"))[-1]


def check_private(events, names):
    """Raise ValueError when an event still shows a drive or share path, or one of `names`."""
    for e in events:
        text = e["text"]
        if PRIVATE_PATH.search(text) or any(n.lower() in text.lower() for n in names):
            raise ValueError(f"private text left in an event: {text!r}")


def local_events(messages):
    """Tool calls and failed verifications from a task's messages.jsonl."""
    events = []
    for message in messages:
        if message.get("role") == "assistant":
            for tool_call in message.get("tool_calls") or []:
                function = tool_call["function"]
                if function["name"] == "finish":
                    continue
                try:
                    arguments = json.loads(function["arguments"])
                except ValueError:
                    arguments = {}
                detail = next((str(arguments[k]) for k in DETAIL_KEYS if arguments.get(k)), "")
                events.append(event("local", "tool", f"{function['name']} {detail}".strip()))
        elif message.get("role") == "tool":
            failed = VERIFY_FAILED.match(str(message.get("content")))
            if failed:
                events.append(event("local", "verify", failed[1], False))
    return events


def cloud_events(stream):
    """The delegation calls in `claude -p --output-format stream-json` output."""
    return [event("cloud", "delegate", "delegate_task")
            for item in stream if item.get("type") == "assistant"
            for block in item["message"]["content"]
            if block.get("type") == "tool_use"
            and block["name"] == "mcp__handdown__delegate_task"]


def merge(cloud, local):
    """The local model's events go right after the (first) delegation."""
    at = next((i for i, e in enumerate(cloud) if e["kind"] == "delegate"), len(cloud) - 1) + 1
    return cloud[:at] + local + cloud[at:]


def collapse(events, max_local=8):
    """Show at most `max_local` local events; verifications are never hidden."""
    local = [e for e in events if e["actor"] == "local"]
    tools = [e for e in local if e["kind"] != "verify"]
    budget = max(max_local - (len(local) - len(tools)), 0)
    hidden = len(tools) - budget
    if hidden <= 0:
        return list(events)
    out, seen = [], 0
    for e in events:
        if e["actor"] == "local" and e["kind"] != "verify":
            seen += 1
            if seen == budget + 1:
                out.append(event("local", "more", f"… {hidden} more"))
            if seen > budget:
                continue
        out.append(e)
    return out
