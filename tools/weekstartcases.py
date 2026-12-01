# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the week start 0x48FF60 leftovers (crates/sim/tests/weekstart_golden.rs): the cars of
0x49C530 (slot +0x14, lieutenant / gangsters +0x154), the slot persons' +0xB8 / +0xBC, the pool +0x1A0 order, the
order serial 0x79D59C and the week copies +0x258 (+4 / +6, id +0x68). Save "Week 25.011", the player's six
lieutenants, seed 0x1234567 before the call.

    python -I tools/weekstartcases.py spec > <spec>
    tools\ghidra.ps1 -Proj 12 EmuSteps.java <abs>\re\original "<abs>\re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/weekstartcases.py golden emu.txt > crates/sim/tests/weekstart_cases/golden.txt

A case starts at its "pre $me+40" line (the lieutenant's id; EmuSteps prints "case" lines only for calls). Use absolute paths (run24_humanturn_handover.md: relative ones load the wrong text tables). Lists are walked by
node (`*` = data, `+4*` = next); reads past the end of a list print "error" lines, which the golden keeps out.
"""
import sys

PRE_SEED = 0x1234567
LTS = [0x1864, 0x17EC, 0x195B, 0x1A91, 0x1B62, 0x1337]
SLOTS = 12
POOL = 40
GANGSTERS = 12
CARS = 8
COPIES = 24


def node(head, k):
    return head + "*" + "+4*" * k


def spec():
    out = ["limit 120"]
    for k, lt in enumerate(LTS):
        out += ["case ws_%d_%x" % (k, lt), "let me @%x" % lt, "seed %x" % PRE_SEED, "readpre $me+40 4",
                "readpre #79d59c 2", "pre 48ff60 $me", "readpre #9008e4 4", "readpre #79d59c 2", "readpre $me+240 4", "readpre $me+154 4",
                "readpre $me+154*+80 4", "readpre $me+b8 4"]
        for s in range(SLOTS):
            b = "$me+248*+%x" % (s * 0x18)
            out += ["readpre %s*+40 4" % b, "readpre %s+14 4" % b, "readpre %s+14*+80 4" % b, "readpre %s*+b8 4" % b,
                    "readpre %s*+bc 4" % b, "readpre %s*+154*+80 4" % b]
        for n in range(CARS):
            out.append("readpre %s*+80 4" % node("$me+220", n))
        for n in range(GANGSTERS):
            out += ["readpre %s*+40 4" % node("$me+1c0", n), "readpre %s*+154 4" % node("$me+1c0", n),
                    "readpre %s*+154*+80 4" % node("$me+1c0", n)]
        for n in range(POOL):
            out.append("readpre %s*+40 4" % node("$me+1a0", n))
        for n in range(COPIES):
            out += ["readpre %s*+4 4" % node("$me+258", n), "readpre %s*+68 4" % node("$me+258", n)]
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "pre ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec())
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
