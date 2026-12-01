# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for `Gangster_attack` 0x4C8520 / the hood attack 0x6F7360 (crates/sim/src/tick/attack.rs).

    python -I tools/attackcases.py hood dist      (PATROLCASE_PROJ=8)

hood: the real 0x6F7360 on a fabricated hood (fake vtable: slot +0xB4 stub, slot +0x80 stub) with the real goal pool
      (0x5658B0 pops nodes of a free list at global 0x79D598) and Goal_ctor; prints whether a goal was pushed and the
      bytes of the new goal.
dist: the real 0x4C8520 on a fabricated gangster whose hoods have slot +0x14C = the real 0x6F7360 and whose slot +0x44
      is the real 0x5A4000 (alive and within 4 tiles); the target is a 0x1C with a +0x114 member list. Prints the
      target index every attacker got.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patrolcase import run, w  # noqa: E402

HOOD, VT, ORD, G1, G2, NODES, NEWORD = 0x20000000, 0x20100000, 0x20200000, 0x20300000, 0x20300100, 0x20400000, 0x10000000
S_B4, S_80 = 0x401005, 0x40101E
GV = 0x77FC0C
HITS = ["hit %x" % S_80]


def goal(addr, kind, nxt, extra=()):
    return [w(addr, GV, 4), w(addr + 5, kind, 1), w(addr + 0x20, nxt, 4)] + list(extra)


def pool(n):
    s = [w(0x79D598, NODES, 4)]
    for i in range(n):
        s.append(w(NODES + 0x40 * i + 0x20, NODES + 0x40 * (i + 1) if i + 1 < n else 0, 4))
    return s


# name, arrested, dead, shooting, target, weapon, has order, head goal kinds (list; a 2 gets walk bytes)
HOOD_CASES = []
base = dict(arr=0, dead=0, shoot=-1, tgt=0x20001000, weapon=1, order=1, goals=[])
for k, v in [("base", {}), ("arr", dict(arr=1)), ("dead", dict(dead=1)), ("shoot", dict(shoot=3)), ("notgt", dict(tgt=0)),
             ("noorder", dict(order=0))]:
    HOOD_CASES.append((k, dict(base, **v)))
for wp in (0, 1, 2, 3, 4, 8, 9, 10, 11):
    HOOD_CASES.append(("w%d" % wp, dict(base, weapon=wp)))
for goals in ([3], [10], [2], [6], [1], [1, 2], [6, 2], [2, 3], [13, 12, 2]):
    HOOD_CASES.append(("g" + "_".join(map(str, goals)), dict(base, goals=goals)))


def hood_spec():
    spec = []
    for name, c in HOOD_CASES:
        spec += ["case " + name, "func 6f7360", "this %x" % HOOD, "arg %x" % c["tgt"], w(HOOD, VT, 4),
                 w(HOOD + 0x84, 0x81 if c["arr"] else 1, 4), w(HOOD + 0x24, 0x08000000 if c["dead"] else 0, 4),
                 w(HOOD + 0xC4, c["weapon"], 1), w(VT + 0xB4, S_B4, 4), w(VT + 0x80, S_80, 4),
                 "stub %x:0:%x" % (S_B4, 3 if c["shoot"] >= 0 else 0xFFFFFFFF), "stub %x:0:0" % S_80,
                 "ctor 568670 0 20100800"] + pool(4)
        if c["order"]:
            spec += [w(HOOD + 0x54, ORD, 4), w(ORD + 0x58, len(c["goals"]), 2)]
            addrs = [G1 + 0x100 * i for i in range(len(c["goals"]))]
            for i, kind in enumerate(c["goals"]):
                extra = [w(addrs[i] + 0xA, 0x1122334455667788 + 0x0101010101010101 * i, 8)] if kind == 2 else []
                spec += goal(addrs[i], kind, addrs[i + 1] if i + 1 < len(addrs) else 0, extra)
            if addrs:
                spec += [w(ORD + 0x5C, addrs[0], 4), w(ORD + 0x60, addrs[-1], 4)]
        spec += HITS + ["read %x 40" % NODES, "read %x 12" % ((ORD if c["order"] else NEWORD) + 0x58), "end"]
    return spec


