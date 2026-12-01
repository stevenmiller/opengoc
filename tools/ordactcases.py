# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the order acts (crates/sim/src/tick/order_business.rs, order_fight.rs): the assault act roll
0x4DFCB0 and Order_outnumber_ok 0x4E02E0 on fabricated objects (EmuCases.java, ORDACT_PROJ=6).

    python -I tools/ordactcases.py assault outnum > crates/sim/tests/order_acts_cases/<family>.txt   (one family per file)

assault: the real 0x4DFCB0 with the real sort (inline first level, 0x4EAA80, comparator 0x4E01F0) on a gangster
         with a squad list (+0x114 head, +0x118 tail, +0x120 count; node {obj, next, prev}); the squeal helper
         0x5A4380 and the noise 0x6ABCA0 are stubs. Target class 0x1C/0x1D/0x1F (skill +0xAD), 0x11..0x14 (+0x70) or
         0x20 (other). Prints: success flag, game draws, the squad skills in list order.
outnum:  the real 0x4E02E0 (virtual +0x148 is a stub returning the armed flag).
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import patrolcase  # noqa: E402
from patrolcase import run, w  # noqa: E402

ME, TGT, HOODS, NODES, VT, ORD, GAME, OTHER = 0x20000000, 0x20001000, 0x20010000, 0x20600000, 0x20100000, 0x20200000, 0x20900000, 0x20002000
S_148 = 0x401023


def squad(obj, skills, nodes_base, hoods_base):
    s = []
    for i, k in enumerate(skills):
        h, n = hoods_base + 0x100 * i, nodes_base + 0x10 * i
        s += [w(h + 0xAD, k, 1), w(n, h, 4), w(n + 4, n + 0x10 if i + 1 < len(skills) else 0, 4), w(n + 8, n - 0x10 if i else 0, 4)]
    s += [w(obj + 0x114, nodes_base if skills else 0, 4), w(obj + 0x118, nodes_base + 0x10 * (len(skills) - 1) if skills else 0, 4),
          w(obj + 0x120, len(skills), 4)]
    return s


def assault_cases():
    rng = random.Random(1998)
    cases = []
    for k in range(60):
        n = rng.choice([0, 1, 2, 2, 3, 4, 5, 6, 8])
        skills = [rng.choice([rng.randrange(256), rng.randrange(20, 120)]) for _ in range(n)]
        own = rng.randrange(10, 200)
        tcls = rng.choice([0x11, 0x12, 0x13, 0x14, 0x1C, 0x1D, 0x1F, 0x20, 0x1C, 0x14])
        tskill = rng.randrange(256)
        f70 = rng.randrange(256)
        if rng.random() < 0.5:  # make the roll close
            tot = (own * 8 + sum(sorted(skills, reverse=True)[i] << (2 - i) for i in range(min(3, n)))) >> 3
            tskill = max(0, min(255, tot + rng.choice([-1, 0, 1])))
            f70 = min(255, (tskill << 2) + rng.choice([0, 1, 3]))
        cases.append(("a%d" % k, rng.randrange(1 << 32), own, skills, tcls, f70, tskill))
    return cases


def assault_spec(cases):
    spec = []
    for name, seed, own, skills, tcls, f70, tskill in cases:
        spec += ["case " + name, "func 4dfcb0", "this %x" % ME, "arg %x" % TGT, "seed %x" % seed]
        spec += [w(ME + 0xAD, own, 1), w(ME + 0x74, 5, 4), w(ME + 0x84, 1, 4), w(0x7C0024, GAME, 4), w(GAME + 0x210, 0, 4)]
        spec += [w(ME + 0x0A, 0x1C, 1), w(TGT + 0x0A, tcls, 1), w(TGT + 0x70, f70, 1), w(TGT + 0xAD, tskill, 1)]
        spec += squad(ME, skills, NODES, HOODS)
        spec += ["stub 5a4380:4:0", "stub 6abca0:c:0", "list %x 20" % (ME + 0x114), "end"]
    return spec


