# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the patrol rules (docs/systems/patrols.md): runs original functions on fabricated objects
with EmuCases.java (-Proj 5) and prints one result line per case, the golden values of
crates/sim/tests/patrol_golden.rs.

    python -I tools/patrolcase.py <family> [...]      families: consider pick point answer stop alloc pace phase

Layout: officer 0x20000000, hoods 0x20001000 + 0x400·i (fake vtables at 0x20100000 + 0x400·i), orders /
goal lists 0x20200000 + 0x100·i, a game image (tools/mapcase.py) at 0x21000000 where a map is needed.
"""
import os
import re
import struct
import subprocess
import os as _o, sys as _s; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__))); import pe_emu  # GOC_EMU=pe switch
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapcase  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OFF, HOOD, VT, ORD = 0x20000000, 0x20001000, 0x20100000, 0x20200000
VT_POLICE = 0x77F530
# stub targets for fake vtable slots: thunk addresses that nothing else executes
STUB_B4 = [0x401005, 0x40100F, 0x401014, 0x401019, 0x40101E, 0x401023, 0x401028, 0x40102D]
STUB_94 = 0x401032


def run(spec_lines):
    tmp = tempfile.mkdtemp(prefix="patrolcase")
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec_lines) + "\n")
    out = pe_emu.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", os.environ.get("PATROLCASE_PROJ", "5"), "EmuCases.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    res, cur = {}, None
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": [], "ret": None, "read": {}, "hits": [], "lists": {}, "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"].append(int(l.split("value=")[1]) if "value=" in l else -1)
        elif l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            res[cur]["ret"] = int(m.group(2), 16) if m.group(1) == "true" else "FAIL"
        elif l.startswith("read "):
            addr, b = l[5:].split(" =")
            res[cur]["read"][int(addr, 16)] = bytes(int(v) for v in b.split())
        elif l.startswith("count "):
            res[cur]["count"] = int(l[6:])
        elif l.startswith("goal "):
            res[cur].setdefault("goals", []).append([int(v) for v in l[5:].split()])
        elif l.startswith("hit "):
            res[cur]["hits"].append(int(l[4:], 16))
        elif l.startswith("list "):
            addr, b = l[5:].split(" =")
            res[cur]["lists"][int(addr, 16)] = [int(v, 16) for v in b.split()]
        elif "ERROR" in l or "Exception" in l or l.startswith("STOPPED") or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    return res


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


# ---------------------------------------------------------------------------------------------------------------
# Police_consider 0x519A30 (this = officer, arg = hood)


def hood(i, flags84=0, dead=False, shooting=-1, order_goal=None, pos=(10, 10)):
    """Lines for hood i: vtable with slot 0xB4 -> a stub returning `shooting`; optional order with a head goal."""
    h, vt = HOOD + 0x400 * i, VT + 0x400 * i
    lines = [w(h, vt, 4), w(vt + 0xB4, STUB_B4[i], 4), w(vt + 0x94, STUB_94, 4), "stub %x:0:%x" % (STUB_B4[i], shooting & 0xFFFFFFFF),
             w(h + 4, pos[0], 2), w(h + 6, pos[1], 2), w(h + 8, 0x3030, 2), w(h + 0x0A, 0x1D, 1),
             w(h + 0x24, 0x10000000 if dead else 0, 4), w(h + 0x84, flags84, 4)]
    if order_goal is not None:
        o, g = ORD + 0x100 * i, ORD + 0x100 * i + 0x80
        lines += [w(h + 0x54, o, 4), w(o + 0x54 + 8, g, 4), w(g + 5, order_goal, 1)]
    return lines


def officer(payroll=0, listed=(), count=None, pos=(10, 10)):
    lines = [w(OFF, VT_POLICE, 4), w(OFF + 4, pos[0], 2), w(OFF + 6, pos[1], 2), w(OFF + 8, 0x3030, 2), w(OFF + 0x0A, 0x11, 1),
             w(OFF + 0x90, payroll, 4)]
    for k, p in enumerate(listed):
        lines.append(w(OFF + 0x2C + 4 * k, p, 4))
    n = len(listed) if count is None else count
    lines.append(w(OFF + 0x28, (n & 3) << 5, 4))
    return lines


CONSIDER = [
    # name, officer kwargs, hood kwargs, line of sight
    ("c_shoot", {}, {"shooting": 2}, 0),
    ("c_shoot_dead_payroll", {"payroll": 1}, {"shooting": 0xF, "dead": True, "flags84": 0}, 0),
    ("c_payroll", {"payroll": 2}, {"flags84": 0x41}, 1),
    ("c_payroll_other", {"payroll": 1}, {"flags84": 0x41}, 1),
    ("c_wanted", {}, {"flags84": 0x40}, 1),
    ("c_wanted_nolos", {}, {"flags84": 0x40}, 0),
    ("c_copkiller_dead", {}, {"flags84": 0x20, "dead": True}, 1),
    ("c_wanted_listed", {"listed": [HOOD]}, {"flags84": 0x42}, 1),
    ("c_wanted_arrested", {}, {"flags84": 0xC0}, 1),
    ("c_plain", {}, {"flags84": 0x03}, 1),
    ("c_plain_shootgoal", {}, {"flags84": 0x03, "order_goal": 3}, 1),
    ("c_plain_walkgoal", {}, {"flags84": 0x03, "order_goal": 2}, 1),
    ("c_arrested_shootgoal", {}, {"flags84": 0x80, "order_goal": 3}, 1),
    ("c_gang15_wanted", {"payroll": 0xF}, {"flags84": 0x4F}, 1),
    ("c_wrap", {"listed": [0x20005000, 0x20005004, 0x20005008]}, {"flags84": 0x40}, 1),
]


def consider_spec():
    spec = []
    for name, ok, hk, los in CONSIDER:
        spec += ["case " + name, "func 519a30", "this %x" % OFF, "arg %x" % HOOD]
        spec += officer(**ok) + hood(0, **hk) + ["stub 609200:8:%x" % los, "read %x 20" % (OFF + 0x28), "end"]
    return spec


def consider_print(res):
    for name, *_ in CONSIDER:
        r = res[name]
        b = r["read"].get(OFF + 0x28)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        count = (b[0] >> 5) & 3
        slots = struct.unpack("<4I", b[4:20])
        print("%s count=%d slots=%s draws=%d" % (name, count, ",".join("%x" % s for s in slots), len(r["draws"])))


# ---------------------------------------------------------------------------------------------------------------
# Police_pick_target 0x51A8E0 with argument 0: prune (0x5A3F10 through the officer's +0x48), no scan (no order),
# then the pending person (+0x48 / +0x4C) or the nearest listed one.

PICK = [
    # name, people (pos, dead, flags), listed indices, los per person, pending index or None, pending flag +0x4C
    ("p_nearest", [((12, 10), 0, 0), ((11, 10), 0, 0), ((13, 13), 0, 0)], [0, 1, 2], [1, 1, 1], None, 0),
    ("p_tie_first", [((12, 10), 0, 0), ((10, 12), 0, 0)], [0, 1], [1, 1], None, 0),
    ("p_far", [((19, 10), 0, 0), ((10, 30), 0, 0)], [0, 1], [1, 1], None, 0),
    ("p_dead_pruned", [((11, 10), 1, 0), ((12, 10), 0, 0), ((13, 10), 0, 0)], [0, 1, 2], [1, 1, 1], None, 0),
    ("p_prune_skip", [((25, 10), 0, 0), ((26, 10), 0, 0), ((11, 10), 0, 0)], [0, 1, 2], [1, 1, 1], None, 0),
    ("p_nolos", [((11, 10), 0, 0), ((12, 10), 0, 0)], [0, 1], [0, 0], None, 0),
    ("p_arrested_pruned", [((11, 10), 0, 0x80), ((12, 10), 0, 0)], [0, 1], [1, 1], None, 0),
    ("p_pending", [((15, 10), 0, 0), ((11, 10), 0, 0)], [1], [1, 1], 0, 0),
    ("p_pending_flag", [((15, 10), 0, 0), ((11, 10), 0, 0)], [1], [1, 1], 0, 1),
    ("p_pending_unseen", [((25, 10), 0, 0), ((11, 10), 0, 0)], [1], [1, 1], 0, 0),
]


def pick_spec():
    spec = []
    for name, people, listed, los, pend, pflag in PICK:
        spec += ["case " + name, "func 51a8e0", "this %x" % OFF, "arg 0"]
        spec += officer(listed=[HOOD + 0x400 * i for i in listed])
        for i, (pos, dead, fl) in enumerate(people):
            spec += hood(i, flags84=fl, dead=bool(dead), pos=pos)
        if pend is not None:
            spec += [w(OFF + 0x48, HOOD + 0x400 * pend, 4), w(OFF + 0x4C, pflag, 1)]
        # line of sight per target: Pos_line_of_sight(this = officer pos, arg = person pos) - one stub can not
        # tell them apart, so the cases use one value for all (los list must be uniform) or use the prune order
        spec += ["stub 609200:8:%x" % los[0]]
        spec += ["read %x 20" % (OFF + 0x28), "read %x 8" % (OFF + 0x48), "hit %x" % STUB_94, "stub %x:4:0" % STUB_94, "end"]
    return spec


def pick_print(res):
    for name, *_ in PICK:
        r = res[name]
        b = r["read"].get(OFF + 0x28)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        count = (b[0] >> 5) & 3
        slots = struct.unpack("<4I", b[4:20])
        print("%s ret=%x count=%d slots=%s pending=%x told=%d" % (
            name, r["ret"] if isinstance(r["ret"], int) else -1, count, ",".join("%x" % s for s in slots),
            struct.unpack("<I", r["read"][OFF + 0x48][:4])[0], len(r["hits"])))


# ---------------------------------------------------------------------------------------------------------------
# Patrol_pick_point 0x748830 (this = detective, arg = result Pos) on a fabricated map

GAME = 0x21000000
GRID = 0x20300000
RESULT = 0x20300100
POINT = [
    # name, map file, seed, grid w, h, set blocks
    ("pt_one_a", "crates/sim/src/path_maps/town4.txt", "1234", 4, 4, [(1, 1)]),
    ("pt_one_b", "crates/sim/src/path_maps/town4.txt", "99", 4, 4, [(1, 1)]),
    ("pt_two", "crates/sim/src/path_maps/town4.txt", "5", 4, 4, [(0, 1), (2, 2)]),
    ("pt_avenue", "crates/sim/src/path_maps/town4.txt", "777", 4, 4, [(3, 0), (2, 3)]),
    ("pt_all", "crates/sim/src/path_maps/town4.txt", "42", 4, 4, [(x, y) for x in range(4) for y in range(4)]),
    ("pt_wide", "crates/sim/src/path_maps/town4.txt", "31337", 40, 32, [(2, 2)]),
    ("pt_wide_out", "crates/sim/src/path_maps/town4.txt", "8", 40, 32, [(5, 5), (1, 2)]),
]


def grid_bytes(gw, gh, bits):
    data = bytearray((gw * gh + 7) // 8)
    for x, y in bits:
        i = y * gw + x
        data[i >> 3] |= 0x80 >> (i & 7)
    return bytes(data)


def point_spec():
    tmp = tempfile.mkdtemp(prefix="patrolmap")
    spec, images = [], {}
    for name, mapfile, seed, gw, gh, bits in POINT:
        if mapfile not in images:
            images[mapfile] = os.path.join(tmp, "map%d.bin" % len(images))
            open(images[mapfile], "wb").write(mapcase.image(mapcase.parse_map(mapfile)))
        gpath = os.path.join(tmp, name + "_grid.bin")
        open(gpath, "wb").write(grid_bytes(gw, gh, bits))
        spec += ["case " + name, "func 748830", "seed " + seed, "load %x %s" % (GAME, images[mapfile]),
                 "w 7c0024 %x 4" % GAME, "this %x" % OFF, "arg %x" % RESULT,
                 w(OFF + 0x54, ORD, 4), w(ORD + 0x28, GRID + 0x40, 4), w(ORD + 0x2C, gw, 4), w(ORD + 0x30, gh, 4),
                 w(ORD + 0x34, (gw * gh + 7) // 8, 4), "load %x %s" % (GRID + 0x40, gpath), "read %x 6" % RESULT, "end"]
    return spec


def point_print(res):
    for name, *_ in POINT:
        r = res[name]
        b = r["read"].get(RESULT)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        print("%s pos=%s draws=%d" % (name, ",".join(map(str, struct.unpack("<hhbb", b))), len(r["draws"])))


# ---------------------------------------------------------------------------------------------------------------
# Police_allocate_patrols 0x577450 (this = police) on fabricated blocks, pool and cell lists. The constructors and
# copies of new patrols / pool policemen are stubbed (their objects are zero-filled heap memory), so is the start
# position 0x74A770 (no draws) and the order 0x745860.

POLICE, MAYOR, OFFS, NODES, VT_OFF, STUB_DEL = 0x22000000, 0x22100000, 0x23000000, 0x24000000, 0x22200000, 0x401037
BLOCKS = 0x21020000
PTRS = 0x21010000
ALLOC_STUBS = ["519950:4:ecx", "748a60:4:ecx", "569230:0:0", "745860:4:1", "74a770:4:0", "566a50:0:0",
               "%x:0:0" % STUB_DEL]
# new policemen / detectives: zero-filled heap objects with the fake vtable (slot 8 = the stubbed delete)
ALLOC_CTORS = ["ctor 5160d0 0 %x" % VT_OFF, "ctor 742380 0 %x" % VT_OFF]


def officers_lines(base_index, atts):
    """Fake policemen OFFS + 0x100*i with hostility/fear bytes (+0x18+g / +0x1C+g)."""
    lines = []
    for k, (host, fear) in enumerate(atts):
        o = OFFS + 0x100 * (base_index + k)
        lines += [w(o, VT_OFF, 4)]
        for g in range(4):
            lines += [w(o + 0x18 + g, host[g], 1), w(o + 0x1C + g, fear[g], 1)]
    return lines


def list_lines(header, objs, node_base):
    lines = []
    for k, o in enumerate(objs):
        n = node_base + 0x10 * k
        lines += [w(n, o, 4), w(n + 4, node_base + 0x10 * (k + 1) if k + 1 < len(objs) else 0, 4),
                  w(n + 8, node_base + 0x10 * (k - 1) if k > 0 else 0, 4)]
    if objs:
        lines += [w(header, node_base, 4), w(header + 4, node_base + 0x10 * (len(objs) - 1), 4), w(header + 0xC, len(objs), 4)]
    return lines


ALLOC = [
    # name, seed, blocks w, h, blocks {(bx, by): (density, f74, gangs bits)}, police (host[4], fear[4]),
    # mayor None / (host[4], fear[4]), pool [(host, fear)], cells {(cx, cy): [(host, fear)]}, patrols count (+0x144)
    ("a_shares", "11", 8, 8, {(0, 0): (200, 10, 1), (5, 1): (90, 0, 2), (2, 6): (30, 70, 0), (6, 6): (255, 255, 0xC)},
     ([100, 50, 0, 255], [0, 20, 10, 0]), None, [], {}, 23),
    ("a_mayor", "222", 12, 8, {(0, 0): (17, 3, 1), (9, 5): (90, 0, 4), (4, 4): (1, 1, 8)},
     ([10, 20, 30, 40], [40, 30, 20, 10]), ([200, 10, 30, 0], [0, 0, 100, 5]), [], {}, 90),
    ("a_zero", "3", 4, 4, {}, ([0] * 4, [0] * 4), None, [], {}, 0),
    # pool sorting: two single-gang cells, 9 policemen with ties
    ("b_sort", "4d2", 8, 4, {(0, 0): (100, 0, 1), (5, 2): (60, 0, 2)}, ([0] * 4, [0] * 4), None,
     [([10, 200, 0, 0], [0, 0, 0, 0]), ([50, 50, 0, 0], [0, 0, 0, 0]), ([10, 10, 0, 0], [0, 0, 0, 0]),
      ([90, 0, 0, 0], [0, 40, 0, 0]), ([50, 60, 0, 0], [0, 0, 0, 0]), ([0, 0, 0, 0], [30, 0, 0, 0]),
      ([10, 5, 0, 0], [0, 0, 0, 0]), ([255, 0, 0, 0], [0, 0, 0, 0]), ([50, 61, 0, 0], [0, 0, 0, 0])], {}, 0),
    ("b_sort2", "77", 8, 4, {(1, 1): (200, 0, 2), (6, 1): (10, 0, 1)}, ([0] * 4, [0] * 4), None,
     [([g * 37 % 101, g * 53 % 97, 0, 0], [g * 11 % 23, g * 7 % 19, 0, 0]) for g in range(13)], {}, 0),
    # several gangs in one cell (GP5): pass 0 tops it up, pass 1 dismisses everything; all attitudes equal
    ("b_multi", "abc", 8, 4, {(0, 0): (100, 0, 3), (5, 1): (50, 0, 2)}, ([0] * 4, [0] * 4), None,
     [([0] * 4, [0] * 4)] * 5, {(0, 0): [([0] * 4, [0] * 4)] * 2, (1, 0): [([0] * 4, [0] * 4)] * 7}, 0),
    ("b_sort_m", "4d2", 8, 4, {(0, 0): (100, 0, 1), (5, 2): (60, 0, 2)}, ([0] * 4, [0] * 4), ([0] * 4, [0] * 4),
     [([10, 200, 0, 0], [0, 0, 0, 0]), ([50, 50, 0, 0], [0, 0, 0, 0]), ([10, 10, 0, 0], [0, 0, 0, 0]),
      ([90, 0, 0, 0], [0, 40, 0, 0]), ([50, 60, 0, 0], [0, 0, 0, 0]), ([0, 0, 0, 0], [30, 0, 0, 0]),
      ([10, 5, 0, 0], [0, 0, 0, 0]), ([255, 0, 0, 0], [0, 0, 0, 0]), ([50, 61, 0, 0], [0, 0, 0, 0])], {}, 0),
    ("b_sort2_m", "77", 8, 4, {(1, 1): (200, 0, 2), (6, 1): (10, 0, 1)}, ([0] * 4, [0] * 4), ([0] * 4, [0] * 4),
     [([g * 37 % 101, g * 53 % 97, 0, 0], [g * 11 % 23, g * 7 % 19, 0, 0]) for g in range(13)], {}, 0),
]


def alloc_case(name, seed, bw, bh, blocks, police, mayor, pool, cells, patrols):
    tmp = tempfile.mkdtemp(prefix="patrolalloc")
    spec = ["case " + name, "func 577450", "seed " + seed, "this %x" % POLICE, "w 7c0024 %x 4" % GAME,
            w(GAME, PTRS, 4), w(GAME + 0x2C8, bw, 4), w(GAME + 0x2CC, bh, 4), w(0x902B38, 1320, 4),
            w(VT_OFF + 8, STUB_DEL, 4)]
    spec += ["stub " + x for x in ALLOC_STUBS] + ALLOC_CTORS
    for by in range(bh):
        for bx in range(bw):
            i = by * bw + bx
            ba = BLOCKS + 0x80 * i
            spec.append(w(PTRS + 4 * i, ba, 4))
            if (bx, by) in blocks:
                d, f74, gb = blocks[(bx, by)]
                spec += [w(ba + 0x68, d, 1), w(ba + 0x74, f74, 1)] + [w(ba + 0x6A + g, 1, 1) for g in range(4) if gb >> g & 1]
    host, fear = police
    spec += [w(POLICE + 0x60 + g, host[g], 1) for g in range(4)] + [w(POLICE + 0x64 + g, fear[g], 1) for g in range(4)]
    if mayor:
        spec += [w(GAME + 0x2A4, MAYOR, 4)]
        spec += [w(MAYOR + 0x60 + g, mayor[0][g], 1) for g in range(4)] + [w(MAYOR + 0x64 + g, mayor[1][g], 1) for g in range(4)]
    spec += officers_lines(0, pool) + list_lines(POLICE + 0x1B8, [OFFS + 0x100 * k for k in range(len(pool))], NODES)
    spec.append(w(POLICE + 0x144, patrols, 4))
    idx = len(pool)
    for n, ((cx, cy), atts) in enumerate(sorted(cells.items())):
        spec += officers_lines(idx, atts)
        spec += list_lines(POLICE + 0x1D8 + 0x100 * cx + 0x20 * cy, [OFFS + 0x100 * (idx + k) for k in range(len(atts))],
                           NODES + 0x1000 * (n + 1))
        idx += len(atts)
    spec += ["read %x 16" % (POLICE + 0xED8), "list %x 200" % (POLICE + 0x1B8)]
    for cx in range(bw // 4):
        for cy in range(bh // 4):
            spec.append("list %x 50" % (POLICE + 0x1D8 + 0x100 * cx + 0x20 * cy))
    spec.append("end")
    return spec


def alloc_spec():
    spec = []
    for c in ALLOC:
        spec += alloc_case(*c)
    return spec


def obj_name(a):
    if OFFS <= a < OFFS + 0x100000:
        return "o%d" % ((a - OFFS) // 0x100)
    return "N"


def alloc_print(res):
    for c in ALLOC:
        name, bw, bh = c[0], c[2], c[3]
        r = res[name]
        b = r["read"].get(POLICE + 0xED8)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        cells = []
        for cx in range(bw // 4):
            for cy in range(bh // 4):
                v = r["lists"].get(POLICE + 0x1D8 + 0x100 * cx + 0x20 * cy, [])
                if v:
                    cells.append("%d,%d:%s" % (cx, cy, "/".join(obj_name(a) for a in v)))
        print("%s draws=%d per_gang=%s pool=%s cells=%s" % (
            name, len(r["draws"]), ",".join(map(str, struct.unpack("<4i", b))),
            "/".join(obj_name(a) for a in r["lists"].get(POLICE + 0x1B8, [])), " ".join(cells)))


# ---------------------------------------------------------------------------------------------------------------
# Gangster_answer_arrest 0x4D9FB0 up to the value v (jump 0x4DA0D8 -> the epilogue 0x4DA974: returns v)

ARRESTER, TILE, VT_TILE = 0x20009000, 0x2000A000, 0x2000B000
STUB_148, STUB_TILE20 = 0x40103C, 0x401041
ANSWER = [
    # name, seed, arrester type, its squad count, own count, stat80, shooting, on type-10 business, can resist
    ("an_even", "1", 0x12, 3, 3, 100, 0, 0, 1),
    ("an_outnumbered", "2", 0x12, 6, 1, 100, 0, 0, 1),
    ("an_edge_plus", "3", 0x14, 4, 1, 50, 0, 0, 1),
    ("an_edge_zero", "4", 0x14, 4, 2, 50, 0, 0, 1),
    ("an_strong", "5", 0x12, 1, 5, 200, 0, 0, 1),
    ("an_strong_edge", "6", 0x1C, 1, 4, 200, 0, 0, 1),
    ("an_shooting", "7", 0x12, 9, 0, 255, 1, 0, 1),
    ("an_business", "8", 0x12, 0, 9, 0, 0, 1, 1),
    ("an_cannot", "9", 0x1F, 0, 9, 0, 0, 1, 0),
    ("an_low", "a", 0x12, 2, 2, 0, 0, 0, 1),
]


def answer_spec():
    spec = []
    for name, seed, atype, acount, own, stat, shooting, biz, can in ANSWER:
        cnt_off = {0x12: 0xA4, 0x14: 0xA0}.get(atype, 0x120)
        spec += ["case " + name, "func 4d9fb0", "seed " + seed, "this %x" % HOOD, "arg %x" % ARRESTER,
                 "w 7c0024 %x 4" % GAME, w(HOOD, VT, 4), w(VT + 0x148, STUB_148, 4), "stub %x:0:%x" % (STUB_148, can),
                 w(HOOD + 0x0A, 0x1C, 1), w(HOOD + 0x120, own, 4), w(HOOD + 0x80, stat, 1), w(HOOD + 4, 10, 2), w(HOOD + 6, 10, 2),
                 w(ARRESTER + 0x0A, atype, 1), w(ARRESTER + cnt_off, acount, 4), "jump J4da0d8:4da974"]
        if shooting:
            o, g = ORD, ORD + 0x80
            spec += [w(HOOD + 0x54, o, 4), w(o + 0x5C, g, 4), w(g + 5, 3, 1)]
        if biz:
            spec += ["stub 664d50:8:%x" % TILE, w(TILE, VT_TILE, 4), w(VT_TILE + 0x20, STUB_TILE20, 4),
                     "stub %x:0:2" % STUB_TILE20, w(TILE + 0x54, 10, 1)]
        else:
            spec += ["stub 664d50:8:0"]
        spec.append("end")
    return spec


def answer_print(res):
    for name, *_ in ANSWER:
        r = res[name]
        v = r["ret"]
        if not isinstance(v, int):
            print(name, "NO RESULT", r["err"][:3])
            continue
        print("%s v=%d draws=%s" % (name, struct.unpack("<i", struct.pack("<I", v))[0], ",".join(map(str, r["draws"]))))


# ---------------------------------------------------------------------------------------------------------------
# Detective_stop 0x7496F0 up to the whistle (jump 0x749849 -> the epilogue with EAX = 2; 0 = ignored)

STOP = [
    # name, hood pos (x, y, sx, sy), prisoner, order type or None, hood type, flags, suspicion, payroll, host, fear
    ("st_far", (12, 10, 0x30, 0x30), 0, None, 0x1D, 0x01, 0, 0, 100, 0),
    # (0x30, 0x20) would be 192.66 sub-units: the emulator's __ftol rounds (193, ignored) where the x87 code
    # truncates (192) - p-code ignores the rounding-control word; so the case stays below 192.5
    ("st_near", (12, 10, 0x30, 0x24), 0, None, 0x1D, 0x01, 0, 0, 100, 0),
    ("st_prisoner", (10, 11, 0x30, 0x30), 1, None, 0x1D, 0x01, 0, 0, 100, 0),
    ("st_busy", (10, 11, 0x30, 0x30), 0, 0x21, 0x1D, 0x01, 0, 0, 100, 0),
    ("st_patrol", (10, 11, 0x30, 0x30), 0, 0x0E, 0x1D, 0x01, 0, 0, 100, 0),
    ("st_afraid", (10, 11, 0x30, 0x30), 0, None, 0x1C, 0x02, 10, 0, 50, 61),
    ("st_equal", (10, 11, 0x30, 0x30), 0, None, 0x1C, 0x02, 11, 0, 50, 61),
    ("st_payroll", (10, 11, 0x30, 0x30), 0, None, 0x1C, 0x02, 74, 4, 50, 61),
    ("st_payroll_ok", (10, 11, 0x30, 0x30), 0, None, 0x1C, 0x02, 75, 4, 50, 61),
    ("st_negsusp", (10, 11, 0x30, 0x30), 0, None, 0x1D, 0x00, -5, 0, 0, 0),
    ("st_nogang", (10, 11, 0x30, 0x30), 0, None, 0x1D, 0x0F, 0, 0, 0, 255),
    ("st_arrested", (10, 11, 0x30, 0x30), 0, None, 0x1D, 0x81, 0, 0, 0, 255),
    ("st_civilian", (10, 11, 0x30, 0x30), 0, None, 0x10, 0x01, 0, 0, 0, 255),
]


def stop_spec():
    spec = []
    for name, pos, pris, order, htype, flags, susp, payroll, host, fear in STOP:
        g = flags & 0x1F
        spec += ["case " + name, "func 7496f0", "this %x" % OFF, "arg %x" % HOOD, "w 7c0024 %x 4" % GAME,
                 w(OFF + 4, 10, 2), w(OFF + 6, 10, 2), w(OFF + 8, 0x3030, 2), w(OFF + 0xBC, pris, 4), w(OFF + 0x90, payroll, 4),
                 w(HOOD + 4, pos[0], 2), w(HOOD + 6, pos[1], 2), w(HOOD + 8, pos[2], 1), w(HOOD + 9, pos[3], 1),
                 w(HOOD + 0x0A, htype, 1), w(HOOD + 0x84, flags, 4), w(HOOD + 0x7C, susp, 2), "jump J749849:749c4d:EAX~2"]
        if g < 4:
            spec += [w(OFF + 0x18 + g, host, 1), w(OFF + 0x1C + g, fear, 1)]
        if order is not None:
            spec += [w(OFF + 0x54, ORD, 4), w(ORD + 0x10, order, 1)]
        spec += ["stub 6abea0:32:0", "end"]
    return spec


def stop_print(res):
    for name, *_ in STOP:
        r = res[name]
        print("%s ret=%s" % (name, r["ret"] if isinstance(r["ret"], int) else ("FAIL", r["err"][:2])))


# ---------------------------------------------------------------------------------------------------------------
# Officer_keep_pace 0x51AB90 (this = squad policeman). Goal lists: list object at order +0x54, head at list +8;
# a tail goal's own list pointer at goal +0xC (head at list +8). Sprite_anim_index 0x48A750 is stubbed (returns
# 0x77), Pos_on_pavement 0x606450 returns `pav`, GoalList_push_stop 0x565C30 and slot +0x80 (0x519470) are
# stubbed and logged.

DET, G1, G2, G3, L1 = 0x20009000, 0x20200080, 0x202000C0, 0x20200180, 0x20200200
PACE = [
    # name, action, me (x, y, sx, sy), mine (kind, dx, dy, run) or tail (6, dx, dy, run), boss pos,
    # boss goal (kind, dx, dy, run) / None / "noorder", pav
    ("k_lead_run", 0, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("k_lead_edge", 0, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (10, 10, 0x70, 0x30), (2, 1, 0, 0), 1),
    ("k_lead_edge1", 0, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (10, 10, 0x71, 0x30), (2, 1, 0, 0), 1),
    ("k_behind_stop", 0, (11, 10, 0x30, 0x30), (2, 1, 0, 0), (10, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("k_behind_nopav", 0, (11, 10, 0x30, 0x30), (2, 1, 0, 0), (10, 10, 0x30, 0x30), (2, 1, 0, 0), 0),
    ("k_run_close", 1, (10, 10, 0x30, 0x30), (2, 0, -1, 0), (10, 10, 0x30, 0x30 - 0x1F), (2, 0, -1, 0), 1),
    ("k_run_behind", 1, (10, 9, 0x30, 0x30), (2, 0, 1, 0), (10, 9, 0x30, 0x0F), (2, 0, 1, 0), 1),
    ("k_stand_lead", 2, (10, 10, 0x30, 0x30), (2, -1, 0, 0), (10, 10, 0x30 - 0x2B, 0x30), (2, -1, 0, 0), 1),
    ("k_stand_close", 2, (10, 10, 0x30, 0x30), (2, -1, 0, 0), (10, 10, 0x30 - 0x2A, 0x30), (2, -1, 0, 0), 1),
    ("k_diag", 1, (10, 10, 0x30, 0x30), (2, 1, 1, 0), (12, 12, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("k_boss_runs", 1, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (12, 10, 0x30, 0x30), (2, 1, 0, 1), 1),
    ("k_boss_noorder", 1, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (12, 10, 0x30, 0x30), "noorder", 1),
    ("k_boss_stop", 1, (10, 10, 0x30, 0x30), (2, 1, 0, 0), (12, 10, 0x30, 0x30), (1, 0, 0, 0), 1),
    ("k_running_lead", 0, (10, 10, 0x30, 0x30), (2, 0, 1, 1), (10, 11, 0x30, 0x30), (2, 0, 1, 1), 1),
    ("k_running_behind", 1, (10, 11, 0x30, 0x30), (2, 0, 1, 1), (10, 10, 0x30, 0x30), (2, 0, 1, 0), 1),
    ("k_running_noorder", 0, (10, 10, 0x30, 0x30), (2, 0, 1, 1), (10, 11, 0x30, 0x30), "noorder", 1),
    ("k_tail_lead", 0, (10, 10, 0x30, 0x30), (6, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("k_not_walking", 0, (10, 10, 0x30, 0x30), (1, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("k_stand_far_behind", 2, (11, 10, 0x30, 0x30), (2, 1, 0, 0), (10, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
]


def goal_lines(g, kind, dx, dy, run):
    return [w(g + 5, kind, 1), w(g + 8, dx, 1), w(g + 9, dy, 1), w(g + 0x10, run, 1)]


def pace_spec():
    spec = []
    for name, action, me, mine, boss, bgoal, pav in PACE:
        spec += ["case " + name, "func 51ab90", "this %x" % OFF, w(OFF, VT_POLICE, 4), w(OFF + 0x0A, 0x11, 1),
                 w(OFF + 4, me[0], 2), w(OFF + 6, me[1], 2), w(OFF + 8, me[2], 1), w(OFF + 9, me[3], 1),
                 w(OFF + 0x11, action, 1), w(OFF + 0x59, 0x55, 1), w(OFF + 0x88, DET, 4), w(OFF + 0x54, ORD, 4),
                 w(ORD + 0x5C, G1, 4), w(DET + 4, boss[0], 2), w(DET + 6, boss[1], 2), w(DET + 8, boss[2], 1),
                 w(DET + 9, boss[3], 1)]
        kind, dx, dy, run = mine
        if kind == 6:
            spec += [w(G1 + 5, 6, 1), w(G1 + 0xC, L1, 4), w(L1 + 8, G2, 4)] + goal_lines(G2, 2, dx, dy, run)
        else:
            spec += goal_lines(G1, kind, dx, dy, run)
        if bgoal != "noorder":
            spec += [w(DET + 0x54, ORD + 0x100, 4)]
            if bgoal is not None:
                spec += [w(ORD + 0x100 + 0x5C, G3, 4)] + goal_lines(G3, *bgoal)
        spec += ["stub 48a750:8:77", "stub 606450:0:%x" % pav, "hit 565c30", "stub 565c30:8:0", "hit 519470",
                 "stub 519470:0:0", "read %x 1" % (OFF + 0x11), "read %x 1" % (OFF + 0x59), "end"]
    return spec


def pace_print(res):
    for name, *_ in PACE:
        r = res[name]
        a = r["read"].get(OFF + 0x11)
        if a is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        print("%s action=%d anim=%x stop=%d start=%d" % (name, a[0], r["read"][OFF + 0x59][0],
                                                       r["hits"].count(0x565C30), r["hits"].count(0x519470)))


# ---------------------------------------------------------------------------------------------------------------
# Officer_set_shoot_phase 0x5192D0 (this = officer, arg = phase). Sprite_anim_index 0x48A750 returns 3; the
# animation table game +0x858: animation 3 has `dirs` directions with frame counts `frames[d]`.

TBL, FRT = 0x21100000, 0x21101000
PHASE = [
    # name, head kind, old phase, new phase, body, weapon, dir, dir2, frame, dirs, frames per dir
    ("ph_start", 3, 2, 0, 9, 9, 3, 7, 2, 8, [6] * 16),
    ("ph_draw", 3, 0, 1, 0, 9, 3, 7, 2, 8, [6] * 16),
    ("ph_draw_ready", 3, 0, 1, 9, 9, 3, 7, 2, 8, [6] * 16),
    ("ph_aim16", 3, 1, 2, 9, 9, 5, 1, 2, 16, [6] * 16),
    ("ph_fire", 3, 2, 3, 9, 9, 10, 2, 2, 16, [6] * 16),
    ("ph_approach_body0", 3, 3, 4, 0, 9, 11, 3, 2, 8, [6] * 16),
    ("ph_approach_armed", 3, 3, 4, 9, 9, 11, 3, 2, 8, [6] * 16),
    ("ph_holster_from_aim", 3, 2, 5, 9, 9, 13, 5, 2, 8, [6] * 16),
    ("ph_holster_from_draw", 3, 1, 5, 9, 9, 6, 2, 2, 8, [6] * 16),
    ("ph_fold_dirs", 3, 0, 0, 9, 9, 9, 5, 2, 8, [6] * 16),
    ("ph_frame_reset_dir2", 0, 0, 0, 9, 9, 1, 5, 3, 8, [6, 6, 6, 6, 6, 2, 6, 6] + [6] * 8),
    ("ph_not_shoot", 2, 0, 3, 9, 9, 9, 5, 7, 16, [6] * 16),
    ("ph_seven", 3, 0, 7, 9, 9, 3, 7, 2, 8, [6] * 16),
]


def phase_spec():
    spec = []
    for name, kind, old, new, body, weapon, d, d2, frame, dirs, frames in PHASE:
        spec += ["case " + name, "func 5192d0", "this %x" % OFF, "arg %x" % new, "w 7c0024 %x 4" % GAME,
                 w(GAME + 0x858, TBL, 4), w(TBL + 4 + 3 * 0xC, dirs, 1), w(TBL + 8 + 3 * 0xC, FRT, 4),
                 w(TBL + 4 + 0x55 * 0xC, dirs, 1), w(TBL + 8 + 0x55 * 0xC, FRT, 4)]
        spec += [w(FRT + 4 + k * 0x10, f, 1) for k, f in enumerate(frames)]
        spec += [w(OFF, VT_POLICE, 4), w(OFF + 0x0A, 0x11, 1), w(OFF + 0x0E, d, 1), w(OFF + 0x0F, frame, 1),
                 w(OFF + 0x10, d2, 1), w(OFF + 0x11, 0x13, 1), w(OFF + 0x58, body, 1), w(OFF + 0x59, 0x55, 1),
                 w(OFF + 0x73, weapon, 1), w(OFF + 0x54, ORD, 4), w(ORD + 0x5C, G1, 4), w(G1 + 5, kind, 1),
                 w(G1 + 0xC, old, 1), "stub 48a750:8:3", "read %x 4" % (OFF + 0x0E), "read %x 1" % (OFF + 0x59),
                 "read %x 2" % (G1 + 0xC), "end"]
    return spec


def phase_print(res):
    for name, *_ in PHASE:
        r = res[name]
        b = r["read"].get(OFF + 0x0E)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        g = r["read"][G1 + 0xC]
        print("%s dir=%d frame=%d dir2=%d action=%d anim=%d phase=%d d=%d" % (name, b[0], b[1], b[2], b[3],
                                                                             r["read"][OFF + 0x59][0], g[0], g[1]))


# ---------------------------------------------------------------------------------------------------------------
# Chase step 0x747B30 (this = detective with a fake vtable; order at ORD with a fake vtable, target = hood 0).
# Stubbed: slots +0xC8 / +0x80 / +0xD0 (squad ready) / +0xBC (find near) / +0x44 (can see), the order's
# destructor, OrderQueue_pop 0x5691A0, GoalList_push_stop 0x565C30, push tail goal 0x565B00, GoalList_head
# 0x563190 (-> the fake goal CG), Order_plan 0x568870, Pos_is_building 0x6064C0, the hood's slot +0x30.

VT_DET, VT_ORD, CG = 0x20103000, 0x20103400, 0x20203000
CH_STUB = {"c8": 0x401037, "80": 0x40103C, "d0": 0x401041, "bc": 0x401046, "44": 0x40104B, "dtor": 0x401050,
           "h30": 0x401055}
CHASE = [
    # name, phase, flags extra, +0x20, hood (class, dead, flags84, pos), ready, find, see, building, goal bits,
    # gangster hoods
    ("ch_dead", 0, 0, 0, (0x1D, 1, 0x01, (12, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_arrested", 1, 0, 0, (0x1D, 0, 0x81, (12, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_done_bit", 2, 1, 0, (0x1D, 0, 0x01, (12, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_p0_notready", 0, 0, 0, (0x1D, 0, 0x01, (12, 10)), 0, 0, 0, 0, 0, 0),
    ("ch_p0_found", 0, 0, 5, (0x1C, 0, 0x01, (12, 10)), 1, 1, 0, 0, 0, 2),
    ("ch_p0_notfound", 0, 0, 5, (0x1C, 0, 0x01, (12, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_p0_lost", 0, 0, 5, (0x1F, 0, 0x02, (12, 10)), 1, 1, 0, 0, 0x40, 1),
    ("ch_p0_kept", 0, 0x20, 5, (0x1D, 0, 0x02, (12, 10)), 1, 0, 1, 0, 0x40, 0),
    ("ch_p1_building", 1, 0, 0, (0x1D, 0, 0x01, (10, 10)), 1, 0, 0, 1, 0, 0),
    ("ch_p1_building_other", 1, 0, 0, (0x1D, 0, 0x01, (11, 10)), 1, 0, 0, 1, 0, 0),
    ("ch_p1_count", 1, 0, 3, (0x1D, 0, 0x01, (11, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_p1_tail", 1, 0, 0, (0x1D, 0, 0x01, (11, 10)), 1, 0, 0, 0, 0, 0),
    ("ch_p2_alive", 2, 0, 0, (0x1D, 0, 0x01, (11, 10)), 1, 0, 0, 0, 0, 0),
]


def chase_spec():
    spec = []
    for name, ph, fx, c20, (hc, dead, f84, hpos), ready, find, see, bld, gbits, nh in CHASE:
        vt = VT + 0x400 * 0
        spec += ["case " + name, "func 747b30", "this %x" % OFF, "w 7c0024 %x 4" % GAME,
                 w(OFF, VT_DET, 4), w(OFF + 4, 10, 2), w(OFF + 6, 10, 2), w(OFF + 8, 0x3030, 2), w(OFF + 0x0A, 0x12, 1),
                 w(OFF + 0x54, ORD, 4), w(OFF + 0xA4, 3, 4),
                 w(ORD, VT_ORD, 4), w(ORD + 0x0C, (ph << 10) | fx, 4), w(ORD + 0x10, 0x1A, 1), w(ORD + 0x1C, HOOD, 4),
                 w(ORD + 0x20, c20, 4), w(CG + 0x18, gbits, 4), w(CG + 8, HOOD, 4),
                 w(HOOD, vt, 4), w(vt + 0x30, CH_STUB["h30"], 4), w(HOOD + 4, hpos[0], 2), w(HOOD + 6, hpos[1], 2),
                 w(HOOD + 0x0A, hc, 1), w(HOOD + 0x24, 0x10000000 if dead else 0, 4), w(HOOD + 0x84, f84, 4)]
        for k in range(nh):
            h2, node = HOOD + 0x400 * (k + 1), 0x20204000 + 0x10 * k
            spec += [w(h2 + 0x84, 0x01, 4), w(node, h2, 4), w(node + 4, node + 0x10 if k + 1 < nh else 0, 4)]
        if nh:
            spec += [w(HOOD + 0x114, 0x20204000, 4), w(HOOD + 0x120, nh, 4)]
        for slot, key in (("c8", "c8"), ("80", "80"), ("d0", "d0"), ("bc", "bc"), ("44", "44")):
            spec.append(w(VT_DET + int(slot, 16), CH_STUB[key], 4))
        spec += [w(VT_ORD, CH_STUB["dtor"], 4),
                 "stub %x:0:0" % CH_STUB["c8"], "stub %x:0:0" % CH_STUB["80"], "stub %x:0:%x" % (CH_STUB["d0"], ready),
                 "stub %x:12:%x" % (CH_STUB["bc"], HOOD if find else 0), "stub %x:4:%x" % (CH_STUB["44"], see),
                 "stub %x:4:0" % CH_STUB["dtor"], "stub %x:0:0" % CH_STUB["h30"],
                 "stub 5691a0:0:0", "stub 565c30:8:0", "stub 565b00:16:0", "stub 563190:0:%x" % CG, "stub 568870:4:0",
                 "stub 6064c0:0:%x" % bld]
        for k in CH_STUB.values():
            spec.append("hit %x" % k)
        spec += ["hit 5691a0", "hit 565c30", "hit 565b00", "hit 568870",
                 "read %x 24" % (ORD + 0xC), "read %x 4" % (CG + 0x18), "read %x 4" % (HOOD + 0x84),
                 "read %x 4" % (HOOD + 0x400 + 0x84), "end"]
    return spec


CH_NAMES = {0x401037: "c8", 0x40103C: "80", 0x401041: "d0", 0x401046: "bc", 0x40104B: "44", 0x401050: "dtor",
            0x401055: "h30", 0x5691A0: "pop", 0x565C30: "stop", 0x565B00: "tail", 0x568870: "plan"}


def chase_print(res):
    for name, *_ in CHASE:
        r = res[name]
        b = r["read"].get(ORD + 0xC)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        flags, = struct.unpack("<I", b[0:4])
        c20, = struct.unpack("<I", b[0x14:0x18])
        print("%s flags=%x type=%x c20=%d goal=%x h84=%x h2_84=%x calls=%s" % (
            name, flags, b[4], c20, struct.unpack("<I", r["read"][CG + 0x18])[0],
            struct.unpack("<I", r["read"][HOOD + 0x84])[0], struct.unpack("<I", r["read"][HOOD + 0x400 + 0x84])[0],
            ",".join(CH_NAMES.get(h, "%x" % h) for h in r["hits"])))

# ---------------------------------------------------------------------------------------------------------------
# Gather step 0x747290 (this = detective with the fake vtable of the chase family; squad list +0x98 of fake
# members). Stubbed: slots +0xC8 / +0x80 / +0xD0, GoalList_push_stop 0x565C30, Detective_go 0x744A70.

GATHER = [
    # name, phase, done bit, my tile, target tile, member tiles, ready
    ("g_p0_notready", 0, 0, (10, 10), (12, 10), [], 0),
    ("g_p0_ready", 0, 0, (10, 10), (12, 10), [], 1),
    ("g_p1_notready", 1, 0, (12, 10), (12, 10), [], 0),
    ("g_p1_ready", 1, 0, (12, 10), (12, 10), [], 1),
    ("g_done_away", 1, 1, (10, 10), (12, 10), [(11, 10)], 1),
    ("g_done_here", 1, 1, (12, 10), (12, 10), [(11, 10)], 1),
    ("g_done_member", 2, 1, (10, 10), (12, 10), [(11, 10), (12, 10)], 0),
]


def gather_spec():
    spec = []
    for name, ph, dn, me, tgt, mem, ready in GATHER:
        spec += ["case " + name, "func 747290", "this %x" % OFF, "w 7c0024 %x 4" % GAME,
                 w(OFF, VT_DET, 4), w(OFF + 4, me[0], 2), w(OFF + 6, me[1], 2), w(OFF + 8, 0x3030, 2), w(OFF + 0x0A, 0x12, 1),
                 w(OFF + 0x54, ORD, 4), w(ORD + 0x0C, (ph << 10) | dn | 0x8000, 4), w(ORD + 0x10, 0x1E, 1),
                 w(ORD + 0x14, tgt[0], 2), w(ORD + 0x16, tgt[1], 2)]
        for k, (x, y) in enumerate(mem):
            m, node = HOOD + 0x400 * k, 0x20204000 + 0x10 * k
            spec += [w(m + 4, x, 2), w(m + 6, y, 2), w(node, m, 4), w(node + 4, node + 0x10 if k + 1 < len(mem) else 0, 4)]
        if mem:
            spec += [w(OFF + 0x98, 0x20204000, 4)]
        for slot in ("c8", "80", "d0"):
            spec.append(w(VT_DET + int(slot, 16), CH_STUB[slot], 4))
        spec += ["stub %x:0:0" % CH_STUB["c8"], "stub %x:0:0" % CH_STUB["80"], "stub %x:0:%x" % (CH_STUB["d0"], ready),
                 "stub 565c30:8:0", "stub 744a70:0:0"]
        for k in ("c8", "80", "d0"):
            spec.append("hit %x" % CH_STUB[k])
        spec += ["hit 565c30", "hit 744a70", "read %x 4" % (ORD + 0xC), "end"]
    return spec


def gather_print(res):
    names = dict(CH_NAMES)
    names[0x744A70] = "go"
    for name, *_ in GATHER:
        r = res[name]
        b = r["read"].get(ORD + 0xC)
        if b is None:
            print(name, "NO RESULT", r["err"][:3])
            continue
        print("%s flags=%x calls=%s" % (name, struct.unpack("<I", b)[0], ",".join(names.get(h, "%x" % h) for h in r["hits"])))


# ---------------------------------------------------------------------------------------------------------------
# helper "officers2": Hood_drop_weapon_stock 0x6F8D70 (ECX = hood; lieutenant +0xC0 stocks +0x184..+0x194, gang
# +0x74 stocks +0x32C..+0x33C), Gangster_armed 0x4E0950 (slot +0x148; the hoods use the real Hood vtable), and
# Person_on_message 0x5D6B70 close-combat codes (fake person vtable: slots +0x80 / +0xB8 stubbed and logged,
# GoalList_plan_to_first_walk 0x565E40 stubbed).

LT, GANG_OBJ = 0x20003000, 0x20004000
WEAPONDROP = [
    # name, weapon, lieutenant stocks (10, 9, 2, 1, 3) or None, gang stocks or None, +0x0C, +0x60
    ("wd_pistol_lt", 1, [1, 1, 1, 1, 1], [1, 1, 1, 1, 1], 0x17, 2),
    ("wd_pistol_lt_empty", 1, [1, 1, 1, 0, 1], [1, 1, 1, 1, 1], 0x16, 1),
    ("wd_pistol_none", 1, [0, 0, 0, 0, 0], [0, 0, 0, 0, 0], 0x13, 3),
    ("wd_rifle_nolt", 2, None, [2, 2, 2, 2, 2], 0x2B, 0),
    ("wd_3", 3, [0, 0, 0, 0, 4], None, 0x08, 1),
    ("wd_9", 9, [0, 5, 0, 0, 0], [0, 5, 0, 0, 0], 0x0F, 2),
    ("wd_10_gang", 10, [0, 0, 0, 0, 0], [7, 0, 0, 0, 0], 0x0E, 2),
    ("wd_knife", 4, [1, 1, 1, 1, 1], [1, 1, 1, 1, 1], 0x0D, 3),
    ("wd_none", 0, None, None, 0x07, 1),
]


def weapondrop_spec():
    spec = []
    for name, wp, lt, gang, c0c, b60 in WEAPONDROP:
        spec += ["case " + name, "func 6f8d70", "this %x" % HOOD, w(HOOD + 0x0A, 0x1D, 1), w(HOOD + 0xC4, wp, 1),
                 w(HOOD + 0x0C, c0c, 2), w(HOOD + 0x60, b60, 1)]
        if lt is not None:
            spec.append(w(HOOD + 0xC0, LT, 4))
            spec += [w(LT + 0x184 + 4 * k, v, 4) for k, v in enumerate(lt)]
        if gang is not None:
            spec.append(w(HOOD + 0x74, GANG_OBJ, 4))
            spec += [w(GANG_OBJ + 0x32C + 4 * k, v, 4) for k, v in enumerate(gang)]
        spec += ["read %x 2" % (HOOD + 0x0C), "read %x 1" % (HOOD + 0x60), "read %x 1" % (HOOD + 0xC4),
                 "read %x 20" % (LT + 0x184), "read %x 20" % (GANG_OBJ + 0x32C), "end"]
    return spec


def weapondrop_print(res):
    for name, *_ in WEAPONDROP:
        r = res[name]
        if (HOOD + 0xC) not in r["read"]:
            print(name, "NO RESULT", r["err"][:3])
            continue
        rd = r["read"]
        print("%s c=%x b60=%d wp=%d lt=%s gang=%s draws=%d" % (
            name, struct.unpack("<H", rd[HOOD + 0xC])[0], rd[HOOD + 0x60][0], rd[HOOD + 0xC4][0],
            list(struct.unpack("<5I", rd[LT + 0x184])), list(struct.unpack("<5I", rd[GANG_OBJ + 0x32C])), len(r["draws"])))


VT_HOOD = 0x781878
ARMED = [
    # name, own weapon, the hoods' weapons
    ("ar_self", 1, [0, 0, 0]),
    ("ar_none_alone", 0, []),
    ("ar_one_of_two", 0, [2]),
    ("ar_one_of_three", 0, [2, 0]),
    ("ar_two_of_three", 0, [9, 10]),
    ("ar_knives", 0, [4, 5, 6]),
    ("ar_two_of_five", 0, [1, 3, 0, 0]),
    ("ar_three_of_five", 0, [1, 3, 2, 0]),
]


def armed_spec():
    spec = []
    for name, own, hoods in ARMED:
        spec += ["case " + name, "func 4e0950", "this %x" % OFF, w(OFF + 0x0A, 0x1C, 1), w(OFF + 0xC4, own, 1),
                 w(OFF + 0x120, len(hoods), 4)]
        for k, wp in enumerate(hoods):
            m, node = HOOD + 0x400 * k, 0x20204000 + 0x10 * k
            spec += [w(m, VT_HOOD, 4), w(m + 0x0A, 0x1D, 1), w(m + 0xC4, wp, 1), w(node, m, 4),
                     w(node + 4, node + 0x10 if k + 1 < len(hoods) else 0, 4)]
        if hoods:
            spec.append(w(OFF + 0x114, 0x20204000, 4))
        spec.append("end")
    return spec


def armed_print(res):
    for name, *_ in ARMED:
        r = res[name]
        print("%s ret=%s" % (name, r["ret"] if r["ret"] == "FAIL" else r["ret"] & 0xFF))


GV = 0x77FC0C
MEL_STUB = {"80": 0x401037, "b8": 0x40103C}
MEL_NAMES = {0x401037: "80", 0x40103C: "b8", 0x405830: "replan"}
MELEE = [
    # name, code, life bits, +0x64, receiver goals [(kind, phase, +0x10)], sender head (kind, d, e, f, +0x10) or None
    ("me_d_start", 0xD, 0, 0, [(13, 6, 0x3C00)], (13, 5, 7, 9, 0x3C00 | 0x200 | 4 | 2 | 0x100)),
    ("me_d_bits", 0xD, 0, 0, [(13, 6, 0x3D07)], (13, 1, 2, 3, 0x2C00)),
    ("me_d_notmelee", 0xD, 0, 0, [(1, 0, 0)], (13, 5, 7, 9, 0x3C00)),
    ("me_12", 0x12, 0, 0, [(13, 3, 0x3C00)], None),
    ("me_13_pop", 0x13, 0, 0x00100001, [(1, 0, 0), (13, 3, 0x8000), (2, 0, 0)], None),
    ("me_13_nomelee", 0x13, 0, 0x00100001, [(1, 0, 0), (2, 0, 0)], None),
    ("me_13_fleeing", 0x13, 0, 0x20000, [(13, 3, 0x4000)], None),
    ("me_13_dead", 0x13, 0x08000000, 0, [(13, 3, 0x4000)], None),
    ("me_6", 6, 0, 0, [(10, 1, 0)], None),
]


def goal_list(lst, gbase, goals):
    """A goal list at lst (+4 count, +8 head, +0xC tail) of goals at gbase + 0x40·k (+0 vtable, +5 kind, +0xC
    phase, +0x10 flags, +0x20 next, +0x24 prev)."""
    out = [w(lst + 4, len(goals), 2)]
    addrs = [gbase + 0x40 * k for k in range(len(goals))]
    if addrs:
        out += [w(lst + 8, addrs[0], 4), w(lst + 0xC, addrs[-1], 4)]
    for k, (kind, ph, fl) in enumerate(goals):
        g = addrs[k]
        out += [w(g, GV, 4), w(g + 5, kind, 1), w(g + 0xC, ph, 1), w(g + 0x10, fl, 4)]
        if k + 1 < len(addrs):
            out += [w(g + 0x20, addrs[k + 1], 4), w(addrs[k + 1] + 0x24, g, 4)]
    return out


def melee_spec():
    spec = []
    for name, code, life, f64, goals, sender in MELEE:
        p, o, snd, so = HOOD, ORD, HOOD + 0x400, ORD + 0x100
        spec += ["case " + name, "func 5d6b70", "this %x" % p, "arg %x" % snd, "arg %x" % code,
                 w(p, VT, 4), w(p + 0x0A, 0x10, 1), w(p + 0x24, life, 4), w(p + 0x64, f64, 4), w(p + 0x54, o, 4)]
        spec += goal_list(o + 0x54, 0x20210000, goals)
        spec += [w(snd + 0x0A, 0x10, 1)]
        if sender is not None:
            kind, d, e, f, fl = sender
            g = 0x20220000
            spec += [w(snd + 0x54, so, 4), w(so + 0x54 + 4, 1, 2), w(so + 0x54 + 8, g, 4), w(so + 0x54 + 0xC, g, 4),
                     w(g, GV, 4), w(g + 5, kind, 1), w(g + 0xD, d, 1), w(g + 0xE, e, 1), w(g + 0xF, f, 1), w(g + 0x10, fl, 4)]
        for k, a in MEL_STUB.items():
            spec += [w(VT + int(k, 16), a, 4), "stub %x:0:0" % a, "hit %x" % a]
        spec += ["stub 405830:4:0", "hit 405830", "goals %x" % (o + 0x54), "read %x 4" % (p + 0x64),
                 "read %x 40" % 0x20210000, "read %x 40" % 0x20210040, "end"]
    return spec


def melee_print(res):
    for name, *_ in MELEE:
        r = res[name]
        rd = r["read"]
        if (HOOD + 0x64) not in rd:
            print(name, "NO RESULT", r["err"][:3])
            continue
        g0, g1 = rd[0x20210000], rd[0x20210040]
        kinds = [g[1] for g in r.get("goals", [])]
        print("%s f64=%x count=%s kinds=%s g0=%s g1=%s calls=%s" % (
            name, struct.unpack("<I", rd[HOOD + 0x64])[0], r.get("count"), kinds, g0[5:0x18].hex(), g1[5:0x18].hex(),
            ",".join(MEL_NAMES.get(h, "%x" % h) for h in r["hits"])))


FAMILIES = {"consider": (consider_spec, consider_print), "pick": (pick_spec, pick_print), "point": (point_spec, point_print), "alloc": (alloc_spec, alloc_print), "answer": (answer_spec, answer_print), "stop": (stop_spec, stop_print),
            "pace": (pace_spec, pace_print), "phase": (phase_spec, phase_print), "chase": (chase_spec, chase_print),
            "gather": (gather_spec, gather_print), "weapondrop": (weapondrop_spec, weapondrop_print),
            "armed": (armed_spec, armed_print), "melee": (melee_spec, melee_print)}

if __name__ == "__main__":
    for fam in sys.argv[1:]:
        spec_f, print_f = FAMILIES[fam]
        print_f(run(spec_f()))
