# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the gangster's drive: Gangster_walk_to_target 0x4C5810 and Gangster_drive 0x4C5940 (slot +0xE8)
on the real save "Week 25.011" (crates/sim/tests/gangster_drive_golden.rs; helper run9_drive).

    python -I tools/drivecases.py gen > crates/sim/tests/gangster_drive_cases/cases.txt
    python -I tools/drivecases.py spec crates/sim/tests/gangster_drive_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 11 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/drivecases.py golden emu.txt > crates/sim/tests/gangster_drive_cases/golden.txt

Case line: NAME func=<4c5810|4c5940> me=<id> car=<id> squad=<id,...|-> seed=<hex> pos=x,y incar=<0|1>
The gangster gets a new order object (ctor 0x568670 at 0x30000000) of type 0 with target (x, y, 0x30, 0x30) as his
current order +0x54 and the car as +0x154; the squad hoods are appended to his list +0x114 (List_append_unique
0x435ED0). incar=1: a fabricated vehicle goal (kind 10, phase 2, the car) at 0x30002000 is the only goal of the
order (Person_in_car is true: the car goes to the place, Vehicle_go_to 0x617010). 0x4C5940 gets the order's target
+0x14 as its place (as 0x4C5810 passes it). Golden: the "case" line, the goal lists of him and of the squad, the
car's door cursor +0x24 and destination +0x12C.
"""
import random
import sys

ORDER = 0x30000000
ITEM = 0x30001000
GOAL = 0x30002000
# (gangster, squad)
ME = [(0x1316, []), (0x19D1, [0x16CE, 0x14D2]), (0x12B3, [0x1A7C]), (0x1316, [0x15E6])]
CARS = [0x829, 0x82D, 0x835, 0x821]
FAR = [(90, 118), (95, 33), (119, 96), (58, 100), (103, 104), (139, 103), (110, 28)]
NEAR = [(80, 80), (77, 86), (87, 81), (76, 92), (82, 87)]


def gen():
    rng = random.Random(0x4C5940)
    lines = []
    k = 0

    def add(func, me, squad, car, pos, incar=0):
        nonlocal k
        lines.append("drv_%d func=%s me=%x car=%x squad=%s seed=%x pos=%d,%d incar=%d" % (
            k, func, me, car, ",".join("%x" % s for s in squad) or "-", rng.randrange(1 << 31), pos[0], pos[1], incar))
        k += 1

    for me, squad in ME:
        for car in CARS:
            add("4c5940", me, squad, car, rng.choice(FAR))
        add("4c5940", me, squad, rng.choice(CARS), rng.choice(NEAR))
        for _ in range(2):
            add("4c5810", me, squad, rng.choice(CARS), rng.choice(FAR))
            add("4c5810", me, squad, rng.choice(CARS), rng.choice(NEAR))
        add("4c5940", me, squad, rng.choice(CARS), rng.choice(FAR), incar=1)
    return "\n".join(lines)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        x, y = (int(v) for v in kv["pos"].split(","))
        out += ["case " + name, "let me @%s" % kv["me"], "let car @%s" % kv["car"], "let o #%x" % ORDER,
                "pre 568670 $o",
                "w $o+10 0 1", "w $o+c 0 2", "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1", "w $o+19 30 1",
                "w $me+54 $o 4", "w $me+154 $car 4"]
        squad = [] if kv["squad"] == "-" else kv["squad"].split(",")
        for s in squad:
            out += ["w #%x @%s 4" % (ITEM, s), "pre 435ed0 $me+114 #%x" % ITEM]
        if kv["incar"] == "1":
            out += ["fill #%x %s" % (GOAL, "00" * 0x28), "w #%x 0a 1" % (GOAL + 5), "w #%x $car 4" % (GOAL + 8),
                    "w #%x 2 1" % (GOAL + 0xC), "w $o+58 1 2", "w $o+5c #%x 4" % GOAL, "w $o+60 #%x 4" % GOAL]
        out.append("seed %s" % kv["seed"])
        out += ["func %s" % kv["func"], "this $me"]
        if kv["func"] == "4c5940":
            out.append("arg $o+14")
        out += ["goals me $me+54*+54 400"]
        for s in squad:
            out.append("goals @%s @%s+54*+54 400" % (s, s))
        out += ["read $car+24 1", "read $car+12c 6"]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ", "error ")):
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
