# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for slot +0xF4 "squad settled" (run 36 H): Gangster 0x4E2550 (squad +0x114), Detective 0x74AF20
(+0x98), FBI leader 0x5878C0 (+0x94) on the real save "Week 25.011" (EmuSteps.java), test
crates/sim/tests/run36_squad_settled.rs (`sim::tick::tail::squad_settled`).

    python -I tools/settledcases.py gen > crates/sim/tests/run36_squad_settled/cases.txt
    python -I tools/settledcases.py spec crates/sim/tests/run36_squad_settled/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 16 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/settledcases.py golden emu.txt > crates/sim/tests/run36_squad_settled/golden.txt

Case line: NAME fn=<hex> me=<id> list=<hex offset> pos=x,y,sx,sy sq=<id>:x,y,sx,sy/...  ('-' = no member added)
The person is placed at pos (+4 / +6 / +8 / +9); each sq person is placed and appended to his list (List_append_unique
0x435ED0); the members the save already has keep their positions. The return value is printed through a byte ramp
written at address 0 ("read $eax 1" reads byte eax = eax, the function returns 0 or 1).
"""
import random
import sys

ITEM = 0x30200000
# (fn, person, list offset)
WHO = [("4e2550", 0x12B3, 0x114), ("4e2550", 0x1316, 0x114), ("4e2550", 0x19D1, 0x114), ("74af20", 0x10B5, 0x98)]
MEMBERS = [0x12B6, 0x12B7, 0x12B8, 0x12B9, 0x1D50, 0x1E4A]
# street tiles near pavement (Week 25.011, run 36 F pavement_probe) and building tiles
STREET = [(77, 90), (86, 90), (71, 97), (77, 91), (86, 91), (78, 90), (85, 90)]
BUILD = [(76, 76), (77, 76), (78, 87), (77, 86), (87, 81)]


def rpos(rng, build_bias):
    x, y = rng.choice(BUILD if rng.random() < build_bias else STREET)
    return "%d,%d,%d,%d" % (x, y, rng.randrange(96), rng.randrange(96))


def gen():
    rng = random.Random(0x4E2550)
    lines = []
    for k in range(48):
        fn, me, lo = WHO[k % len(WHO)]
        bias = rng.choice([0.0, 0.5, 1.0])
        n = rng.randrange(4)
        sq = rng.sample(MEMBERS, n)
        s = "/".join("%x:%s" % (m, rpos(rng, bias)) for m in sq) or "-"
        lines.append("st_%d fn=%s me=%x list=%x pos=%s sq=%s" % (k, fn, me, lo, rpos(rng, bias), s))
    return "\n".join(lines)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def place(who, pos):
    x, y, sx, sy = (int(v) for v in pos.split(","))
    return ["w %s+4 %x 2" % (who, x), "w %s+6 %x 2" % (who, y), "w %s+8 %x 1" % (who, sx), "w %s+9 %x 1" % (who, sy)]


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        lo = int(kv["list"], 16)
        out += ["case " + name, "let me @%s" % kv["me"], "fill #0 %s" % bytes(range(256)).hex()]
        out += place("$me", kv["pos"])
        if kv["sq"] != "-":
            for i, s in enumerate(kv["sq"].split("/")):
                mid, pos = s.split(":")
                out += place("@" + mid, pos)
                out += ["w #%x @%s 4" % (ITEM + 0x10 * i, mid), "pre 435ed0 $me+%x #%x" % (lo, ITEM + 0x10 * i)]
        out += ["func " + kv["fn"], "this $me", "read $eax 1", "end"]
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ")):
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
