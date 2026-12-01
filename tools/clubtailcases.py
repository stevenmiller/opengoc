# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for sim::tick::club_tail (Gangster_club_tail_test 0x4E1F00) on fabricated objects. Two steps
(call Ghidra yourself, without -ExecutionPolicy Bypass):

    python -I tools/clubtailcases.py spec <dir>
    tools\ghidra.ps1 -Proj N EmuCases.java re\original <dir>\spec.txt > <dir>\out.txt
    python -I tools/clubtailcases.py golden <dir> > crates/sim/tests/club_tail_cases/golden.txt

Layout: gangster 0x20000000 (+0x84 gang, +0xB2 intimidation, squad list +0x114 of nodes {obj, next, prev} at
0x20003000), squad hoods 0x20002000 + 0x100 k (+0xB2), target 0x20010000 (+0x0A class, +0x84, +0xB0, pos 40/50).
Map_tile_at 0x664D50 is stubbed to ONE tile 0x20400000 (vtable 0x20410000: slot +0x20 -> stub = kind, slot
+0x12C -> stub = business); its entity list +0x20 -> entities 0x26000000 + 0x100 k linked through +0x14
(hostility +0x18 + g, fear +0x1C + g). So the target's tile is the club tile too (the kind-2 bar test is not
covered here).
Golden line: kind biz own_gang own_b2 squad_b2s tclass tf84 tb0 | ents "class,f84,h0.h1.h2.h3,f0.f1.f2.f3" ';' | result
"""
import json
import os
import random
import sys

ME, SQ, NODE, TGT, TILE, VT, ENT = 0x20000000, 0x20002000, 0x20003000, 0x20010000, 0x20400000, 0x20410000, 0x26000000
S20, S12C = 0x401005, 0x40100F


def w(a, v, s):
    return "w %x %x %d" % (a, v & ((1 << (8 * s)) - 1), s)


def cases():
    rnd = random.Random(4)
    cs = []
    for i in range(360):
        kind = rnd.choice([3, 3, 3, 3, 2, 0])
        biz = rnd.choice([0x39, 0x5B, 0x39, 0x5B, 0x10])
        own = rnd.choice([0, 1, 2, 3])
        own_b2 = rnd.randrange(0, 256)
        squad = [rnd.randrange(0, 256) for _ in range(rnd.choice([0, 0, 1, 3]))]
        tclass = rnd.choice([0x1C, 0x1D, 0x1F, 0x1E, 0x1A, 0x10, 0x11])
        tf84 = rnd.choice([0, 1, 2, 3, 0xF, 0x81])
        tb0 = rnd.randrange(0, 256)
        ents = []
        for _ in range(rnd.choice([0, 1, 2, 4])):
            cls = rnd.choice([0x1D, 0x1D, 0x1D, 0x1C, 0x10])
            f84 = rnd.choice([0xF, 0xF, 0x8F, 1, 0x2F])
            h = [rnd.randrange(0, 256) for _ in range(4)]
            f = [rnd.randrange(0, 256) for _ in range(4)]
            ents.append((cls, f84, h, f))
        cs.append((kind, biz, own, own_b2, squad, tclass, tf84, tb0, ents))
    return cs


def spec(d):
    cs = cases()
    out = []
    for i, (kind, biz, own, own_b2, squad, tclass, tf84, tb0, ents) in enumerate(cs):
        out += ["case c%d" % i, "func 4e1f00", "this %x" % ME, "arg %x" % (40 | (50 << 16)), "arg 0", "arg %x" % TGT]
        out += [w(ME + 0x84, own, 4), w(ME + 0xB2, own_b2, 1), w(ME + 4, 40, 2), w(ME + 6, 50, 2)]
        out.append(w(ME + 0x114, NODE if squad else 0, 4))
        for k, b in enumerate(squad):
            n = NODE + 0x10 * k
            out += [w(SQ + 0x100 * k + 0xB2, b, 1), w(n, SQ + 0x100 * k, 4), w(n + 4, n + 0x10 if k + 1 < len(squad) else 0, 4),
                    w(n + 8, n - 0x10 if k else 0, 4)]
        out += [w(TGT + 0x0A, tclass, 1), w(TGT + 0x84, tf84, 4), w(TGT + 0xB0, tb0, 1), w(TGT + 4, 40, 2), w(TGT + 6, 50, 2)]
        out += ["stub 664d50:8:%x" % TILE, w(TILE, VT, 4), w(VT + 0x20, S20, 4), w(VT + 0x12C, S12C, 4),
                "stub %x:0:%x" % (S20, kind), "stub %x:0:%x" % (S12C, biz), w(TILE + 0x20, ENT if ents else 0, 4)]
        for k, (cls, f84, h, f) in enumerate(ents):
            a = ENT + 0x100 * k
            out += [w(a + 0x0A, cls, 1), w(a + 0x14, a + 0x100 if k + 1 < len(ents) else 0, 4), w(a + 0x84, f84, 4),
                    w(a + 0x18, int.from_bytes(bytes(h), "little"), 4), w(a + 0x1C, int.from_bytes(bytes(f), "little"), 4),
                    w(a + 4, 40, 2), w(a + 6, 50, 2)]
        out.append("end")
    open(os.path.join(d, "spec.txt"), "w").write("\n".join(out) + "\n")
    json.dump(cs, open(os.path.join(d, "cases.json"), "w"))


def golden(d):
    cs = json.load(open(os.path.join(d, "cases.json")))
    res, cur = {}, None
    for l in open(os.path.join(d, "out.txt"), encoding="utf-8-sig"):
        l = l.strip()
        if l.startswith("case "):
            cur = int(l[6:])
        elif cur is not None and l.startswith("returned true"):
            res[cur] = int(l.split("EAX=")[1].split()[0], 16) & 0xFF
    for i, (kind, biz, own, own_b2, squad, tclass, tf84, tb0, ents) in enumerate(cs):
        if i not in res:
            print("# c%d failed" % i, file=sys.stderr)
            continue
        es = ";".join("%x,%x,%s,%s" % (c, f84, ".".join(map(str, h)), ".".join(map(str, f))) for c, f84, h, f in ents)
        sq = ".".join(map(str, squad)) or "-"
        print("%d %x %d %d %s %x %x %d | %s | %d" % (kind, biz, own, own_b2, sq, tclass, tf84, tb0, es or "-", res[i]))


if __name__ == "__main__":
    {"spec": spec, "golden": golden}[sys.argv[1]](sys.argv[2])
