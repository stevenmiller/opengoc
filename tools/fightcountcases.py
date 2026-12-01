# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for sim::tick::fight_counts (docs/systems/tick.md "Gang fight decisions"): runs
Gang_strength_near 0x4C6600, Officers_near 0x4C6E00, Other_officers_near 0x4C6A10 and Gangster_turf_odds
0x4C72E0 on fabricated objects (EmuCases.java via patrolcase.run, PATROLCASE_PROJ) and prints the golden lines
of crates/sim/tests/fight_counts_cases/golden.txt.

    python -I tools/fightcountcases.py > crates/sim/tests/fight_counts_cases/golden.txt

Layout: me 0x20000000 (pos +4 / +6, order +0x54, gang object +0x74, hoods +0x120), my gang 0x20300000 (lawyer
+0x48C -> 0x20310000, its +0x84), order 0x20200000 (flag byte +0x0C, target +0x1C). Map_tile_at 0x664D50 is
stubbed to ONE tile 0x20400000 for every (x, y) (fake vtable, slot +0x20 a stub returning the case's kind; list
+0x20 -> entities 0x26000000 + 0x100 k linked through +0x14); Pos_line_of_sight 0x609200 is stubbed to the case's
answer. So on a street every tile of the square sees the same list (a count is a multiple of 441 / 121).
Golden line: func kind los lawyer(-1 none) gang order_flags(-1 no order) target(addr,class,boss) hoods | ents | result,
ents ';'-separated "class,f84,boss,payroll,gangobj" (addresses as hex, 0 = null).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patrolcase import run, w  # noqa: E402

ME, GANG, GANG2, LAWYER, ORD, TILE, VT_TILE = 0x20000000, 0x20300000, 0x20300800, 0x20310000, 0x20200000, 0x20400000, 0x20410000
ENT, BOSS, TGT = 0x26000000, 0x26F00000, 0x26E00000
STUB_TILE20 = 0x401005
FUNCS = {"strength": 0x4C6600, "officers": 0x4C6E00, "other": 0x4C6A10, "turf": 0x4C72E0}


def ent(cls, f84=1, boss=0, pay=0, gobj=0):
    return (cls, f84, boss, pay, gobj)


def cases():
    cs = []
    mix = [ent(0x1C, 1), ent(0x1D, 0x81), ent(0x1F, 0x21), ent(0x1E, 1), ent(0x1C, 2), ent(0x1D, 0xF), ent(0x10, 1), ent(0x1F, 1)]
    for kind in (0, 3, 10, 11, -1, 12):
        for los in (0, 1):
            for gang in (1, 2, 0xF):
                cs.append(("strength", kind, los, -1, gang, -1, 0, 0, mix))
    offs = [ent(0x11, 0, BOSS), ent(0x11, 0, 0), ent(0x11, 0, BOSS, 2), ent(0x12, 0, 0, 2), ent(0x12, 0, 0, 1),
            ent(0x13, 0, BOSS, 2), ent(0x13, 0, 0), ent(0x14, 0, 0, 2), ent(0x1C, 0)]
    for kind in (0, 5, 11):
        for los in (0, 1):
            for lawyer in (-1, 1, 0, 5):
                cs.append(("officers", kind, los, lawyer, 0, -1, 0, 0, offs))
    # other officers: single officers / pairs against the order's target
    singles = [[ent(0x11, 0, BOSS)], [ent(0x11, 0, 0)], [ent(0x11, 0, BOSS, 2)], [ent(0x12, 0, 0, 2)], [ent(0x13, 0, BOSS)],
               [ent(0x13, 0, 0)], [ent(0x14, 0, 0)], [ent(0x1D, 0)], [ent(0x1D, 0), ent(0x12, 0, 0)], []]
    targets = [(-1, 0), (2, 0), (0, 0), (0, "t11"), (0, "t13n"), (0, "t12"), (0, "e0"), (0, "t1c"), (0, "boss")]
    for kind in (0, 7, 11):
        for los in (0, 1):
            for lawyer in (-1, 1):
                for fl, tg in targets:
                    for lst in singles:
                        if los == 0 and kind != 7 and lst and fl != -1:
                            continue
                        cs.append(("other", kind, los, lawyer, 0, fl, tg, 0, lst))
    tl = [ent(0x1C, 1, 0, 0, GANG2), ent(0x1D, 1, 0, 0, GANG), ent(0x1D, 1, 0, 0, 0), ent(0x1F, 1, 0, 0, GANG2), ent(0x1C, 1, 0, 0, GANG2)]
    for kind in (0, 4, 11, -1):
        for hoods in (-2, -1, 0, 1, 3):
            for n in (0, 1, 3, 5):
                cs.append(("turf", kind, 1, -1, 0, -1, 0, hoods, tl[:n]))
    return cs


