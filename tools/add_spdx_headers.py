#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Add an SPDX licence header to the source files of a tree.

    python tools/add_spdx_headers.py TREE [--check]

Run it on the PUBLIC EXPORT tree (the output of tools/make_public_tree.py), never on the development repository: a
header on every file would conflict with every lane's work. A file that already has a `SPDX-License-Identifier` line
in its first 5 lines is left alone. Rust, Python, PowerShell and Java files get a `//` or `#` comment line; other files
are not touched. With --check nothing is written: the exit code is 1 when a file lacks the header (the release gate).

The identifier is GPL-3.0-or-later, the licence chosen on 2026-11-25 (LICENSE). Parts that come from the original Rust
implementation by Evilfreud keep their MIT notice in LICENSES/MIT-original-source.txt; the header here is the
combined work's licence.
"""
import os
import sys

ID = "GPL-3.0-or-later"
STYLE = {".rs": "//", ".java": "//", ".py": "#", ".ps1": "#"}
SKIP_DIRS = {".git", "target", "target-mods", "node_modules"}


def header_for(ext):
    return "%s SPDX-License-Identifier: %s\n" % (STYLE[ext], ID)


def has_header(text):
    return any("SPDX-License-Identifier" in l for l in text.splitlines()[:5])


def process(path, check):
    ext = os.path.splitext(path)[1].lower()
    if ext not in STYLE:
        return None
    with open(path, "rb") as f:
        raw = f.read()
    text = raw.decode("utf-8", "replace")
    if has_header(text):
        return None
    if check:
        return path
    nl = "\r\n" if "\r\n" in text[:2000] else "\n"
    h = header_for(ext).replace("\n", nl)
    # keep a shebang or an encoding line first
    lines = text.split(nl)
    at = 1 if lines and lines[0].startswith("#!") else 0
    lines.insert(at, h.rstrip("\r\n"))
    with open(path, "wb") as f:
        f.write(nl.join(lines).encode("utf-8"))
    return path


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    tree, check = argv[0], "--check" in argv
    if os.path.isdir(os.path.join(tree, ".git")):
        print("refusing: %s is a git work tree (run this on the export tree, not on a development checkout)" % tree)
        return 2
    changed = []
    for root, dirs, files in os.walk(tree):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        for name in files:
            r = process(os.path.join(root, name), check)
            if r:
                changed.append(r)
    print("%s: %d file(s) %s" % ("missing the header" if check else "headed", len(changed), "lack it" if check else "updated"))
    return 1 if (check and changed) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
