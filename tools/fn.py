# SPDX-License-Identifier: GPL-3.0-or-later
"""Print functions from the exported pseudo-C (re/notes/decomp/all, made by ExportAll.java).

    python -I tools/fn.py FUN_0046e7d0 [more ...]     by name, by hex address (0x46e7d0 / 46e7d0), thunk_ names ok
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ALL = os.path.join(ROOT, "re", "notes", "decomp", "all")


def find(key):
    key = key.lower().replace("thunk_", "")
    m = re.fullmatch(r"(?:0x|fun_)?([0-9a-f]{5,8})", key)
    addr = int(m.group(1), 16) if m else None
    for f in sorted(os.listdir(ALL)):
        start = int(f[2:10], 16)
        if addr is not None and not (start <= addr < start + 0x10000):
            continue
        text = open(os.path.join(ALL, f), encoding="latin-1").read()
        for part in text.split("// ==== ")[1:]:
            head = part.split("\n", 1)[0]
            name, at = head.split(" @ ")
            if (addr is not None and int(at, 16) == addr) or name.lower() == key:
                return "// " + part
    return None


if __name__ == "__main__":
    for k in sys.argv[1:]:
        print(find(k) or "not found: " + k)
