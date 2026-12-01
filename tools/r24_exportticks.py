# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 24 F: emulator spec for export deliveries made at the week start and then ticked.

On "Week 25.011", gang 1's ledger (game +0x8530): 0x41D830 (liquor) with tile (191, 76) loads 5 trucks (the
export_golden case of run 23); then GoodsLedger_tick_deliveries 0x41DFA0 runs N times. Case "new_N": the free
trucks +0x23C are emptied first, so 0x41DB30 makes new trucks (Truck0C_ctor 0x605EB0).
The trig tables are filled first (tools/r24_trig.py: EmuSteps stubs their start-up init). Reads per item k (the 5 new items): the item (16 bytes), its vehicle's entity position +4 (6), +0x48..+0x50 (9),
+0x54 (4), +0x0C sprite (2), +0x12C (6), +0x13C drive plan pointer (4), +0x114 way-point list header (16).

    python -I tools/r24_exportticks.py > <spec>
    tools\ghidra.ps1 -Proj 14 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from r24_trig import fill_lines  # noqa: E402

NS = [int(x) for x in (sys.argv[1:] or ["1", "60", "300"])]


def case(name, n, empty):
    out = ["case %s" % name, "limit 1500", "tile T 191 76", "seed a6395cc1"] + fill_lines()
    if empty:
        out += ["w g+23c 0 4", "w g+240 0 4", "w g+244 0 4", "w g+248 0 4"]
    out.append("pre 41d830 g+8530 $T 0")
    # the vehicles of the 5 new items, fixed before the ticks (released items get vehicle 0)
    for k in range(5):
        out.append("let v%d g+8530*%s+0*+0*" % (k, "+4*" * k))
    for _ in range(n - 1):
        out.append("pre 41dfa0 g+8530")
    out += ["func 41dfa0", "this g+8530"]
    for k in range(5):
        out.append("read g+8530*%s+0*+0 16" % ("+4*" * k))
        for off, size in [(4, 6), (0x48, 9), (0x54, 4), (0xC, 2), (0x12C, 6), (0x13C, 4), (0x114, 16)]:
            out.append("read $v%d+%x %d" % (k, off, size))
    out.append("read g+248 4")
    out.append("end")
    return out


lines = []
for n in NS:
    lines += case("tk_%d" % n, n, False)
lines += case("new_1", 1, True)
lines += case("new_300", 300, True)
print("\n".join(lines))
