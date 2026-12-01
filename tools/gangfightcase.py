# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the gangsters' fight decisions (docs/systems/tick.md "Gang fight decisions"): runs
`Gangster_fight_gang` 0x4CA710 and its five actions 0x4CA9D0 / 0x4CABD0 / 0x4CACE0 / 0x4CAE40 / 0x4CAF80 on
fabricated objects with EmuCases.java (patrolcase.run, PATROLCASE_PROJ) and prints the golden lines of
crates/sim/tests/gang_fight_golden.rs.

    python -I tools/gangfightcase.py choice score table

Layout as tools/patrolcase.py: gangster 0x20000000 (fake vtable 0x20100000), the other 0x20001000 (fake vtable
0x20100400), orders 0x20200000 / 0x20200100 with their goal lists at +0x54, a fake gang object 0x20300000.
The new order (Order_ctor stubbed) is the first heap object 0x10000000.
"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patrolcase import run, w  # noqa: E402

ME, HE, VT, VT2, ORD, ORD2, GANG = 0x20000000, 0x20001000, 0x20100000, 0x20100400, 0x20200000, 0x20200100, 0x20300000
VT_ORD, GV = 0x20100800, 0x77FC0C
S_B4, S_14C, S_148, S_ORD0 = 0x401005, 0x40100F, 0x401014, 0x401019
ACTIONS = {0x4CA9D0: "A", 0x4CABD0: "B", 0x4CACE0: "C", 0x4CAE40: "D", 0x4CAF80: "E"}
CALLS = dict(ACTIONS)
CALLS.update({S_14C: "fight", 0x6F76B0: "find", 0x4C8A70: "take", 0x4CB790: "flee", 0x480700: "log"})


def head_goal(order, kind, target=0):
    g = order + 0x80
    return [w(order + 0x54 + 4, 1, 2), w(order + 0x54 + 8, g, 4), w(order + 0x54 + 0xC, g, 4), w(g, GV, 4),
            w(g + 5, kind, 1), w(g + 8, target, 4)]


def me_state(state):
    """None: no order; 'chase': order type 0x1A; 'empty': an order without goals; (kind, target) a head goal."""
    if state is None:
        return []
    out = [w(ME + 0x54, ORD, 4), w(ORD + 0x10, 0x1A if state == "chase" else 1, 1)]
    if isinstance(state, tuple):
        out += head_goal(ORD, state[0], HE if state[1] else HE + 0x400)
    return out


# name, my gang, his gang, his slot 0xB4, other officers (0x4C6A10), my state, his head kind (None: no order), table type, code
CHOICE = []
for mg, hg, sh in [(1, 2, 0xF), (1, 1, 0xF), (1, 2, 1), (1, 2, 2)]:
    for oo in (0, 1):
        for st in [None, "chase", "empty", (3, 0), (5, 0), (6, 1), (6, 0), (1, 0)]:
            for hk in [None, 3, 5, 1]:
                for typ in ([0, 1, 0x1A] if st in [None, "empty", (1, 0), (6, 1)] else [0]):
                    CHOICE.append(("ch_%d%d%x_%d_%s_%s_%x" % (mg, hg, sh, oo, str(st).replace(" ", ""), hk, typ),
                                   mg, hg, sh, oo, st, hk, typ, 3))
CHOICE = [c for c in CHOICE if c[4] == 0 or c[3] == 0xF and c[1] == 1 and c[2] == 2]


def choice_spec():
    spec = []
    for name, mg, hg, sh, oo, st, hk, typ, code in CHOICE:
        spec += ["case " + name, "func 4ca710", "this %x" % ME, "arg %x" % HE, "arg %x" % typ, "arg %x" % code,
                 w(ME, VT, 4), w(ME + 0x0A, 0x1C, 1), w(ME + 0x84, mg, 4), w(VT + 0x14C, S_14C, 4),
                 w(HE, VT2, 4), w(HE + 0x0A, 0x1C, 1), w(HE + 0x84, hg, 4), w(VT2 + 0xB4, S_B4, 4),
                 "stub %x:0:%x" % (S_B4, sh), "stub %x:4:0" % S_14C, "stub 6f76b0:4:0", "stub 4c6a10:4:%x" % oo]
        spec += me_state(st)
        if hk is not None:
            spec += [w(HE + 0x54, ORD2, 4)] + head_goal(ORD2, hk)
        for a in ACTIONS:
            spec += ["stub %x:8:0" % a]
        spec += ["hit %x" % a for a in CALLS] + ["end"]
    return spec