def hood_print(res):
    for name, c in HOOD_CASES:
        r = res[name]
        node = r["read"].get(NODES, b"")
        o = r["read"].get((ORD if c["order"] else NEWORD) + 0x58, b"")
        pushed = len(o) >= 12 and int.from_bytes(o[4:8], "little") == NODES
        print("%s ret=%s pushed=%d start=%d node=%s%s" % (name, "FAIL" if r["ret"] == "FAIL" else "ok", pushed,
                                                         S_80 in r["hits"], node[:0x28].hex() if pushed else "-",
                                                         " ERR" if r["err"] else ""))


# ---- dist: 0x4C8520 -------------------------------------------------------------------------------------------
ME, TGT, MEM, HD, VTM, VTH = 0x20000000, 0x20001000, 0x20002000, 0x20010000, 0x20100000, 0x20100400
LIST_ME, LIST_T = 0x20600000, 0x20610000


def person(addr, vt, kind, x, y, flags24=0):
    return [w(addr, vt, 4), w(addr + 0x0A, kind, 1), w(addr + 4, x, 2), w(addr + 6, y, 2), w(addr + 0x24, flags24, 4)]


def plist(obj, off, nodes_base, items):
    """A game list at obj+off: {head +0, ...}; nodes {item +0, next +4} at nodes_base; obj +0x114 head, count +0x120."""
    s = []
    for i, it in enumerate(items):
        n = nodes_base + 8 * i
        s += [w(n, it, 4), w(n + 4, n + 8 if i + 1 < len(items) else 0, 4)]
    s += [w(obj + off, nodes_base if items else 0, 4), w(obj + 0x120, len(items), 4)]
    return s


# name, number of my hoods, leader near?, members near list (True = passes the 0x5A4000 test, False = fails)
DIST = []
for hoods in (0, 1, 2, 3, 4):
    for lead in (True, False):
        for mem in ([], [True], [True, True], [False], [True, False, True], [True] * 4, [True] * 12):
            DIST.append(("d%d_%d_%s" % (hoods, lead, "".join("1" if m else "0" for m in mem)), hoods, lead, mem))


for hoods in (11, 12):
    DIST.append(("d%d_1_%s" % (hoods, "1" * 12), hoods, True, [True] * 12))
    DIST.append(("d%d_0_%s" % (hoods, "1" * 12), hoods, False, [True] * 12))


def dist_spec():
    spec = []
    for name, nh, lead, mem in DIST:
        spec += ["case " + name, "func 4c8520", "this %x" % ME, "arg %x" % TGT] + person(ME, VTM, 0x1C, 100, 100)
        spec += [w(ME + 0x84, 1, 4), w(ME + 0xC4, 1, 1), w(ME + 0x54, ORD, 4), w(ORD + 0x58, 0, 2), w(VTM + 0x44, 0x5A4000, 4),
                 w(VTM + 0x14C, 0x6F7360, 4), w(VTM + 0xB4, S_B4, 4), w(VTM + 0x80, S_80, 4)]
        spec += person(TGT, VTM, 0x1C, 101 if lead else 130, 100)
        mems = []
        for i, ok in enumerate(mem):
            a = MEM + 0x100 * i
            mems.append(a)
            spec += person(a, VTM, 0x1D, 102 if ok else 140, 100)
        spec += plist(TGT, 0x114, LIST_T, mems) + [w(TGT + 0x130, 1, 4)]
        hs = []
        for i in range(nh):
            a = HD + 0x1000 * i
            hs.append(a)
            spec += person(a, VTH, 0x1D, 100, 100) + [w(a + 0xC4, 1, 1), w(a + 0x84, 1, 4), w(a + 0x54, ORD + 0x100 * (i + 1), 4),
                                                       w(ORD + 0x100 * (i + 1) + 0x58, 0, 2)]
        spec += [w(VTH + 0xB4, S_B4, 4), w(VTH + 0x80, S_80, 4), w(VTH + 0x14C, 0x6F7360, 4)]
        spec += plist(ME, 0x114, LIST_ME, hs) + [w(ME + 0x11C, 0, 4), w(ME + 0x130, 1, 4)]
        spec += ["stub %x:0:ffffffff" % S_B4, "stub %x:0:0" % S_80, "ctor 568670 0 20100800"] + pool(20)
        spec += ["read %x 40" % (NODES + 0x40 * i) for i in range(0)]
        spec += ["read %x 4" % (NODES + 0x40 * i + 8) for i in range(13)]
        spec += ["end"]
    return spec


