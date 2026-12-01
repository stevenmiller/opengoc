# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for sim::tick::hood_goals (docs/systems/behaviour.md section 13): Person_die 0x5DB940 (fall
direction), Person_begin_dying 0x5DB7A0 and Hood_set_shoot_phase 0x6F63F0; `search-*`: Hood_search_tile 0x6F6EB0
(the tile part of slot +0xBC, 0x6F7230).

    python -I tools/tickgoalcases.py spec <out spec> <out sine.bin>
    tools\\ghidra.ps1 -Proj 6 EmuMap.java <game dir> <spec>  > out.txt
    python -I tools/tickgoalcases.py gold <out.txt>      > crates/sim/src/tick/hood_goals_gold.rs
    python -I tools/tickgoalcases.py search-spec <out spec> <out sine.bin>
    python -I tools/tickgoalcases.py search-gold <out.txt> > crates/sim/src/tick/hood_search_gold.rs

Search cases: the looker is the person (gang +0x84, intelligence +0x80, slot +0x40 a stub returning 0); the
tile's list +0x20 holds up to three entities 0x26000000 + k*0x100 (+0x14 next): plain ones (class 0x10), the
wanted person (TARGET) or a car (class 0x0D, passenger nodes 0x26800000 + k*0x10 at +0x28: [obj, next]);
the line of sight 0x609200 is stubbed to the case's answer, the reports 0x481000 / 0x4386E0 are stubs.

