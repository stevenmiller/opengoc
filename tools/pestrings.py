# SPDX-License-Identifier: GPL-3.0-or-later
"""Dump printable ASCII strings (len >= N) from a PE file with their virtual addresses.

    python -I tools/pestrings.py <selected-executable-file> [minlen] > <private-output-file>
"""
import re
import sys

sys.path.insert(0, __file__.rsplit("\\", 1)[0].rsplit("/", 1)[0])
from peinfo import PE  # noqa: E402


def main(path, minlen=5):
    d = open(path, "rb").read()
    p = PE(d)
    pat = re.compile(rb"[\x20-\x7e\t\r\n]{%d,}" % minlen)
    for name, va, vsize, raw, rsize, _ in p.sections:
        if name in (".reloc",):
            continue
        blob = d[raw:raw + rsize]
        for m in pat.finditer(blob):
            s = m.group().decode("latin-1").replace("\r", "\\r").replace("\n", "\\n").replace("\t", "\\t")
            print("%08x %-6s %s" % (p.image_base + va + m.start(), name, s))


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 5)
