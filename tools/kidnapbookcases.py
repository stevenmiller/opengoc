# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the kidnap victim bookkeeping (run 22 piece P): the kidnap step 0x4D45B0 on the real save
"Week 25.011" reaching the victim's slot +0x130 (phase 1: 0x4C1140 accountant, 0x762080 lawyer, both 0x462DB0) or
+0x134 (phase 2: 0x462EF0 accountant / lawyer, 0x4E1790 gangster / lieutenant), with a car and / or a queued order
put on the victim first (crates/sim/tests/kidnap_bookkeeping_golden.rs).

    python -I tools/kidnapbookcases.py gen > crates/sim/tests/kidnap_book_cases/cases.txt
    python -I tools/kidnapbookcases.py spec crates/sim/tests/kidnap_book_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 10 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/kidnapbookcases.py golden emu.txt > crates/sim/tests/kidnap_book_cases/golden.txt

Case line: as tools/ordstepcases4.py (op=20), plus
  car=<id|0>  the car 0x1E3A (lawyer 0x12EB's +0xEC) given to the victim: an accountant's +0xAC / a lawyer's +0xEC,
              a gangster's +0x154 and his lieutenant's (+0xC0) vehicle list +0x220 (one node, the list was empty);
              0x12EB's own +0xEC is cleared when the victim is someone else
  q=<0|1>     one queued order (a fresh Order_ctor 0x568670 object, next +0x68 = 0) in the victim's list +0x88
"""
import random
import sys

ORDER = 0x30000000
QORDER = 0x30001000
NODE = 0x30002000
CAR, CAR_OWNER = 0x1E3A, 0x12EB
FUNC = 0x4D45B0
CLASS = {0x12EB: 0x1B, 0x1303: 0x1A, 0x1E4D: 0x1A, 0x1D51: 0x1B, 0x19D1: 0x1F, 0x1316: 0x1C, 0x12B3: 0x1C}


def gen():
    rng = random.Random(0x4E1790 ^ 0x462DB0)
    lines = []
    k = 0

    def add(me, gang, phase, tgt, car, q, money):
        nonlocal k
        lines.append("kb_%d op=20 me=%x gang=%x seed=%x phase=%d timer=0 flags=32 pos=86,83 intel=%d tgt=%x money=%d car=%x q=%d" % (
            k, me, gang, rng.randrange(1 << 31), phase, rng.randrange(256), tgt, money, car, q))
        k += 1

    # lawyer with his own car / accountant with the car / people for hire without: phase 1 (+0x130) and 2 (+0x134)
    for me, gang in ((0x19D1, 0x12AF), (0x12B3, 0x12AF)):
        for ph, money in ((1, 3), (2, 0)):
            add(me, gang, ph, 0x12EB, CAR, 0, money)
            add(me, gang, ph, 0x12EB, CAR, 1, money)
    for me, gang in ((0x1316, 0x12AE), (0x19D1, 0x12AF)):
        for ph, money in ((1, 3), (2, 0)):
            add(me, gang, ph, 0x1303, CAR, 0, money)
            add(me, gang, ph, 0x1303, CAR, 1, money)
            add(me, gang, ph, 0x1E4D, 0, 1, money)
            add(me, gang, ph, 0x1D51, 0, 1, money)
    # gangster / lieutenant victims (phase 2, the fist contest decides): several seeds each
    for me, gang, v in ((0x1316, 0x12AE, 0x19D1), (0x19D1, 0x12AF, 0x1316), (0x12B3, 0x12AF, 0x1316), (0x1316, 0x12AE, 0x12B3)):
        for _ in range(3):
            add(me, gang, 2, v, CAR, 1, 0)
        add(me, gang, 2, v, 0, 1, 0)
    return "\n".join(lines)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        me = int(kv["me"], 16)
        v = int(kv["tgt"], 16)
        x, y = (int(a) for a in kv["pos"].split(","))
        car = int(kv["car"], 16)
        out += ["case " + name, "let me @%x" % me, "let v @%x" % v, "let o #%x" % ORDER, "pre 568670 $o",
                "w $o+10 14 1", "w $o+c %x 2" % ((int(kv["phase"]) << 10) | int(kv["flags"])),
                "w $o+8 %x 2" % (int(kv["timer"]) & 0xFFFF), "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1",
                "w $o+19 30 1", "w $o+20 %x 4" % int(kv["money"]), "w $o+1c $v 4", "w $me+54 $o 4",
                "w $me+80 %x 1" % int(kv["intel"])]
        cls = CLASS[v]
        reads = ["$o+c 2", "$o+58 2", "$v+84 4", "$v+8c 4", "$v+94 4", "#7c0024*+30 4", "$v+54 4"]
        if car:
            # the car by its holder (the id lookup 0x664E30 does not find vehicles)
            out.append("let car @%x+ec*" % CAR_OWNER)
            if v != CAR_OWNER:
                out.append("w @%x+ec 0 4" % CAR_OWNER)
            if cls == 0x1A:
                out.append("w $v+ac $car 4")
            elif cls == 0x1C or cls == 0x1F:
                out += ["let n #%x" % NODE, "w $n $car 4", "w $n+4 0 4", "w $n+8 0 4", "w $v+154 $car 4",
                        "let lt $v+c0*", "w $lt+220 $n 4", "w $lt+224 $n 4", "w $lt+228 0 4", "w $lt+22c 1 4"]
        if cls == 0x1A:
            reads.append("$v+ac 4")
        elif cls == 0x1B:
            reads.append("$v+ec 4")
        else:
            reads += ["$v+154 4", "$v+c0 4"]
            if car:
                reads.append("$lt+22c 4")
        if kv["q"] == "1":
            out += ["let q #%x" % QORDER, "pre 568670 $q", "w $q+68 0 4", "w $v+8c $q 4", "w $v+90 0 4", "w $v+94 1 4"]
        out.append("seed %s" % kv["seed"])
        out += ["func %x" % FUNC, "this $me"]
        for r in reads:
            out.append("readpre " + r)
            out.append("read " + r)
        out.append("read $eax 1")
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ")):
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
