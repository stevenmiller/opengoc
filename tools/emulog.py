# SPDX-License-Identifier: GPL-3.0-or-later
"""Summarise an EmuCall/EmuLoad read log as a compact grammar of the file format.

    python -I tools/emulog.py re/extract/emu_locations.tsv [file-or-chunk-filter] [--raw N]

For each file (EmuCall) or chunk (EmuLoad): bytes consumed vs. file size, then the sequence of reads as
"size@caller" tokens with repeats folded: a repeating block of tokens is printed once with "x<count>".
"""
import collections
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load(path):
    rows = [l.rstrip("\n").split("\t") for l in open(path, encoding="latin-1")]
    head, rows = rows[0], rows[1:]
    return head, rows


def fold(tokens, max_block=24):
    """Greedy folding of repeated blocks: returns list of (block tuple, count)."""
    out = []
    i = 0
    n = len(tokens)
    while i < n:
        best = (1, 1)  # block len, count
        for L in range(1, max_block + 1):
            if i + 2 * L > n:
                break
            blk = tokens[i:i + L]
            c = 1
            while tokens[i + c * L:i + (c + 1) * L] == blk:
                c += 1
            if c > 1 and c * L > best[0] * best[1]:
                best = (L, c)
        L, c = best
        out.append((tuple(tokens[i:i + L]), c))
        i += L * c
    # second pass: fold repeated (block, count) groups of folded items
    return out


def show(folded, indent="  "):
    for blk, c in folded:
        s = " ".join(blk)
        print(indent + (s if c == 1 else "[%s] x%d" % (s, c)))


def main():
    path = sys.argv[1]
    filt = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else None
    head, rows = load(path)
    if head[0] == "op":  # EmuCall log
        key = lambda r: r[1]
        tok = lambda r: ("%s@%s" % (r[3], r[7])) if r[0] == "read" else ("%s(%s)@%s" % (r[0], r[3], r[7]))
        pos = lambda r: (int(r[2]), int(r[3] or 0) if r[0] == "read" else 0)
    else:  # EmuLoad log: chunk, chunk_off, size, dest, alloc, alloc_off, caller
        key = lambda r: "chunk %s" % r[0]
        tok = lambda r: "%s@%s" % (r[2], r[6])
        pos = lambda r: (int(r[1]), int(r[2]))
    groups = collections.OrderedDict()
    for r in rows:
        groups.setdefault(key(r), []).append(r)
    for k, rs in groups.items():
        if filt and filt.lower() not in k.lower():
            continue
        end = max(p + n for p, n in map(pos, rs))
        size = ""
        if head[0] == "op":
            f = os.path.join(ROOT, "re", "original", k.replace("\\", os.sep))
            if os.path.exists(f):
                size = " of %d" % os.path.getsize(f)
        print("%s: %d ops, read up to byte %d%s" % (k, len(rs), end, size))
        show(fold([tok(r) for r in rs]))


if __name__ == "__main__":
    main()