Memory image: goalcases.py's (fake game, person 0x23000000 with its order and goal list, a tile whose slot +0x20
returns 0 = street, street kind byte +0x29 set per case). Person_die's alarm slot +0x88 is the real 0x5DD630
stubbed (16 argument bytes); slot +0x80 is the real Person_start_goal (its draws follow Person_die's).
"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec_ = importlib.util.spec_from_file_location("goalcases", os.path.join(HERE, "goalcases.py"))
gc = importlib.util.module_from_spec(spec_)
spec_.loader.exec_module(gc)

PERSON, ORDER, PVT, TARGET = gc.PERSON, gc.ORDER, gc.PVT, gc.TARGET


def die_cases():
    """(name, seed, head goal (kind, b8, b9, bC, bD) or None, street kind or None (building tile), facing)"""
    cs = []
    heads = [None, (2, 1, 0, 0, 0), (2, 0xFF, 0xFF, 0, 0), (2, 0, 1, 0, 0), (5, 0, 0, 1, 0xFF), (1, 0, 0, 0, 0)]
    k = 0
    for street in (0, 1, 2, 3, 4, 5, 6, 7, 9, None):
        for h in heads:
            k += 1
            cs.append(("die%d" % k, 0x1000 + 37 * k, h, street, 0))
    return cs


def dying_cases():
    return [("dying%d" % k, 0x2000 + 11 * k, d) for k, d in enumerate(range(8))]


def phase_cases():
    cs = []
    k = 0
    for old in range(6):
        for new in range(6):
            k += 1
            cs.append(("phase%d" % k, old, new, (9, 1, 3, 10)[k % 4], 0x40000 if k % 3 == 0 else 0, k % 16))
    return cs


def spec(out, sinfile):
    for (name, seed, head, street, facing) in die_cases():
        out.append("case %s" % name)
        out.append("func 5db940")
        out.append("this %x" % PERSON)
        out.append("seed %x" % seed)
        gc.base(out, sinfile)
        out.append("stub 5dd630:16:0")
        gc.w(out, PVT + 0x88, 0x5DD630, 4)
        gc.person(out, 10, 10, 48, 48, dir_=facing)
        recs = [] if head is None else [{5: (head[0], 1), 8: (head[1], 1), 9: (head[2], 1), 0xC: (head[3], 1), 0xD: (head[4], 1)}]
        gc.goals(out, recs)
        gc.w(out, gc.TILE + 0x29, 0x30 if street is None else street, 1)
        out.append("goals %x" % (ORDER + 0x54))
        out.append("read %x 112" % PERSON)
        out.append("end")
    for (name, seed, d) in dying_cases():
        out.append("case %s" % name)
        out.append("func 5db7a0")
        out.append("this %x" % PERSON)
        out.append("seed %x" % seed)
        gc.base(out, sinfile, dirs=8)
        gc.person(out, 10, 10, 48, 48, dir_=d)
        gc.goals(out, [])
        out.append("goals %x" % (ORDER + 0x54))
        out.append("read %x 112" % PERSON)
        out.append("end")
    for (name, old, new, weapon, flags, d) in phase_cases():
        out.append("case %s" % name)
        out.append("func 6f63f0")
        out.append("this %x" % PERSON)
        out.append("arg %x" % new)
        gc.base(out, sinfile, dirs=16, frames=8)
        gc.person(out, 10, 10, 48, 48, dir_=d, frame=5, body=0, action=2, flags=flags)
        gc.w(out, PERSON + 0x0A, 0x1D, 1)
        gc.w(out, PERSON + 0xC4, weapon, 1)
        gc.w(out, PERSON + 0xC5, 7, 1)
        gc.goals(out, [{5: (3, 1), 0xC: (old, 1), 0xD: (3, 1)}])
        out.append("read %x 112" % PERSON)
        out.append("read %x 200" % PERSON)
        out.append("read %x 40" % gc.GOALS)
        out.append("end")


SLOTS = [0x26000000 + k * 0x100 for k in range(3)]
NODES = 0x26800000


def search_cases():
    """(name, seed, layout, wanted class, life flag, los, seen byte, stealth, intelligence, gang)
    layout: tuple of 'T' (wanted), 'O' (other person), 'C' (car with passengers 'O', 'T'), 'c' (car without him)"""
    cs = []
    k = 0
    layouts = [("T",), ("O", "T"), ("C",), ("O", "c"), ("c", "T"), ("O",)]
    for lay in layouts:
        for cls in (0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x10, 0x12):
            for (life, los, seen) in ((0, 1, 0), (0, 1, 0xA6), (0, 0, 0), (0x10000000, 1, 0)):
                k += 1
                stealth = (k * 37) % 120
                intel = (k * 53) % 90
                cs.append(("search%d" % k, 0x3000 + 29 * k, lay, cls, life, los, seen, stealth, intel, k % 3))
    return cs


def search_spec(out, sinfile):
    for (name, seed, lay, cls, life, los, seen, stealth, intel, gang) in search_cases():
        out.append("case %s" % name)
        out.append("func 6f6eb0")
        out.append("this %x" % PERSON)
        for a in (10, 10, 0x10, 0, TARGET):
            out.append("arg %x" % a)
        out.append("seed %x" % seed)
        gc.base(out, sinfile)
        gc.person(out, 10, 10, 48, 48)
        w = lambda a, v, n: gc.w(out, a, v, n)
        w(PERSON + 0x0A, 0x1D, 1)
        w(PERSON + 0x80, intel, 1)
        w(PERSON + 0x84, gang, 4)
        w(PVT + 0x40, gc.S1, 4)
        out.append("stub 609200:8:%x" % los)
        out.append("stub 481000:8:0")
        out.append("stub 4386e0:12:0")
        # the wanted person
        w(TARGET + 0x0A, cls, 1)
        w(TARGET + 0x24, life, 4)
        w(TARGET + 0xB0, stealth, 1)
        w(TARGET + 0x5C + gang, seen, 1)
        gc.pos(out, TARGET + 4, 11, 10, 48, 48)
        objs = []
        nodes = 0
        for k, e in enumerate(lay):
            a = SLOTS[k]
            if e == "T":
                objs.append(TARGET)
                continue
            w(a, gc.TVT, 4)
            w(a + 0x0A, 0x0D if e in "Cc" else 0x10, 1)
            if e in "Cc":
                ps = []
                o = a + 0x80  # a plain passenger object
                w(o, gc.TVT, 4)
                w(o + 0x0A, 0x10, 1)
                ps.append(o)
                if e == "C":
                    ps.append(TARGET)
                prev = 0
                addrs = [NODES + (nodes + j) * 0x10 for j in range(len(ps))]
                nodes += len(ps)
                for j, q in enumerate(ps):
                    w(addrs[j], q, 4)
                    w(addrs[j] + 4, addrs[j + 1] if j + 1 < len(ps) else 0, 4)
                    w(addrs[j] + 8, prev, 4)
                    prev = addrs[j]
                w(a + 0x28, addrs[0], 4)
                w(a + 0x2C, addrs[-1], 4)
            objs.append(a)
        for k, a in enumerate(objs):
            w(a + 0x14, objs[k + 1] if k + 1 < len(objs) else 0, 4)
        w(gc.TILE + 0x20, objs[0] if objs else 0, 4)
        out.append("end")


def search_emit(cases):
    o = ["// Generated by tools/tickgoalcases.py search-gold (EmuMap on the original 0x6F6EB0); do not edit."]
    o.append("/// (name, seed, layout, wanted class, life flags, los, seen byte, stealth, intelligence, gang, found, draws)")
    o.append("pub const GOLD_SEARCH: &[(&str, u32, &str, u8, u32, bool, u8, u8, u8, u8, bool, usize)] = &[")
    for (name, seed, lay, cls, life, los, seen, stealth, intel, gang) in search_cases():
        c = cases[name]
        found = c["eax"] == TARGET
        assert c["eax"] in (0, TARGET), (name, hex(c["eax"]))
        o.append("    (\"%s\", 0x%X, \"%s\", 0x%X, 0x%X, %s, 0x%X, %d, %d, %d, %s, %d)," % (
            name, seed, "".join(lay), cls, life, "true" if los else "false", seen, stealth, intel, gang,
            "true" if found else "false", len(c["rand"])))
    o.append("];")
    return "\n".join(o)


def parse(path):
    cases, cur = {}, None
    for line in open(path, encoding="utf-8-sig", errors="replace"):
        line = line.strip()
        if line.startswith("case "):
            cur = {"rand": [], "reads": [], "goals": []}
            cases[line[5:]] = cur
        elif cur is None:
            continue
        elif line.startswith("returned "):
            cur["eax"] = int(line.split("EAX=")[1].split()[0], 16)
        elif line.startswith("rand#"):
            cur["rand"].append(int(line.split("value=")[1]))
        elif line.startswith("goal "):
            cur["goals"].append([int(x) for x in line.split()[1:]])
        elif line.startswith("read "):
            cur["reads"].append([int(x) for x in line.split("=")[1].split()])
    return cases


def emit(cases):
    o = ["// Generated by tools/tickgoalcases.py gold (EmuMap on the original); do not edit."]
    dc = die_cases()
    o.append("/// (name, seed, head (kind, +8, +9, +0xC, +0xD), street kind (None = 0x30), draws, die goal (+8, +9), action)")
    o.append("pub const GOLD_DIE: &[(&str, u32, Option<(u8, i8, i8, i8, i8)>, Option<u8>, usize, (i8, i8), u8)] = &[")
    for (name, seed, head, street, facing) in dc:
        c = cases[name]
        g = c["goals"][0]
        hs = "None" if head is None else "Some((%d, %d, %d, %d, %d))" % tuple(x if x < 128 else x - 256 for x in head)
        o.append("    (\"%s\", 0x%X, %s, %s, %d, (%d, %d), 0x%X)," % (name, seed, hs, "None" if street is None else "Some(%d)" % street,
                                                                    len(c["rand"]), g[2], g[3], c["reads"][0][0x11]))
    o.append("];")
    o.append("/// (name, seed, facing, draws, die goal (+8, +9))")
    o.append("pub const GOLD_DYING: &[(&str, u32, u8, usize, (i8, i8))] = &[")
    for (name, seed, d) in dying_cases():
        c = cases[name]
        g = c["goals"][0]
        o.append("    (\"%s\", 0x%X, %d, %d, (%d, %d))," % (name, seed, d, len(c["rand"]), g[2], g[3]))
    o.append("];")
    o.append("/// (old, new, weapon, flags, facing) -> (dir, frame, dir2, action, body, +0xC5, goal +0xC, goal +0xD)")
    o.append("pub const GOLD_PHASE: &[((u8, u8, u8, u32, u8), (u8, u8, u8, u8, u8, u8, u8, u8))] = &[")
    for (name, old, new, weapon, flags, d) in phase_cases():
        c = cases[name]
        p, big, g = c["reads"][0], c["reads"][1], c["reads"][2]
        o.append("    ((%d, %d, %d, 0x%X, %d), (%d, %d, %d, %d, %d, %d, %d, %d))," % (
            old, new, weapon, flags, d, p[0xE], p[0xF], p[0x10], p[0x11], p[0x58], big[0xC5], g[0xC], g[0xD]))
    o.append("];")
    return "\n".join(o)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        import struct
        with open(sys.argv[3], "wb") as f:
            f.write(struct.pack("<321i", *gc.sine_row()))
        out = []
        spec(out, sys.argv[3])
        open(sys.argv[2], "w").write("\n".join(out) + "\n")
    elif sys.argv[1] == "search-spec":
        import struct
        with open(sys.argv[3], "wb") as f:
            f.write(struct.pack("<321i", *gc.sine_row()))
        out = []
        search_spec(out, sys.argv[3])
        open(sys.argv[2], "w").write("\n".join(out) + "\n")
    elif sys.argv[1] == "search-gold":
        print(search_emit(parse(sys.argv[2])))
    else:
        print(emit(parse(sys.argv[2])))
