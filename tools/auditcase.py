# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the accountant's audit step 0x4C0780 on the real save "Week 25.011"
(crates/sim/tests/audit_step_golden.rs; EmuSteps.java loads the save once and puts the memory back before every case).

    python -I tools/auditcase.py gen > crates/sim/tests/audit_step/cases.txt
    python -I tools/auditcase.py spec crates/sim/tests/audit_step/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 17 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/auditcase.py golden emu.txt > crates/sim/tests/audit_step/golden.txt

Case line: NAME me=<accountant id> seed=<hex> phase=P timer=T flags=F pos=x,y tgt=<id|0> [mpos=x,y]
The accountant gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54: type 36, flag word
(phase << 10) | F, timer +0x08, place +0x14 (x, y, 0x30, 0x30), target +0x1C; his +0xF4 is cleared; mpos moves him
(entity +4 / +6, sub-tiles 0x30). Golden: the "case" line, "pre/read <expr> = bytes" and the goal list after.
"""
import random
import sys

ORDER = 0x30000000
# accountants (Week 25.011): 0x156D (gang 0x12AE, at its HQ (157, 37)), 0x1303 (gang 0x12B0, at (127, 147))
ACC = [0x156D, 0x1303]
# targets: own lieutenants (home = the HQ), gangsters 0x1C (0x1316 own gang 0 home (77, 77); 0x12B3 gang 1 home
# (76, 92) kind 9), a hood 0x1D (not a target), the accountant himself (0x1A)
OWN_LT = {0x156D: 0x1864, 0x1303: 0x147B}
PLACES = [(157, 37), (127, 147), (76, 76), (77, 76), (78, 87), (77, 86), (87, 81), (77, 87), (82, 87), (87, 82),
          (82, 92), (77, 77), (76, 92), (77, 92), (86, 83), (75, 75), (80, 81), (90, 84), (156, 37), (158, 38)]


def gen():
    rng = random.Random(0x4C0780)
    lines = []
    k = 0

    def add(me, phase, timer, flags, pos, tgt=0, mpos=None):
        nonlocal k
        s = "aud_%d me=%x seed=%x phase=%d timer=%d flags=%d pos=%d,%d tgt=%x" % (
            k, me, rng.randrange(1 << 31), phase, timer, flags, pos[0], pos[1], tgt)
        if mpos:
            s += " mpos=%d,%d" % mpos
        lines.append(s)
        k += 1

    for me in ACC:
        lt = OWN_LT[me]
        # phase 0: own lieutenant (at the HQ), gangsters, a hood, himself, no target; run bit 0x10
        add(me, 0, 166, 0x20, (0, 0), lt)
        add(me, 0, 166, 0x30, (0, 0), lt)
        add(me, 0, 166, 0x20, (0, 0), 0x1316)
        add(me, 0, 166, 0x20, (0, 0), 0x12B3)
        add(me, 0, 166, 0x20, (0, 0), 0x14D2)
        add(me, 0, 166, 0x20, (0, 0), me)
        add(me, 0, 166, 0x20, (0, 0), 0)
        # phase 1 at every place (street tile near / Path_straight), with and without the run bit
        for pos in PLACES:
            add(me, 1, 166, rng.choice([0x20, 0x30]), pos, lt)
        for pos in PLACES[2:10]:
            add(me, 1, 166, 0x20, pos, lt, mpos=(pos[0] + rng.choice([-1, 0, 1]), pos[1] + rng.choice([-1, 1])))
        # phase 2 at every place (tile kind 3 / 9 / 2 -> +0xF4, "Books" for the human gang)
        for pos in PLACES:
            add(me, 2, 166, 0x20, pos, lt)
        # phase 3 timers, done bits
        for t in (166, 1, 0, -3):
            add(me, 3, t, 0x20, PLACES[0], lt)
        add(me, 3, 0, 0x21, PLACES[0], lt)
        add(me, 1, 50, 0x21, PLACES[0], lt)
        add(me, 2, 50, 0x21, PLACES[0], lt)
    return "\n".join(lines)


def parse(line):
    p = line.split()
    kv = dict(a.split("=", 1) for a in p[1:])
    return p[0], kv


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        x, y = (int(v) for v in kv["pos"].split(","))
        out += ["case " + name, "let me @%s" % kv["me"], "let o #%x" % ORDER, "pre 568670 $o",
                "w $o+10 24 1", "w $o+c %x 2" % ((int(kv["phase"]) << 10) | int(kv["flags"])),
                "w $o+8 %x 2" % (int(kv["timer"]) & 0xFFFF), "w $o+14 %x 2" % (x & 0xFFFF), "w $o+16 %x 2" % (y & 0xFFFF),
                "w $o+18 30 1", "w $o+19 30 1"]
        if kv["tgt"] != "0":
            out.append("w $o+1c @%s 4" % kv["tgt"])
        out += ["w $me+54 $o 4", "w $me+f4 0 4"]
        if "mpos" in kv:
            mx, my = (int(v) for v in kv["mpos"].split(","))
            out += ["w $me+4 %x 2" % mx, "w $me+6 %x 2" % my, "w $me+8 30 1", "w $me+9 30 1"]
        out.append("seed %s" % kv["seed"])
        out += ["func 4c0780", "this $me"]
        out.append("readpre $o+1c 4")
        for r in ["$o+8 2", "$o+c 2", "$o+14 6", "$o+58 2", "$me+f4 4", "$me+54 4", "$me+4 6"]:
            out.append("readpre " + r)
            out.append("read " + r)
        out.append("goals me $o+54 6")
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
