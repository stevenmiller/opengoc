# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 M: which functions an emulator coverage run (CovMarker.java, COV_OUT tsv) reached that no Rust source names.

    python -I tools/covcheck.py <crates dir> <cov.tsv> [<cov.tsv> ...]

"Named in Rust" = the entry address appears as 0x...... (any case, 6 hex digits) anywhere in crates/**/*.rs (as
docs/systems/stubs_run34.md). Prints per file: called / unnamed counts, then the unnamed functions (entry, calls per
file, Ghidra name), most calls first.
"""
import os
import re
import sys


def rust_names(root):
    seen = set()
    for d, _, fs in os.walk(root):
        if "target" in d.split(os.sep):
            continue
        for f in fs:
            if f.endswith(".rs"):
                for m in re.finditer(r"0x([0-9A-Fa-f]{6})\b", open(os.path.join(d, f), encoding="utf-8", errors="replace").read()):
                    seen.add(int(m.group(1), 16))
    return seen


def main():
    root, files = sys.argv[1], sys.argv[2:]
    named = rust_names(root)
    rows = {}
    for k, p in enumerate(files):
        n = u = 0
        for line in open(p):
            t = line.rstrip("\n").split("\t")
            if len(t) < 3:
                continue
            a, c, name = int(t[0], 16), int(t[1]), t[2]
            n += 1
            if a not in named:
                u += 1
                r = rows.setdefault(a, [name, [0] * len(files)])
                r[1][k] = c
        print("# %s: %d called, %d not named in Rust" % (os.path.basename(p), n, u))
    for a, (name, cs) in sorted(rows.items(), key=lambda x: -max(x[1][1])):
        print("%06x\t%s\t%s" % (a, "\t".join(str(c) for c in cs), name))


if __name__ == "__main__":
    main()