def target_addr(tg, ents):
    """Resolve a target spec to (address, extra lines)."""
    if tg == 0:
        return 0, []
    if tg == "e0":
        return (ENT if ents else 0), []
    if tg == "boss":
        return BOSS, [w(BOSS + 0x0A, 0x12, 1)]
    cls, boss = {"t11": (0x11, BOSS), "t13n": (0x13, 0), "t12": (0x12, 0), "t1c": (0x1C, 0)}[tg]
    return TGT, [w(TGT + 0x0A, cls, 1), w(TGT + 0x88, boss, 4)]


def spec(cs):
    out = []
    for i, (fn, kind, los, lawyer, gang, fl, tg, hoods, ents) in enumerate(cs):
        out += ["case c%d" % i, "func %x" % FUNCS[fn], "this %x" % ME]
        out += ["arg %x" % gang] if fn == "strength" else ["arg %x" % (ME + 4)]
        out += [w(ME + 4, 40, 2), w(ME + 6, 50, 2), w(ME + 8, 0x3030, 2), w(ME + 0x74, GANG, 4), w(ME + 0x120, hoods, 4),
                w(GANG + 0x48C, LAWYER if lawyer >= 0 else 0, 4), w(LAWYER + 0x84, max(lawyer, 0), 4),
                "stub 664d50:8:%x" % TILE, w(TILE, VT_TILE, 4), w(VT_TILE + 0x20, STUB_TILE20, 4),
                "stub %x:0:%x" % (STUB_TILE20, kind & 0xFF), "stub 609200:8:%x" % los,
                w(TILE + 0x20, ENT if ents else 0, 4)]
        for k, (cls, f84, boss, pay, gobj) in enumerate(ents):
            a = ENT + 0x100 * k
            out += [w(a + 0x0A, cls, 1), w(a + 4, 41, 2), w(a + 6, 52, 2), w(a + 0x14, a + 0x100 if k + 1 < len(ents) else 0, 4),
                    w(a + 0x84, f84, 4), w(a + 0x88, boss, 4), w(a + 0x90, pay, 4), w(a + 0x74, gobj, 4)]
        if fl >= 0:
            t, extra = target_addr(tg, ents)
            out += [w(ME + 0x54, ORD, 4), w(ORD + 0x0C, fl, 1), w(ORD + 0x1C, t, 4)] + extra
        out += ["end"]
    return out


def main():
    cs = cases()
    res = run(spec(cs))
    for i, (fn, kind, los, lawyer, gang, fl, tg, hoods, ents) in enumerate(cs):
        r = res.get("c%d" % i)
        if r is None or r["err"] or r["ret"] in (None, "FAIL"):
            print("# c%d failed: %s" % (i, r and r["err"][:2]), file=sys.stderr)
            continue
        ret = r["ret"] & 0xFF if fn in ("other", "turf") else r["ret"]
        t = target_addr(tg, ents)[0] if fl >= 0 else 0
        tcls, tboss = {0: (0, 0), BOSS: (0x12, 0), TGT: {"t11": (0x11, BOSS), "t13n": (0x13, 0), "t12": (0x12, 0), "t1c": (0x1C, 0)}.get(tg)}.get(t, None) or (ents[0][0], ents[0][2])
        es = ";".join("%x,%x,%x,%x,%x" % e for e in ents)
        print("%s %d %d %d %d %d %x,%x,%x %d | %s | %d" % (fn, kind, los, lawyer, gang, fl, t, tcls, tboss, hoods, es, ret))


def queue_main():
    """Gangster_queue_current 0x4C8940: the flag word after the call (goal clear / queue push stubbed); golden
    lines `type flags_before flags_after pushed` of crates/sim/tests/fight_counts_cases/queue.txt."""
    cs = [(t, f | 0x20 | b2 | (ph << 10)) for t in range(0x23) for ph in (0, 1, 2, 3, 4, 6, 7) for b2 in (0, 4) for f in (0,)]
    cs += [(t, 0x0C00) for t in (0, 1, 0x14)]
    spec = []
    for i, (t, f) in enumerate(cs):
        spec += ["case q%d" % i, "func 4c8940", "this %x" % ME, w(ME + 0x54, ORD, 4), w(ORD + 0x0C, f, 4), w(ORD + 0x10, t, 1),
                 w(ORD + 0x1C, 0, 4), "stub 5631b0:0:0", "stub 568f20:4:0", "hit 568f20", "read %x 4" % (ORD + 0x0C), "end"]
    res = run(spec)
    for i, (t, f) in enumerate(cs):
        r = res.get("q%d" % i)
        if r is None or r["err"]:
            print("# q%d failed" % i, file=sys.stderr)
            continue
        after = int.from_bytes(r["read"][ORD + 0x0C], "little")
        print("%x %x %x %d" % (t, f, after, len(r["hits"])))


if __name__ == "__main__":
    if sys.argv[1:] == ["queue"]:
        queue_main()
    else:
        main()
