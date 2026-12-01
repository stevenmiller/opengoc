# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 24 M: per-tick drive trace of the 5 export trucks (run24_exportticks set-up).

Same set-up as tools/r24_exportticks.py (Week 25.011, gang 1 ledger, liquor export of tile 191,76, seed a6395cc1),
the trig tables filled (tools/r24_trig.py), then N x GoodsLedger_tick_deliveries 0x41DFA0 for N = 1..12. Reads per truck the whole drive state: pos +4 (6),
+0x48..+0x5B, +0x60 (4), heading +0x64..+0x83, tile slots +0x84 (0x90), way-point header +0x114 (12), the first
way-point node (0x18), +0x124..+0x14B, +0x158 (4).

    python -I tools/r24_drivetrace.py [N ...] > <spec>
    tools\ghidra.ps1 -Proj 14 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Y<doors> > emu.txt
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from r24_trig import fill_lines  # noqa: E402

NS = [int(x) for x in sys.argv[1:]] or list(range(1, 13))
READS = [(4, 6), (0x48, 0x14), (0x60, 4), (0x64, 0x20), (0x84, 0x90), (0x114, 12), (0x124, 0x28), (0x158, 4)]


def case(n):
    out = ["case dt_%d" % n, "limit 1500", "tile T 191 76", "seed a6395cc1"] + fill_lines() + ["pre 41d830 g+8530 $T 0"]
    for k in range(5):
        out.append("let v%d g+8530*%s+0*+0*" % (k, "+4*" * k))
    for _ in range(n - 1):
        out.append("pre 41dfa0 g+8530")
    out += ["func 41dfa0", "this g+8530"]
    for k in range(5):
        for off, size in READS:
            out.append("read $v%d+%x %d" % (k, off, size))
        out.append("read $v%d+118*+0 24" % k)
    out.append("end")
    return out


lines = []
for n in NS:
    lines += case(n)
print("\n".join(lines))
