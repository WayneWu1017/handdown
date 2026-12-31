"""Draw demo.json as the GIFs and still images: python scripts/demo/render.py

Needs Pillow and the Windows fonts Consolas, Microsoft JhengHei and Segoe UI Symbol.
"""
import json
import os
import shutil
import textwrap
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COLUMNS = 80
CELL, ROW, MARGIN, SIZE = 11, 30, 40, 20
BACKGROUND, TEXT, CLOUD, LOCAL, GOOD, BAD, MUTED = (
    "#0d1117", "#e6edf3", "#79c0ff", "#d2a8ff", "#7ee787", "#ff7b72", "#8b949e")
WORDS = {
    "en": {"cloud": "cloud", "local": "local",
           "review": "Reviewed the diff: accepted, no changes",
           "label": "Replayed from a real run · actual time {time}",
           "cut": ", waiting cut", "adjusted": ", timing adjusted"},
    "zh-tw": {"cloud": "雲端", "local": "地端",
              "review": "審查 diff：接受，沒有修改",
              "label": "依實際執行紀錄重播 · 實際耗時 {time}",
              "cut": "，已剪掉等待", "adjusted": "，節奏已調整"},
}
# Milliseconds each new line stays before the next one.
PAUSE = {"prompt": 3000, "delegate": 1800, "tool": 900, "more": 900, "verify": 2200,
         "review": 2000}
HOLD = 7000


def width(text):
    return sum(2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in text)


def fit(line, columns):
    """`line` cut to `columns` screen columns, ending in … when it was cut."""
    if width(line) <= columns:
        return line
    while width(line) > columns - 1:
        line = line[:-1]
    return line + "…"


def tagged(line, tag):
    line = fit(line, COLUMNS - width(tag) - 2)
    return line + " " * (COLUMNS - width(line) - width(tag)) + tag


def screen_lines(event, words, first_local):
    kind, text = event["kind"], event["text"]
    if kind == "prompt":
        return [("> " if i == 0 else "  ") + part
                for i, part in enumerate(textwrap.wrap(text, COLUMNS - 2))] + [""]
    if kind == "delegate":
        return [tagged(f"● handdown · {text}", words["cloud"])]
    if kind == "review":
        return [tagged(f"● {words['review']}", words["cloud"])]
    if kind == "verify":
        line = f"  │ verify: {fit(text, COLUMNS - 16)}  {'✓' if event['ok'] else '✗'}"
    else:
        line = f"  │ {text}"
    return [tagged(line, words["local"]) if first_local else fit(line, COLUMNS)]


def frames(demo, lang):
    """(screen lines, milliseconds) for each step; the last one carries the label."""
    words = WORDS[lang]
    shown, result, first_local = [], [], True
    for event in demo["events"]:
        local = event["actor"] == "local"
        shown = shown + screen_lines(event, words, local and first_local)
        first_local = first_local and not local
        result.append((shown, PAUSE[event["kind"]]))
    total = sum(ms for _, ms in result) + HOLD
    scale = min(1, 30000 / total)
    result = [(lines, int(ms * scale)) for lines, ms in result]
    hold = int(HOLD * scale)
    seconds = demo["total_seconds"]
    cut = seconds * 1000 > sum(ms for _, ms in result) + hold
    label = words["label"].format(time=f"{seconds // 60}:{seconds % 60:02d}")
    label += words["cut" if cut else "adjusted"]
    result.append((shown + ["", label], hold))
    return result


def font(name):
    from PIL import ImageFont

    path = Path(os.environ.get("WINDIR", "C:/Windows")) / "Fonts" / name
    if not path.is_file():
        raise RuntimeError(f"font not found: {path}")
    return ImageFont.truetype(str(path), SIZE)


def colour(line):
    if line.startswith(">"):
        return TEXT
    if line.startswith("●"):
        return CLOUD
    if line.startswith("  │"):
        return LOCAL
    if line.startswith("  "):
        return TEXT
    return MUTED


def draw(lines, rows):
    from PIL import Image, ImageDraw

    mono, wide, symbol = font("consola.ttf"), font("msjh.ttc"), font("seguisym.ttf")
    image = Image.new("RGB", (COLUMNS * CELL + 2 * MARGIN, rows * ROW + 2 * MARGIN), BACKGROUND)
    pen = ImageDraw.Draw(image)
    for row, line in enumerate(lines):
        column = 0
        for char in line:
            double = width(char) == 2
            face = wide if double else symbol if char in "●✓✗" else mono
            fill = GOOD if char == "✓" else BAD if char == "✗" else colour(line)
            # "ls" puts every font on the same baseline.
            pen.text((MARGIN + column * CELL, MARGIN + row * ROW + SIZE), char,
                     font=face, fill=fill, anchor="ls")
            column += 2 if double else 1
    return image


def main():
    demo = json.loads((HERE / "demo.json").read_text(encoding="utf-8"))
    out, site = ROOT / "assets" / "demo", ROOT / "website" / "public" / "demo"
    out.mkdir(parents=True, exist_ok=True)
    site.mkdir(parents=True, exist_ok=True)
    for lang, suffix in (("en", ""), ("zh-tw", ".zh-TW")):
        shown = frames(demo, lang)
        rows = len(shown[-1][0])
        images = [draw(lines, rows) for lines, _ in shown]
        gif, poster = out / f"demo{suffix}.gif", out / f"demo-poster{suffix}.png"
        images[0].save(gif, save_all=True, append_images=images[1:],
                       duration=[ms for _, ms in shown], loop=0, optimize=True)
        images[-1].save(poster, optimize=True)
        for path in (gif, poster):
            shutil.copyfile(path, site / path.name)
            print(path.relative_to(ROOT), images[-1].size, path.stat().st_size,
                  sum(ms for _, ms in shown))


if __name__ == "__main__":
    main()
