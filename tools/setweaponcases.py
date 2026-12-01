# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 36 F: Hood_set_weapon 0x6F9970 (weapon +0xC4, sprite variant +0x60, sprite +0x0C) on the real save
"Week 25.011" in the emulator (crates/sim/tests/run36_set_weapon.rs, golden run36_set_weapon/golden.txt).

    python -I tools/setweaponcases.py gen > crates/sim/tests/run36_set_weapon/cases.txt
    python -I tools/setweaponcases.py spec crates/sim/tests/run36_set_weapon/cases.txt > <spec>
    tools\emustream.ps1 -Proj N -Out emu.txt re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec>
    python -I tools/setweaponcases.py golden emu.txt > crates/sim/tests/run36_set_weapon/golden.txt

Case line: NAME me=<id> weapon=<n> spr=<hex +0x0C before> seed=<hex>. Reads after the call: +0xC4 (1), +0x60 (1), +0x0C (2).
"""
import random
import sys

SPR = [0, 1, 7, 0xFFFD, 0x1236, 0x8001, 0xFFFF, 0x0102]


def gen():
    rng = random.Random(0x6F9970)
    out = []
    for me in (0x1D50, 0x12B3, 0x19D1):
        for wp in list(range(0, 13)) + [0x80, 0xFF]:
            out.append("sw_%d me=%x weapon=%d spr=%x seed=%x" % (len(out), me, wp, rng.choice(SPR), rng.randrange(1 << 31)))
    return "\n".join(out)


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line:
            continue
        p = line.split()
        kv = dict(a.split("=", 1) for a in p[1:])
        out += ["case " + p[0], "let h @" + kv["me"], "w $h+c %s 2" % kv["spr"], "w $h+60 0 1", "w $h+c4 0 1",
                "seed " + kv["seed"], "func 6f9970", "this $h", "arg %x" % int(kv["weapon"]),
                "read $h+c4 1", "read $h+60 1", "read $h+c 2", "end"]
    return "\n".join(out)


def golden(path):
    return "\n".join(l.strip() for l in open(path, encoding="utf-8", errors="replace")
                     if l.strip().startswith(("case ", "read ", "pre ", "error ")))


if __name__ == "__main__":
    print({"gen": gen, "spec": lambda: spec(sys.argv[2]), "golden": lambda: golden(sys.argv[2])}[sys.argv[1]]())