def dist_print(res):
    for name, nh, lead, mem in DIST:
        r = res[name]
        nodes = [int.from_bytes(r["read"].get(NODES + 0x40 * i + 8, b"\0\0\0\0"), "little") for i in range(13)]
        # attackers in order: me, hoods ...
        cand = ([TGT] if lead else []) + [MEM + 0x100 * i for i, ok in enumerate(mem) if ok]
        idx = [cand.index(n) if n in cand else (-1 if n == 0 else -2) for n in nodes[:nh + 1]]
        print("%s ret=%s idx=%s%s" % (name, "FAIL" if r["ret"] == "FAIL" else "ok", ",".join(map(str, idx)), " ERR" if r["err"] else ""))


FAMILIES = {"hood": (hood_spec, hood_print), "dist": (dist_spec, dist_print)}


# ---- turf: message 0xC of 0x4C9A60 --------------------------------------------------------------------------------
S_B0, S_A4, S_148 = 0x401023, 0x401028, 0x40102D
TYPES = [0, 1, 0xC, 0x12, 0x13, 0x14, 0x15, 0x19, 0x1A, 0x1B, 0x1C, 0x1D]
TURF = []
for typ in TYPES:
    for cls in (0x1C, 0x1D, 0x1F):
        for same in (0, 1):
            for odds in (0, 1):
                for armed in (0, 1):
                    if cls != 0x1C and (same or armed != odds):
                        continue
                    TURF.append(("t%x_%x_%d_%d_%d" % (typ, cls, same, odds, armed), typ, cls, same, odds, armed))


def turf_spec():
    spec = []
    for name, typ, cls, same, odds, armed in TURF:
        spec += ["case " + name, "func 4c9a60", "this %x" % ME, "arg %x" % TGT, "arg c"] + person(ME, VTM, 0x1C, 100, 100)
        spec += [w(ME + 0x84, 1, 4), w(ME + 0x54, ORD, 4), w(ORD + 0x10, typ, 1), w(ORD + 0x0C, 0, 4),
                 w(VTM + 0xB0, S_B0, 4), w(VTM + 0xA4, S_A4, 4), w(VTM + 0x148, S_148, 4)]
        spec += person(TGT, VTM, cls, 101, 100) + [w(TGT + 0x84, 1 if same else 2, 4), w(TGT + 8, 0x678, 2), w(0x20700000, 0x1234, 4), w(0x20700004, 0x56, 2)]
        spec += ["stub %x:0:0" % S_B0, "stub %x:0:0" % S_A4, "stub %x:0:%x" % (S_148, armed), "stub 4c72e0:4:%x" % odds,
                 "stub 4c8a70:4:0", "stub 5d6eb0:8:20700000", "ctor 568670 0 20100800", "hit 4c8a70", "stub 4c5d70:0:0", "hit 4c5d70",
                 "read 10000000 34"]
        spec += ["end"]
    return spec


def turf_print(res):
    import struct
    for name, typ, cls, same, odds, armed in TURF:
        r = res[name]
        o = r["read"].get(0x10000000, b"\0" * 0x30)
        took = 0x4C8A70 in r["hits"]
        nxt = 0x4C5D70 in r["hits"]
        new = "-"
        if took:
            flags, t = struct.unpack_from("<I", o, 0xC)[0], o[0x10]
            x, y, f = struct.unpack_from("<hhh", o, 0x14)
            new = "%x/%x/%x,%x,%x/%x" % (t, flags, x, y, f, struct.unpack_from("<I", o, 0x1C)[0])
        print("%s ret=%s take=%d next=%d order=%s%s" % (name, "FAIL" if r["ret"] == "FAIL" else "ok", took, nxt, new, " ERR" if r["err"] else ""))


FAMILIES["turf"] = (turf_spec, turf_print)


if __name__ == "__main__":
    for fam in sys.argv[1:]:
        f_spec, f_print = FAMILIES[fam]
        f_print(run(f_spec()))
