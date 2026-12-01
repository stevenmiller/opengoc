# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the look-around message 0x15 of Gangster_on_message 0x4C9A60 (sim::tick::messages::
look_around_fight) on fabricated objects. Two steps (call Ghidra yourself, without -ExecutionPolicy Bypass):

    python -I tools/lookcases.py spec <dir>
    tools\ghidra.ps1 -Proj N EmuCases.java re\original <dir>\spec.txt > <dir>\out.txt
    python -I tools/lookcases.py golden <dir> > crates/sim/tests/look_cases/golden.txt

Layout: gangster 0x20000000 (fake vtable 0x20410000: slot +0x48 -> stub 0x40100F, slots +0xA4 / +0xB0 -> stub
0x401005 = 0; +0x24 life bits, +0x54 order 0x20050000 or 0, +0x150 flags), sender 0x20030000, the enemy that the
stubbed Hood_find_enemy 0x6F76B0 returns 0x20010000 (+0x0A class, +0xBC his gangster 0x20020000). Hood_look
0x6F6E20, Gangster_fight_officers 0x4CA5E0 and Gangster_fight_gang 0x4CA710 are stubs whose arguments are logged.
Golden line: life self stand biz enemy_class | calls (name:arg,arg ...; '-' none)
"""
import json
import os
import random
import sys

ME, VT, SND, ENM, ENG, ORD = 0x20000000, 0x20410000, 0x20030000, 0x20010000, 0x20020000, 0x20050000
S0, S48 = 0x401005, 0x40100F
NAMES = {0x40100F: "prune", 0x6F6E20: "look", 0x6F76B0: "find", 0x4CA5E0: "officers", 0x4CA710: "gang"}
SYM = {ME: "me", SND: "sender", ENM: "enemy", ENG: "his_gangster", 0: "0"}


def w(a, v, s):
    return "w %x %x %d" % (a, v & ((1 << (8 * s)) - 1), s)


def cases():
    rnd = random.Random(15)
    cs = []
    classes = [None, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20]
    for c in classes:
        cs.append((0, 0, 0, 0, c))
    for _ in range(26):
        life = rnd.choice([0, 0, 0, 0x08000000, 0x10000000])
        me_self = rnd.choice([0, 0, 0, 1])
        stand = rnd.choice([0, 0, 1, 2])  # 1 stand order (type 0, flag 0x100), 2 another order
        biz = rnd.choice([0, 0, 0, 1])
        cs.append((life, me_self, stand, biz, rnd.choice(classes)))
    return cs


def spec(d):
    out = []
    for i, (life, me_self, stand, biz, ecls) in enumerate(cases()):
        snd = ME if me_self else SND
        out += ["case c%d" % i, "func 4c9a60", "this %x" % ME, "arg %x" % snd, "arg 15"]
        out += [w(ME, VT, 4), w(ME + 0x24, life, 4), w(ME + 0x54, ORD if stand else 0, 4), w(ME + 0x150, biz, 4),
                w(ME + 0x84, 1, 4), w(ME + 0x0A, 0x1C, 1)]
        if stand:
            out += [w(ORD + 0x10, 0 if stand == 1 else 5, 1), w(ORD + 0x0C, 0x100 if stand == 1 else 0, 4)]
        out += [w(VT + 0x48, S48, 4), w(VT + 0xA4, S0, 4), w(VT + 0xB0, S0, 4), w(SND + 0x0A, 0x1D, 1)]
        out += [w(ENM + 0x0A, ecls or 0, 1), w(ENM + 0xBC, ENG, 4)]
        out += ["stub %x:0:0" % S0, "stub %x:0:0" % S48, "stub 6f6e20:0:0", "stub 6f76b0:4:%x" % (ENM if ecls else 0),
                "stub 4ca5e0:4:0", "stub 4ca710:12:0"]
        out += ["hitargs %x 0" % S48, "hitargs 6f6e20 0", "hitargs 6f76b0 1", "hitargs 4ca5e0 1", "hitargs 4ca710 3"]
        out.append("end")
    open(os.path.join(d, "spec.txt"), "w").write("\n".join(out) + "\n")


def golden(d):
    cs = cases()
    res, cur = {}, None
    for l in open(os.path.join(d, "out.txt"), encoding="utf-8-sig"):
        l = l.strip()
        if l.startswith("case "):
            cur = int(l[6:])
            res[cur] = [[], False]
        elif cur is not None and l.startswith("hit "):
            p = l.split()
            a = int(p[1], 16)
            args = [SYM.get(int(x, 16), x) for x in p[4:]]
            res[cur][0].append(NAMES[a] + (":" + ",".join(args) if args else ""))
        elif cur is not None and l.startswith("returned true"):
            res[cur][1] = True
    for i, (life, me_self, stand, biz, ecls) in enumerate(cs):
        if i not in res or not res[i][1]:
            print("# c%d failed" % i, file=sys.stderr)
            continue
        print("%x %d %d %d %s | %s" % (life, me_self, stand, biz, "%x" % ecls if ecls else "-", " ".join(res[i][0]) or "-"))


if __name__ == "__main__":
    {"spec": spec, "golden": golden}[sys.argv[1]](sys.argv[2])
