#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Check local Markdown links and explicit tools/... references in repository Markdown files.

    python tools/check_docs.py [--root .] [--files docs/PROGRESS.md ...]

External URLs, anchors, and angle-bracket placeholders are not filesystem paths. Markdown links are resolved relative
 to their document (or from repository root when prefixed by docs/, tools/, or crates/). Code/prose references under
tools/ are checked from repository root, including shell commands.
"""
from __future__ import annotations

import argparse
import glob
import pathlib
import re
import subprocess
import sys
import urllib.parse

LINK = re.compile(r"!?\[[^\]]*\]\(\s*(<[^>]+>|[^\s)]+)(?:\s+[^)]*)?\)")
REFERENCE = re.compile(r"^\s*\[[^\]]+\]:\s*(<[^>]+>|\S+)", re.MULTILINE)
TOOL_PATH = re.compile(r"(?<![\w])tools/[A-Za-z0-9_./*?{}-]+")
FENCE = re.compile(r"```.*?```|~~~.*?~~~", re.DOTALL)
TRAILING = ".,;:!?)]}"
ROOTED = ("docs/", "tools/", "crates/")


def tracked_markdown(root: pathlib.Path) -> list[pathlib.Path]:
    try:
        names = subprocess.check_output(
            ["git", "-C", str(root), "ls-files", "--cached", "--others", "--exclude-standard", "--", "*.md", "**/*.md"],
            text=True,
        ).splitlines()
    except (OSError, subprocess.CalledProcessError):
        names = [str(p.relative_to(root)) for p in root.rglob("*.md") if ".git" not in p.parts]
    return sorted({(root / n).resolve() for n in names if (root / n).is_file()})


def clean_target(raw: str) -> str:
    raw = raw.strip()
    if raw.startswith("<") and raw.endswith(">"):
        raw = raw[1:-1]
    raw = urllib.parse.unquote(raw)
    return raw.split("#", 1)[0].split("?", 1)[0]


def local_link_path(root: pathlib.Path, doc: pathlib.Path, raw: str) -> pathlib.Path | None:
    target = clean_target(raw)
    if not target or target.startswith("#") or re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", target):
        return None
    if target.startswith("\\\\") or re.match(r"^[A-Za-z]:[\\/]", target):
        return None
    if "<" in target or ">" in target or "..." in target:
        return None
    path = pathlib.Path(target.replace("\\", "/"))
    if path.is_absolute():
        return None
    base = root if target.startswith(ROOTED) else doc.parent
    return (base / path).resolve()


def exists_or_glob(path: pathlib.Path, root: pathlib.Path) -> bool:
    try:
        path.relative_to(root)
    except ValueError:
        return False
    if path.exists():
        return True
    pattern = str(path)
    if any(ch in pattern for ch in "*?["):
        return bool(glob.glob(pattern, recursive=False))
    return False


def check(root: pathlib.Path, docs: list[pathlib.Path]) -> list[str]:
    findings: list[str] = []
    checked_links = checked_tools = 0
    for doc in docs:
        try:
            text = doc.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            findings.append(f"{doc.relative_to(root)}: cannot read ({exc})")
            continue
        visible = FENCE.sub("", text)
        links = [(m.start(), m.group(1)) for m in LINK.finditer(visible)]
        links += [(m.start(), m.group(1)) for m in REFERENCE.finditer(visible)]
        for offset, raw in links:
            target = local_link_path(root, doc, raw)
            if target is None:
                continue
            checked_links += 1
            if not exists_or_glob(target, root):
                line = visible.count("\n", 0, offset) + 1
                findings.append(f"{doc.relative_to(root)}:{line}: broken Markdown link -> {raw}")

        for match in TOOL_PATH.finditer(text):
            raw = match.group(0).rstrip(TRAILING)
            if raw in {"tools/...", "tools/*"} or "<" in raw:
                continue
            target = (root / raw).resolve()
            checked_tools += 1
            if not exists_or_glob(target, root):
                line = text.count("\n", 0, match.start()) + 1
                findings.append(f"{doc.relative_to(root)}:{line}: missing tool path -> {raw}")
    print(f"check_docs: {len(docs)} Markdown file(s), {checked_links} local link(s), {checked_tools} tool path(s)")
    for finding in findings:
        print(f"check_docs: {finding}")
    print(f"check_docs: {'FAILED' if findings else 'OK'} ({len(findings)} finding(s))")
    return findings


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root (default: current directory)")
    parser.add_argument("--files", nargs="*", help="check only these repository-relative Markdown files")
    args = parser.parse_args(argv)
    root = pathlib.Path(args.root).resolve()
    docs = [(root / name).resolve() for name in args.files] if args.files is not None else tracked_markdown(root)
    bad = [p for p in docs if not p.is_file() or not p.is_relative_to(root)]
    if bad:
        for path in bad:
            print(f"check_docs: not a repository Markdown file: {path}")
        return 2
    return 1 if check(root, docs) else 0


if __name__ == "__main__":
    sys.exit(main())
