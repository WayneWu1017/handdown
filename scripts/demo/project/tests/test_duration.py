import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from duration import parse_duration  # noqa: E402


@pytest.mark.parametrize("text, seconds", [("90s", 90), ("1h30m", 5400), ("2d4h", 187200)])
def test_parses(text, seconds):
    assert parse_duration(text) == seconds


@pytest.mark.parametrize("text", ["", "abc", "5x"])
def test_rejects(text):
    with pytest.raises(ValueError):
        parse_duration(text)


def test_cli_prints_seconds():
    cli = Path(__file__).resolve().parents[1] / "cli.py"
    done = subprocess.run([sys.executable, str(cli), "1h30m"], capture_output=True, text=True)
    assert done.stdout.strip() == "5400"
