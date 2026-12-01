# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for Lieutenant_reschedule 0x496310 (the +0x179 reschedule of Hood1F_tick 0x496DF0) on the real
save "Week 25.011" (crates/sim/tests/reschedule_golden.rs). Each case: the week start 0x48FF60 of the lieutenant
(seed 0x1234567 before it), then a change, then the reschedule with the case seed.

    python -I tools/reschedcases.py spec > <spec>
    tools\ghidra.ps1 -Proj 17 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/reschedcases.py golden emu.txt > crates/sim/tests/reschedule_cases/golden.txt

Changes: "asis" nothing; "drop" every slot person's current order +0x54 cleared (as after a finished order);
"away" slot 0's person moved 6 tiles east (+4 += 6), as a squad gangster away from the base.
Reads per slot k (0x18 bytes at +0x248): person id +0x40, state +0xC, the current plan's id +0x68 (when one), the
person's order pointer +0x54 and type +0x10 (when one), his queue +0x88 (16 raw bytes).
"""
import sys

PRE_SEED = 0x1234567
# (lieutenant id, slot count, change, seed)
CASES = [
    (0x1864, 10, "asis", 0x2A2A2A2A),
    (0x1864, 10, "drop", 0x13579BDF),
    (0x1864, 10, "away", 0x0BADF00D),
    (0x1B62, 4, "asis", 0x2A2A2A2A),
    (0x1B62, 4, "drop", 0x13579BDF),
    (0x1B62, 4, "away", 0x0BADF00D),
    (0x195B, 4, "away", 0x7654321),
]


def spec():
    out = ["limit 120"]
    for k, (lt, n, change, seed) in enumerate(CASES):
        out += ["case rs_%d_%x_%s" % (k, lt, change), "let me @%x" % lt, "seed %x" % PRE_SEED, "pre 48ff60 $me",
                "readpre $me+240 4"]
        for s in range(n):
            out.append("let p%d $me+248*+%x*" % (s, s * 0x18))
            out += ["readpre $me+248*+%x*+40 4" % (s * 0x18), "readpre $me+248*+%x+c 1" % (s * 0x18),
                    "readpre $me+248*+%x+8*+68 4" % (s * 0x18)]
        if change == "drop":
            for s in range(n):
                out.append("w $p%d+54 0 4" % s)
        elif change == "away":
            out.append("readpre $p0+4 4")
            out.append("w $p0+4 $p0+4*+6 2")
        out += ["seed %x" % seed, "func 496310", "this $me", "read $me+240 4", "read $me+179 1"]
        for s in range(n):
            base = "$me+248*+%x" % (s * 0x18)
            out += ["read %s*+40 4" % base, "read %s+c 1" % base, "read %s+8 4" % base, "read %s+8*+68 4" % base,
                    "read %s*+54 4" % base, "read %s*+54*+10 1" % base, "read %s*+88 16" % base]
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
