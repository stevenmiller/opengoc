# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the captive object fill `Captive_fill` 0x4A6C60 (on a fresh 0x4A69F0 object) on the real save
"Week 25.011" (crates/sim/tests/captive_golden.rs).

    python -I tools/captivecases.py gen > crates/sim/tests/captive_cases/cases.txt
    python -I tools/captivecases.py spec crates/sim/tests/captive_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 12 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/captivecases.py golden emu.txt > crates/sim/tests/captive_cases/golden.txt

Case line: NAME victim=<id> g=<gang byte> b9d=<victim +0x9D> seed=<hex>
The object is built at 0x30000000 (ctor 0x4A69F0 as a "pre" call), then 0x4A6C60(victim, g). Reads: list +0xC count
(+0x18) and the game ids (+0x40) of its first 12 values, list +0x2C count (+0x38) and its first 8 positions (6 bytes).
"""
import random
import sys

OBJ = 0x30000000
VICTIMS = [0x19D1, 0x12B3, 0x14D2, 0x16CE, 0x1A7C, 0x1659, 0x1316, 0x1E4A]
NA, NB = 12, 8


def gen():
    rng = random.Random(0x4A6C60)
    out = []
    k = 0
    for v in VICTIMS:
        for b9d in (rng.choice([0, 7, 8, 0x17]), rng.choice([0x30, 0x50, 0x64]), rng.choice([0x80, 0xC8, 0xFF])):
            g = rng.randrange(4)
            out.append("cap_%d victim=%x g=%d b9d=%d seed=%x" % (k, v, g, b9d, rng.randrange(1 << 31)))
            k += 1
    return "\n".join(out)


def parse(line):
    t = line.split()
    return t[0], dict(x.split("=", 1) for x in t[1:])


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let o #%x" % OBJ, "pre 4a69f0 $o", "w @%s+9d %x 1" % (kv["victim"], int(kv["b9d"])),
                "seed %s" % kv["seed"], "func 4a6c60", "this $o", "arg @%s" % kv["victim"], "arg %x" % int(kv["g"]),
                "read $o+18 4", "read $o+38 4", "read $o+54 2"]
        for i in range(NA):
            out.append("read $o+c*%s*+40 4" % ("+4*" * i))
        for i in range(NB):
            out.append("read $o+2c*%s* 6" % ("+4*" * i))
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
