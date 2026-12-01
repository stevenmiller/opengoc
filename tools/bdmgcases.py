# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for damaged buildings (crates/sim/tests/building_damage_golden.rs): tile slot +0x84 of every
building class and whole slot +0xD0 calls on real tiles of "Week 25.011" (EmuSteps.java loads the save once and
puts the memory back before every case).

    python -I tools/bdmgcases.py gen > crates/sim/tests/building_damage_cases/cases.txt
    python -I tools/bdmgcases.py spec crates/sim/tests/building_damage_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 17 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/bdmgcases.py golden emu.txt > crates/sim/tests/building_damage_cases/golden.txt

Case line: NAME mode=<slot|d0> func=<hex> x=X y=Y impact=I att=<game id hex|0> seed=<hex>
  slot: this = the tile at (x, y), func = its slot +0x84; d0: func = its slot +0xD0. Both get (impact, attacker).
Reads (after the call, every tile of the block of (x, y), named t<k>, k = (y % 5) * 5 + x % 5): +8, +0x34 (2),
+0x38 (4), +0x3C, +0x44 / +0x48 / +0x4C (4), +0x54 (1), +0x56 (2), +0x60 / +0x6C / +0x70 (4).
"""
import random
import sys

GANGSTER = 0x1316  # a gangster 0x1C of gang 0x12AE (ordstepcases.py)

# (name, x, y, slot +0x84, slot +0xD0) from list_tiles (building_damage_golden.rs)
TILES = [
    ("k1g", 17, 42, 0x525570, 0x524820),      # kind 1, gang controller (draw)
    ("k1p", 27, 67, 0x525570, 0x524820),      # kind 1, a person on it
    ("k3", 28, 13, 0x627F90, 0x627700),       # kind 3 anchor, no controller
    ("k3g", 41, 33, 0x627F90, 0x627700),      # kind 3 anchor, gang controller
    ("k3h", 173, 8, 0x627F90, 0x627700),      # kind 3 anchor, gangster controller
    ("k3a", 176, 6, 0x627F90, 0x627700),      # kind 3 anchor with linked parts
    ("k3p", 177, 6, 0x525570, 0x6B7B50),      # its part
    ("k3c", 101, 62, 0x627F90, 0x627700),     # kind 3 anchor, no controller
    ("k9", 51, 37, 0x627F90, 0x58ED30),       # kind 9 anchor
    ("k9g", 8, 57, 0x627F90, 0x58ED30),       # kind 9 anchor, gang controller
    ("k2", 102, 62, 0x6EE290, 0x524820),      # kind 2
    ("k2g", 157, 37, 0x6EE290, 0x524820),     # kind 2, gang controller
    ("k2c", 52, 122, 0x6EE290, 0x524820),     # kind 2
    ("k6", 191, 46, 0x52D0B0, 0x524820),      # kind 6
    ("k6h", 191, 76, 0x52D0B0, 0x524820),     # kind 6, gangster controller
    ("k7", 27, 16, 0x55EFC0, 0x524820),       # kind 7, +0x44 = 0
    ("k7b", 98, 93, 0x55EFC0, 0x524820),      # kind 7, +0x44 = 0
    ("k7s", 6, 32, 0x55EFC0, 0x524820),       # kind 7, +0x44 = 1 (0x525570)
    ("k8", 181, 26, 0x6FD9D0, 0x6FD910),      # kind 8 group
]

READS = [(0x8, 1), (0x34, 2), (0x38, 4), (0x3C, 1), (0x44, 4), (0x48, 4), (0x4C, 4), (0x54, 1), (0x56, 2), (0x60, 4),
         (0x6C, 4), (0x70, 4)]


def gen():
    rng = random.Random(0x524820)
    lines = []
    for name, x, y, f84, fd0 in TILES:
        for impact in (1, 2, 3):
            for att in (GANGSTER, 0):
                lines.append("s_%s_%d_%s mode=slot func=%x x=%d y=%d impact=%d att=%x seed=%x" % (
                    name, impact, "h" if att else "n", f84, x, y, impact, att, rng.randrange(1 << 31)))
    for name, x, y, f84, fd0 in TILES:
        for impact in (1, 2, 3):
            lines.append("d_%s_%d mode=d0 func=%x x=%d y=%d impact=%d att=%x seed=%x" % (
                name, impact, fd0, x, y, impact, GANGSTER, rng.randrange(1 << 31)))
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
        x, y = int(kv["x"]), int(kv["y"])
        out.append("case " + name)
        bx, by = x // 5 * 5, y // 5 * 5
        for k in range(25):
            out.append("tile t%d %d %d" % (k, bx + k % 5, by + k // 5))
        me = "t%d" % ((y % 5) * 5 + x % 5)
        out += ["seed " + kv["seed"], "func " + kv["func"], "this $" + me, "arg %x" % int(kv["impact"]),
                "arg " + ("@" + kv["att"] if kv["att"] != "0" else "0")]
        tiles = range(25) if kv["mode"] == "d0" else [(y % 5) * 5 + x % 5]
        for k in tiles:
            for off, n in READS:
                out.append("read $t%d+%x %d" % (k, off, n))
        out.append("end")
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
