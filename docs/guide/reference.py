# SPDX-License-Identifier: GPL-3.0-or-later
"""Reuse the player reference and fail the build on unexpected registry edits."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def switches():
    src = (ROOT / "crates/fix_registry/src/lib.rs").read_text(encoding="utf8")
    entries = src.split("pub const FIXES: &[Fix] = &[", 1)[1].split("];", 1)[0]
    seen = set()
    groups = {}
    for line in entries.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        match = re.fullmatch(
            r'(on|optional|experimental|extra|rule)\((?:(true|false), )?'
            r'"(\w+)", (\w+), "([^"]+)"\)(\.hidden\(\))?,', line)
        if not match or match[3] in seen:
            raise ValueError(f"Review registry entry: {line}")
        kind, flag, key, area, note, hidden = match.groups()
        seen.add(key)
        title = re.search(r'Group::' + area + r' => "([^"]+)"', src)[1]
        default = "On" if kind == "on" or flag == "true" else "Off"
        category = "Recommended" if kind == "on" else kind.title()
        if hidden:
            category += " (hidden)"
        note = re.sub(r" \(by [^)]+\)", "", note)
        groups.setdefault(title, []).append(f"| {key} | {category} | {default} | {note} |")
    for title, rows in groups.items():
        yield f"\n## {title}\n\n| ID | Group | Default | Effect when on |\n|---|---|---|---|"
        yield from rows
        yield "\n> Source: fix_registry, FIXES.\n"


def on_page_markdown(markdown, page, **kwargs):
    # "> Source:" lines tell maintainers where a fact comes from. Readers don't need them.
    return re.sub(r"(?m)^> Source:.*\n?", "", with_references(markdown, page))


def with_references(markdown, page):
    if page.file.src_uri == "options.md":
        markdown += "\n" + "\n".join(switches())
    if page.file.src_uri in {"orders.md", "hoods.md", "options.md"}:
        doc, columns = {
            "orders.md": ("order-skills", 4),
            "hoods.md": ("order-skills", 3),
            "options.md": ("game-rules", 6),
        }[page.file.src_uri]
        lines = (ROOT / f"docs/player/{doc}.md").read_text(encoding="utf8").splitlines()
        rows = [s for s in lines if s.startswith("|") and s.count("|") == columns + 1]
        if len(rows) != {4: 47, 3: 13, 6: 6}[columns]:
            raise ValueError(f"Review updated {doc} table")
        return markdown.replace("<!-- reference -->", "\n".join(rows))
    return markdown
