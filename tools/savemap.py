# SPDX-License-Identifier: GPL-3.0-or-later
"""Turn an EmuLoad log (+ .allocs.tsv) into a per-chunk field map of the save format.

    python -I tools/savemap.py re/extract/emu_week25.tsv [chunk] > out.txt

Every read becomes a token "size>where" with where =
    G+off        the game object (allocation 0, the loader's `this`)
    A<site>+off  an object allocated at return address <site> (i.e. its type), field offset
    S            a local/stack variable (a count or temporary that the loader reads first)
    D<addr>      a global
Repeated runs of tokens are folded as in emulog.py, so arrays of objects show up as "[...] xN".
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from emulog import fold, show  # noqa: E402


def main():
    log = sys.argv[1]
    only = sys.argv[2] if len(sys.argv) > 2 else None
    allocs = {}
    for line in open(log + ".allocs.tsv"):
        f = line.rstrip("\n").split("\t")
        if f[0] != "id":
            allocs[f[0]] = f[3]
    chunks = {}
    for line in open(log):
        f = line.rstrip("\n").split("\t")
        if f[0] == "chunk":
            continue
        chunk, off, size, dest, alloc, aoff = f[0], int(f[1]), f[2], int(f[3], 16), f[4], f[5]
        if alloc == "0":
            where = "G+" + aoff
        elif alloc not in ("-", "FAIL"):
            where = "A%s+%s" % (allocs.get(alloc, "?"), aoff)
        elif 0x0FE00000 <= dest < 0x0FF00000:
            where = "S"
        else:
            where = "D%x" % dest
        chunks.setdefault(chunk, []).append((off, size + ">" + where))
    for c in sorted(chunks, key=int):
        if only is not None and c != only:
            continue
        rows = chunks[c]
        end = max(o + int(t.split(">")[0]) for o, t in rows)
        print("chunk %s: %d reads, up to byte %d" % (c, len(rows), end))
        show(fold([t for _, t in rows], max_block=40))
        print()


if __name__ == "__main__":
    main()