def assault_print(cases, res):
    for name, seed, own, skills, tcls, f70, tskill in cases:
        r = res[name]
        order = [(HOODS, 0)]  # placeholder
        lst = r["lists"].get(ME + 0x114, [])
        sk = [skills[(a - HOODS) // 0x100] for a in lst]
        print("%s seed=%x own=%d hoods=%s tcls=%x f70=%d tskill=%d -> ret=%s draws=%d order=%s%s" % (
            name, seed, own, ",".join(map(str, skills)) or "-", tcls, f70, tskill,
            "FAIL" if r["ret"] == "FAIL" else r["ret"] & 0xFF, len(r["draws"]), ",".join(map(str, sk)) or "-", " ERR" if r["err"] else ""))


def outnum_cases():
    cases = []
    for cls in (0x11, 0x12, 0x13, 0x14, 0x1C, 0x1D, 0x1F, 0x20):
        for link_null in (0, 1):
            if link_null and cls not in (0x11, 0x13, 0x1D):
                continue
            for mine in (0, 1, 2, 4):
                for theirs in (0, 1, 2, 3, 5, 8):
                    for flag in (0, 2):
                        for armed in (0, 1):
                            if not flag and armed:
                                continue
                            cases.append(("o%x_%d_%d_%d_%d_%d" % (cls, link_null, mine, theirs, flag, armed), cls, link_null, mine, theirs, flag, armed))
    return cases


def outnum_spec(cases):
    spec = []
    for name, cls, link_null, mine, theirs, flag, armed in cases:
        spec += ["case " + name, "func 4e02e0", "this %x" % ME, "arg %x" % TGT]
        spec += [w(ME, VT, 4), w(VT + 0x148, S_148, 4), w(ME + 0x120, mine, 4), w(ME + 0x54, ORD, 4), w(ORD + 0x0C, flag, 4),
                 w(TGT + 0x0A, cls, 1), "stub %x:0:%x" % (S_148, armed)]
        link = 0 if link_null else OTHER
        spec += [w(TGT + 0x88, link, 4), w(TGT + 0xBC, link, 4)]
        for off in (0xA0, 0xA4, 0x120):  # the target's own counts and the linked object's
            spec += [w(TGT + off, theirs, 4), w(OTHER + off, theirs, 4)]
        spec += ["end"]
    return spec


def outnum_print(cases, res):
    for name, *_ in cases:
        r = res[name]
        print("%s -> ret=%s%s" % (name, "FAIL" if r["ret"] == "FAIL" else r["ret"] & 0xFF, " ERR" if r["err"] else ""))


def hit_cases():
    rng = random.Random(4430)
    cases = []
    for k in range(48):
        bw, bh = rng.randrange(1, 15), rng.randrange(1, 15)
        bx, by = rng.randrange(bw), rng.randrange(bh)
        cases.append(("h%d" % k, rng.choice([3, 13, 25, 40, 50, 99, 150, 3000]), rng.choice([0, 4]), rng.randrange(2), bw, bh,
                      bx * 5 + rng.randrange(5), by * 5 + rng.randrange(5), rng.choice([0, 100, 250, rng.randrange(256)]),
                      rng.choice([0, 0, 0, 10, 120]), rng.randrange(4)))
    return cases


BLKARR, BLKS, TILE, SHOP = 0x20A00000, 0x20B00000, 0x20C00000, 0x20002000
S_K, S_SHOP, S_OWN = 0x401005, 0x40100F, 0x401014


def hit_spec(cases):
    spec = []
    for name, amount, flag, owned, bw, bh, tx, ty, tfear, sfear, g in cases:
        spec += ["case " + name, "func 4de430", "this %x" % ME, "arg %x" % amount, "arg %x" % TGT]
        spec += [w(ME + 0x84, g, 4), w(ME + 0x74, 7, 4), w(ME + 0x54, ORD, 4), w(ORD + 0x0C, flag, 4), w(0x7C0024, GAME, 4), w(GAME, BLKARR, 4)]
        spec += [w(TGT + 0x0A, 0x0F, 1), w(TGT + 4, tx, 2), w(TGT + 6, ty, 2), w(TGT + 0x1C + g, tfear, 1)]
        spec += [w(SHOP + 0x0A, 0x0F, 1), w(SHOP + 0x1C + g, sfear, 1)]
        spec += [w(TILE, VT, 4), w(VT + 0x20, S_K, 4), w(VT + 0xA8, S_SHOP, 4), w(VT + 0xB0, S_OWN, 4)]
        for i in range(bw * bh):
            b = BLKS + 0x100 * i
            spec.append(w(BLKARR + 4 * i, b, 4))
            for row in range(3):
                for col in range(3):
                    spec.append(w(b + 0x18 + 4 * (row * 5 + col), TILE, 4))
        spec += ["stub 664e10:0:%x" % bw, "stub 664e20:0:%x" % bh, "stub 555c10:0:0", "stub 5a2ae0:8:0", "stub %x:0:3" % S_K,
                 "stub %x:0:%x" % (S_SHOP, SHOP), "stub %x:0:%x" % (S_OWN, 7 if owned else 9),
                 "read %x 4" % (TGT + 0x1C), "read %x 4" % (SHOP + 0x1C), "end"]
    return spec


def hit_print(cases, res):
    for name, amount, flag, owned, bw, bh, tx, ty, tfear, sfear, g in cases:
        r = res[name]
        t, s = r["read"][TGT + 0x1C][g], r["read"][SHOP + 0x1C][g]
        print("%s amount=%d flag=%d owned=%d bw=%d bh=%d tx=%d ty=%d tfear=%d sfear=%d g=%d -> tfear=%d sfear=%d%s" % (
            name, amount, flag, owned, bw, bh, tx, ty, tfear, sfear, g, t, s, " ERR" if r["err"] else ""))


FAMILIES = {"hit": (hit_cases, hit_spec, hit_print), "assault": (assault_cases, assault_spec, assault_print), "outnum": (outnum_cases, outnum_spec, outnum_print)}

if __name__ == "__main__":
    os.environ.setdefault("PATROLCASE_PROJ", os.environ.get("ORDACT_PROJ", "6"))
    for fam in sys.argv[1:]:
        f_cases, f_spec, f_print = FAMILIES[fam]
        cs = f_cases()
        f_print(cs, run(f_spec(cs)))
