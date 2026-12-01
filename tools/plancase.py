# SPDX-License-Identifier: GPL-3.0-or-later
r"""Order_plan 0x568870 double plans (run 29 piece H): emulator specs for EmuPlanScan.java (EmuMarker.java plus the
"J" Order_plan probe), on real saves.

    python -I tools/plancase.py scan <ticks> > <spec>     whole Game_tick 0x663EF0 runs, <ticks> in a row
    tools\ghidra.ps1 -Proj 16 EmuPlanScan.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin trig plan > scan.txt

Every case gets the fake people animation table of tools/markercase.py at game +0x858 (8 directions x 6 frames,
STEP sub-units per frame). The "J" lines (option "plan") name every Order_plan call on an order whose +0x50 is already 1 (the
order's goals are cleared first), with the caller chain.
"""
import struct
import sys

ANIM = 0x30400000
STEP = 4


def anim_table():
    dirs, steps_at = ANIM + 0x1000, ANIM + 0x2000
    return ["fill #%x %s" % (ANIM, ("00000000" "08000000" + struct.pack("<I", dirs).hex()) * 256),
            "fill #%x %s" % (dirs, ("00000000" "06000000" "00000000" + struct.pack("<I", steps_at).hex()) * 8),
            "fill #%x %s" % (steps_at, ("%02x" % STEP) * 6 + "0000"), "w g+858 #%x 4" % ANIM]


def scan(ticks):
    out = ["case scan%d" % ticks] + anim_table()
    out += ["pre 663ef0 g"] * (ticks - 1)
    out += ["func 663ef0", "this g", "read #79d59c 4", "end"]
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "scan":
        print(scan(int(sys.argv[2])))
