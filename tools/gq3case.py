# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for bug GQ3 (run 27 piece C): the arrest marker tick 0x521E10 with a person in life state 3 whose
id lookup (Game_object_by_id 0x664E30) finds himself, on the real save "Week 25.011"
(crates/sim/tests/run27_marker_gq3.rs).

    python -I tools/gq3case.py spec > <spec>
    tools\ghidra.ps1 -Proj 10 EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin > emu.txt
    python -I tools/gq3case.py golden emu.txt > crates/sim/tests/run27_gq3/golden.txt

The marker is made by ArrestMarker_ctor 0x5212C0 at 0x30000000 (mode 0), its people are added with its slot +8
0x521BE0 (class 0x11: List_add_unique), then the life bits +0x24 of X are set to 3 and the tick runs with a wall-clock
limit (a hang prints "case <name> TIMEOUT"). Run 29 H gave every case a fake animation table; since run 32 B EmuMarker loads the real one. X = 0x10B6 and A = 0x11D0 are live police pool policemen (class 0x11)
whose ids find themselves. Reads: done +0x1C, count +0x34, the ids +0x40 of the first two list entries.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

MK = 0x30000000
X, A = "10b6", "11d0"
CASES = [
    ("gq3_x", [X], True),       # X alone: put back once, the walk ends
    ("gq3_ax", [A, X], True),   # X behind A: GQ3?
    ("gq3_xa", [X, A], True),   # X in front of A: GQ3?
    ("gq3_ctl", [A, X], False),  # control: nobody replaced
]


def spec():
    out = ["limit 20"]
    for name, people, replaced in CASES:
        out += ["case " + name] + ["let mk #%x" % MK, "pre 5212c0 $mk"]  # run 32 B: real tables in EmuMarker
        out += ["pre 521be0 $mk @%s" % p for p in people]
        if replaced:
            out.append("wm @%s+24 c7ffffff 18000000" % X)
        out += ["readpre $mk+34 4", "func 521e10", "this $mk", "read $mk+1c 4", "read $mk+34 4", "read $mk+28**+40 4"]
        if len(people) > 1:
            out.append("read $mk+28*+4**+40 4")
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec())
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