def calls(r):
    return ",".join(CALLS.get(h, "%x" % h) for h in r["hits"]) or "-"


def choice_print(res):
    for c in CHOICE:
        r = res[c[0]]
        print("%s ret=%s calls=%s%s" % (c[0], "FAIL" if r["ret"] == "FAIL" else "ok", calls(r), " ERR" if r["err"] else ""))


def table_spec():
    return ["case table", "func 4ca710", "this %x" % ME, "arg 0", "arg 0", "arg 0", "read 79d538 64", "end"]


def table_print(res):
    print("table", res["table"]["read"][0x79D538].hex())


# name, action, my order (None or (type, flag 2)), my intelligence +0x80, his gang, attitude (0x5A4400), strength
# (0x4C6600, both calls), armed, code, his hood count +0x120, gang relation byte +0x4BB + his gang
SCORE = []
for act in [0x4CA9D0, 0x4CABD0, 0x4CACE0, 0x4CAE40, 0x4CAF80]:
    for order in [None, (0, 0), (0xE, 1), (5, 0), (5, 1)]:
        for att, intel in [(0x80, 0x20), (0x81, 0x20), (0x81, 0x21), (0x10, 0x40)]:
            for armed in (0, 1):
                SCORE.append((act, order, intel, 2, att, 3, armed, 3, 2, 2))
    for code in (0, 3, 4, 9, 0x14):
        SCORE.append((act, (0, 0), 0x10, 2, 0x90, 3, 1, code, 0, 2))
        SCORE.append((act, None, 0x30, 2, 0x10, 3, 1, code, 0, 2))
    for hoods in (0, 1, 2, 3):
        SCORE.append((act, (0, 0), 0x10, 2, 0x90, 3, 1, 3, hoods, 1))
SCORE = [("sc%d_%x" % (k, s[0]),) + s for k, s in enumerate(SCORE)]


def score_spec():
    spec = []
    for name, act, order, intel, hg, att, strn, armed, code, hoods, rel in SCORE:
        spec += ["case " + name, "func %x" % act, "this %x" % ME, "arg %x" % HE, "arg %x" % code,
                 w(ME, VT, 4), w(ME + 0x0A, 0x1C, 1), w(ME + 0x84, 1, 4), w(ME + 0x80, intel, 1), w(ME + 0x74, GANG, 4),
                 w(GANG + 0x4BB + hg, rel, 1), w(VT + 0x14C, S_14C, 4), w(VT + 0x148, S_148, 4),
                 w(HE, VT2, 4), w(HE + 0x0A, 0x1C, 1), w(HE + 0x84, hg, 4), w(HE + 4, 0x123, 2), w(HE + 6, 0x45, 2),
                 w(HE + 8, 0x678, 2), w(HE + 0x120, hoods, 4), w(VT2 + 0xB4, S_B4, 4), w(VT_ORD, S_ORD0, 4),
                 "stub %x:0:2" % S_B4, "stub %x:4:0" % S_14C, "stub %x:0:%x" % (S_148, armed), "stub %x:4:0" % S_ORD0,
                 "stub 5a4400:4:%x" % att, "stub 4c6600:4:%x" % strn, "stub 4c8a70:4:0", "stub 4cb790:4:0",
                 "stub 480700:8:0", "ctor 568670 0 %x" % VT_ORD]
        if order is not None:
            spec += [w(ME + 0x54, ORD, 4), w(ORD + 0x10, order[0], 1), w(ORD + 0x0C, 2 if order[1] else 0, 4)]
        spec += ["hit %x" % a for a in CALLS] + ["read 10000000 32", "end"]
    return spec


def score_print(res):
    for s in SCORE:
        r = res[s[0]]
        o = r["read"].get(0x10000000)
        new = "-"
        if o is not None and "take" in calls(r):
            flags, typ = struct.unpack_from("<I", o, 0xC)[0], o[0x10]
            x, y, z = struct.unpack_from("<hhh", o, 0x14)
            new = "%x/%x/%x,%x,%x/%x" % (typ, flags, x, y, z, struct.unpack_from("<I", o, 0x1C)[0])
        print("%s ret=%s calls=%s order=%s%s" % (s[0], "FAIL" if r["ret"] == "FAIL" else "ok", calls(r), new,
                                                 " ERR" if r["err"] else ""))


FAMILIES = {"choice": (choice_spec, choice_print), "score": (score_spec, score_print), "table": (table_spec, table_print)}

if __name__ == "__main__":
    for fam in sys.argv[1:]:
        f_spec, f_print = FAMILIES[fam]
        f_print(run(f_spec()))
