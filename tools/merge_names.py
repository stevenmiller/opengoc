# SPDX-License-Identifier: GPL-3.0-or-later
"""Merge re/names_<topic>.csv files into re/names.csv.

    python tools/merge_names.py re/names_a.csv re/names_b.csv ...

New addresses are appended. An address already in names.csv is skipped, unless the
topic file gives it a different name: then that file's line replaces the old one
(helpers record corrections that way) and the change is printed.
"""
import sys
from pathlib import Path

MAIN = Path(__file__).resolve().parent.parent / "re" / "names.csv"


def addr_of(line):
    s = line.strip()
    if not s or s.startswith("#"):
        return None
    try:
        return int(s.split(",", 1)[0], 16)
    except ValueError:
        return None


def main(paths):
    lines = MAIN.read_text(encoding="utf-8").splitlines()
    index = {}
    for i, line in enumerate(lines):
        a = addr_of(line)
        if a is not None:
            index[a] = i
    added = replaced = 0
    for p in paths:
        for line in Path(p).read_text(encoding="utf-8").splitlines():
            a = addr_of(line)
            if a is None:
                continue
            line = line.rstrip()
            if a in index:
                old = lines[index[a]]
                if old.split(",")[1:2] != line.split(",")[1:2]:
                    print(f"{p}: {old.split(',')[1]} -> {line.split(',')[1]} at {a:X}")
                    lines[index[a]] = line
                    replaced += 1
                continue
            index[a] = len(lines)
            lines.append(line)
            added += 1
    MAIN.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"added {added}, replaced {replaced}")


if __name__ == "__main__":
    main(sys.argv[1:])
