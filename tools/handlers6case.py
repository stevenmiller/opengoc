# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the goal-tree handlers Set Up Illegal (6, 0x6937D0) and Buy Legal (3, 0x6958E0)
(docs/systems/gang_ai_handlers6.md): the real handlers are called directly (ECX = a fabricated node) on a fabricated
mini map (block array game +0, 4 blocks wide via a stubbed Map_width_blocks 0x664E10, block land byte +0x68) with
fabricated tile objects (vt +0x12C business type, +0xE0 price, +0xD4(mode, type) price = 1000 mode + type + base)
and fabricated economics (legal records game +0x9E0, illegal records game +0xA2C, suitability table game +0x25F8);
IllegalProfit_lookup 0x4FB880 is overwritten with a table read. Set Up Illegal: the place lists 0x6923E0 / 0x692AE0
are overwritten to hand back fabricated place records {tile, kind, chosen}, the per-type filter 0x692140 is stubbed
(the records keep their kinds); the real type sort 0x6993C0 / IllegalType_cmp 0x693370, place sort 0x698210 /
Place_cmp_kind, set-up type pick 0x6934A0 (sort 0x698A30, comparator 0x6906E0) run. Buy Legal: 0x68FDD0 / 0x68FAD0
stubbed to fixed answers, 0x68FF20 overwritten to hand back a fabricated business list; the real List_sort
0x4FA550 with 0x6906B0 runs. Both: GangTreeNode_ctor 0x674590 stubbed (ctor), the Expand Territory child's expand
0x6773F0 stubbed to `exp`, add_child 0x677A80 stubbed (hit = kept), the child dtor logged (hit), orders from a bump
allocator over 0x6751F0, OrderList_add_unique 0x4B9D60 stubbed. Writes the golden file of the Rust test
crates/sim/tests/gang_ai_handlers6.rs.

    python -I tools/handlers6case.py [proj] [-n]      (proj = read-only Ghidra copy, default 10; -n: print only)

Golden line: S|B NAME key=value ... (inputs, see the Rust test) || result=R exp44=E d8=T budget=B draws=D kept=K
dtor=X orders=kind:x:y:m:t:x2:y2;...
"""
import os
import re
import subprocess
import os as _o, sys as _s; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__))); import pe_emu  # GOC_EMU=pe switch
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GOLDEN = os.path.join(ROOT, "crates", "sim", "tests", "job_cases", "handlers6_golden.txt")
NODE, GANG, GAME, LIST = 0x20000000, 0x20100000, 0x20200000, 0x20F10000
VTB, VTN, TILES, ECON = 0x20300000, 0x20310000, 0x20400000, 0x20500000
BLKS, BLK = 0x20600000, 0x20610000
BUMP, ORD = 0x20800000, 0x20810000
PREC, PNODE, PROF = 0x20900000, 0x20A00000, 0x20B00000
GETTYPE, PRICE_E0, PRICE_D4, DTOR = 0x6911E0, 0x6911F0, 0x691200, 0x691220
ADD_CHILD = 0x677A80
BW = 4

# legal economics records used: t -> (size +0x40, set-up cost +0x6C, demand +0x58, supply +0x64, group +0x34, ours)
LEGAL = {
    5: (1, 300, 2, 1, 3, 0),
    7: (1, 150, 1, 2, 5, 0),
    12: (1, 900, 3, 1, 6, 1),
    20: (1, 60, 1, 3, 2, 0),
    33: (2, 40, 5, 1, 9, 0),
    0x41: (0, 0, 4, 1, 4, 0),
    0x43: (0, 0, 1, 4, 7, 0),
    0x44: (0, 0, 3, 1, 2, 1),
    0x8B: (0, 0, 1, 1, 1, 0),
}
# suitability game +0x25F8 + 15 t + ty
SUIT = {(5, 0): 1, (5, 2): 2, (7, 0): 2, (7, 3): 1, (12, 0): 1, (20, 0): 1, (20, 4): 2, (33, 0): 1,
        (0x41, 0): 2, (0x41, 5): 1, (0x43, 0): 1, (0x44, 2): 1}
SITE = 120  # record 150 +0x6C

PROF_A = [3, 0, 1, 0, 2, 5, 0, 1, 4, 0]
GRP_A = [4, 2, 6, 3, 1, 5, 2, 7, 3, 6]
OWN_A = [0, 0, 1, 0, 0, 1, 0, 0, 0, 0]
PROF_B = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
LAND = [3, 5, 0, 15, 8, 2, 11, 6, 1, 9, 4, 7, 12, 10, 14, 13]

# tiles: (x, y, business type, +0xE0 price, +0xD4 base)
TILES_A = [(1, 1, 0x41, 500, -2000), (3, 2, 0x43, 900, -1500), (6, 2, 0x44, 400, -1800), (11, 3, 0x41, 700, 100),
           (2, 7, 0x8B, 300, -2900), (7, 7, 0x43, 2500, 40), (12, 12, 0x44, 50, -3000), (16, 6, 0x41, 1200, 0),
           (17, 17, 0x43, 800, -900), (9, 14, 0x41, 650, -1999)]

# Set Up Illegal: (name, seed, budget, drive, exp, prof, grp, own, pass-1 places, pass-2 places)
# place = (tile, kind, chosen)
S_CASES = [
    ("none", 1, 1000, 0, 1, PROF_A, GRP_A, OWN_A, [], []),
    ("none_fail", 1, 1000, 0, 0, PROF_A, GRP_A, OWN_A, [], []),
    ("none_done", 5, 1000, 0, 2, PROF_A, GRP_A, OWN_A, [], []),
    ("k1_buy", 1, 1000, 0, 1, PROF_A, GRP_A, OWN_A, [(0, 1, 1)], []),
    ("k1_dear", 1, 800, 0, 1, PROF_A, GRP_A, OWN_A, [(0, 1, 1)], []),
    ("k1_equal", 3, 900, 0, 1, PROF_A, GRP_A, OWN_A, [(0, 1, 1)], []),
    ("k0_only", 2, 100, 0, 1, PROF_A, GRP_A, OWN_A, [(0, 0, 1), (2, 5, 3)], []),
    ("k4_first", 7, 5000, 2, 1, PROF_A, GRP_A, OWN_A, [(0, 1, 1), (2, 2, 3), (4, 4, 5), (6, 3, 7)], []),
    ("k2_site", 9, 2000, 0, 1, PROF_A, GRP_A, OWN_A, [(0, 1, 1), (2, 2, 9)], []),
    ("k3_pick", 11, 2000, 1, 1, PROF_A, GRP_A, OWN_A, [(3, 3, 3)], []),
    ("k3_cheap", 12, 260, 1, 1, PROF_A, GRP_A, OWN_A, [(3, 3, 6), (5, 1, 5)], []),
    ("k3_none", 13, 100, 1, 1, PROF_A, GRP_A, OWN_A, [(3, 3, 9)], []),
    ("pass2_k4", 4, 1000, 0, 1, PROF_A, GRP_A, OWN_A, [(5, 1, 5)], [(7, 4, 8), (8, 1, 5)]),
    ("pass2_k2", 6, 1000, 0, 1, PROF_A, GRP_A, OWN_A, [(5, 1, 5)], [(1, 2, 8)]),
    ("pass2_k1", 8, 1000, 0, 1, PROF_A, GRP_A, OWN_A, [], [(1, 1, 4), (9, 1, 0)]),
    ("pass2_k3", 10, 2000, 0, 1, PROF_A, GRP_A, OWN_A, [], [(2, 3, 2)]),
    ("pass2_none", 14, 10, 0, 1, PROF_A, GRP_A, OWN_A, [(5, 1, 5)], [(7, 4, 8)]),
    ("ties", 0x1234, 450, 3, 1, PROF_A, GRP_A, OWN_A,
     [(0, 1, 1), (1, 1, 3), (2, 1, 0), (3, 1, 7), (4, 4, 9), (6, 4, 0), (8, 2, 2)], []),
    ("ties_unprof", 0x55, 450, 3, 1, PROF_B, GRP_A, OWN_A,
     [(0, 1, 1), (1, 1, 3), (2, 1, 0), (3, 1, 7), (4, 4, 9), (6, 4, 0), (8, 2, 2)], []),
]

# Buy Legal: (name, seed, budget, drive, half, near, exp, businesses = tile indices of TILES_A in list order)
B_CASES = [
    ("half", 1, 1000, 0, 1, 1, 1, [0, 1]),
    ("buy", 1, 1000, 0, 0, 1, 1, [0, 1, 2]),
    ("buy_sorted", 3, 1000, 2, 0, 1, 1, [1, 3, 0, 2, 4, 5]),
    ("strict", 4, 300, 0, 0, 1, 1, [4]),
    ("none_aff", 5, 30, 0, 0, 1, 1, [0, 1, 2, 3]),
    ("empty", 6, 1000, 0, 0, 1, 1, []),
    ("child_fail", 7, 1000, 0, 0, 0, 0, [0, 1]),
    ("child_wait", 8, 1000, 0, 0, 0, 1, [0, 1, 6]),
    ("child_done", 9, 1000, 0, 0, 0, 2, [5, 7]),
    ("child_none", 10, 10, 0, 0, 0, 1, [0, 1]),
    ("many", 0x777, 2600, 1, 0, 1, 1, [9, 8, 7, 6, 5, 4, 3, 2, 1, 0]),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def le(v):
    return list((v & 0xFFFFFFFF).to_bytes(4, "little"))


def list_fill(addr, items_base, n):
    """thiscall (ECX = node, arg = list): [arg] = head, [arg+4] = tail, [arg+0xC] = count; ret 4"""
    head = items_base if n else 0
    tail = items_base + 0x10 * (n - 1) if n else 0
    return code(addr, [0x8B, 0x44, 0x24, 0x04, 0xC7, 0x00] + le(head) + [0xC7, 0x40, 0x04] + le(tail)
                + [0xC7, 0x40, 0x0C] + le(n) + [0xC2, 0x04, 0x00])


def nodes(base, objs):
    out = []
    n = len(objs)
    for i, o in enumerate(objs):
        nd = base + 0x10 * i
        out += [w(nd, o, 4), w(nd + 4, base + 0x10 * (i + 1) if i + 1 < n else 0, 4),
                w(nd + 8, base + 0x10 * (i - 1) if i else 0, 4)]
    return out


def common(budget, drive, exp, prof, grp, own, tiles):
    out = [w(NODE + 0x10, GANG, 4), w(NODE + 0x14, 0x20F00000, 4), w(GANG + 0xF8, 1, 1),
           w(GANG + 0x518, budget, 4), w(GANG + 0x4B5, drive, 1), w(0x7C0024, GAME, 4), w(GAME, BLKS, 4),
           w(GAME + 0x9E0, ECON, 4), w(VTB + 0x12C, GETTYPE, 4), w(VTB + 0xE0, PRICE_E0, 4),
           w(VTB + 0xD4, PRICE_D4, 4), w(VTN, DTOR, 4), w(BUMP, ORD, 4)]
    out += code(GETTYPE, [0x0F, 0xB6, 0x41, 0x10, 0xC3])
    out += code(PRICE_E0, [0x8B, 0x41, 0x20, 0xC2, 0x04, 0x00])
    out += code(PRICE_D4, [0x8B, 0x44, 0x24, 0x04, 0x69, 0xC0, 0xE8, 0x03, 0x00, 0x00, 0x03, 0x44, 0x24, 0x08,
                           0x03, 0x41, 0x24, 0xC2, 0x08, 0x00])
    out += code(DTOR, [0xC2, 0x04, 0x00])
    # IllegalProfit_lookup 0x4FB880 (thiscall, type): movzx eax, byte [esp+4]; mov eax, [PROF + 4 eax]; ret 4
    out += code(0x4FB880, [0x0F, 0xB6, 0x44, 0x24, 0x04, 0x8B, 0x04, 0x85] + le(PROF) + [0xC2, 0x04, 0x00])
    # 0x6751F0(kind): eax = [BUMP]; [BUMP] += 0x58; [eax+0x14] = kind; ret 4
    out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
    for b in range(16):
        out += [w(BLKS + 4 * b, BLK + 0x100 * b, 4), w(BLK + 0x100 * b + 0x68, (LAND[b] << 4) | 0x9, 1)]
    for t in range(151):
        out.append(w(ECON + 0x84 * t + 0x64, 1, 4))
    for t, (size, cost, dem, sup, g, o) in LEGAL.items():
        r = ECON + 0x84 * t
        out += [w(r + 0x40, size, 1), w(r + 0x6C, cost, 4), w(r + 0x58, dem, 4), w(r + 0x64, sup, 4),
                w(r + 0x34, g, 1), w(r + 0x72, o, 2)]
    out.append(w(ECON + 0x84 * 150 + 0x6C, SITE, 4))
    for (t, ty), v in SUIT.items():
        out.append(w(GAME + 0x25F8 + 15 * t + ty, v, 1))
    for i in range(10):
        r = GAME + 0xA2C + 0x84 * i
        out += [w(r + 0x41, grp[i], 1), w(r + 0x58, own[i], 2), w(PROF + 4 * i, prof[i], 4)]
    for i, (x, y, biz, e0, d4) in enumerate(tiles):
        t = TILES + 0x40 * i
        out += [w(t, VTB, 4), w(t + 4, x, 1), w(t + 5, y, 1), w(t + 0x10, biz, 1), w(t + 0x20, e0, 4),
                w(t + 0x24, d4, 4)]
    out += ["stub 664e10:0:%x" % BW, "ctor 674590 16 %x" % VTN, "stub 6773f0:4:%x" % exp,
            "stub %x:4:0" % ADD_CHILD, "stub 4b9d60:4:0", "hit %x" % ADD_CHILD, "hit %x" % DTOR]
    return out


def tile_addr(i):
    return TILES + 0x40 * i


def spec():
    out = ["# generated by tools/handlers6case.py"]
    for name, seed, budget, drive, exp, prof, grp, own, p1, p2 in S_CASES:
        out += ["case S_" + name, "func 6937d0", "this %x" % NODE, "arg %x" % LIST, "seed %x" % seed,
                w(NODE + 4, 6, 4)]
        out += common(budget, drive, exp, prof, grp, own, TILES_A)
        for k, (pl, fn) in enumerate(((p1, 0x6923E0), (p2, 0x692AE0))):
            recs = []
            for j, (t, kind, ch) in enumerate(pl):
                r = PREC + 0x10000 * k + 0x10 * j
                out += [w(r, tile_addr(t), 4), w(r + 4, kind, 1), w(r + 8, tile_addr(ch), 4)]
                recs.append(r)
            out += nodes(PNODE + 0x10000 * k, recs)
            out += list_fill(fn, PNODE + 0x10000 * k, len(pl))
        out += ["stub 692140:8:0", "read %x 152" % NODE, "read %x 4" % (GANG + 0x518),
                "read %x %d" % (ORD, 0x58 * 4), "end"]
    for name, seed, budget, drive, half, near, exp, biz in B_CASES:
        out += ["case B_" + name, "func 6958e0", "this %x" % NODE, "arg %x" % LIST, "seed %x" % seed,
                w(NODE + 4, 3, 4)]
        out += common(budget, drive, exp, PROF_A, GRP_A, OWN_A, TILES_A)
        out += nodes(PNODE, [tile_addr(t) for t in biz])
        out += list_fill(0x68FF20, PNODE, len(biz))
        out += ["stub 68fdd0:0:%x" % half, "stub 68fad0:0:%x" % near, "read %x 152" % NODE,
                "read %x 4" % (GANG + 0x518), "read %x %d" % (ORD, 0x58 * 4), "end"]
    return "\n".join(out) + "\n"


def lst(items, f):
    return ";".join(f(i) for i in items) or "-"


def inputs_common(tiles):
    return ("tiles=%s legal=%s suit=%s site=%d land=%s" % (
        lst(tiles, lambda t: "%d:%d:%d:%d:%d" % t),
        lst(sorted(LEGAL.items()), lambda kv: "%d:%s" % (kv[0], ":".join(map(str, kv[1])))),
        lst(sorted(SUIT.items()), lambda kv: "%d:%d:%d" % (kv[0][0], kv[0][1], kv[1])),
        SITE, ",".join(map(str, LAND))))


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    proj = args[0] if args else "10"
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
        f.write(spec())
        path = f.name
    r = pe_emu.run(["powershell", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                        "-Proj", proj, "EmuCases.java", os.path.join(ROOT, "re", "original"), path],
                       capture_output=True, text=True)
    res, cur = {}, None
    for line in r.stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"reads": [], "ret": None, "draws": 0, "kept": 0, "dtor": 0}
        elif cur and line.startswith("hit "):
            a = int(line.split()[1], 16)
            res[cur]["kept" if a == ADD_CHILD else "dtor"] += 1
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16) & 0xFF
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
        elif cur and "rand" in line:
            res[cur]["draws"] += 1

    def outputs(cc):
        node, bud, ords = cc["reads"]
        ol = []
        for k in range(4):
            o = ords[0x58 * k:0x58 * (k + 1)]
            if o[0x14] == 0:
                break
            u16 = lambda off: o[off] | o[off + 1] << 8
            ol.append("%d:%d:%d:%d:%d:%d:%d" % (o[0x14], u16(0x18), u16(0x1A), o[0x4C], o[0x4D], u16(0x4E),
                                                 u16(0x50)))
        return "result=%d exp44=%d d8=%d budget=%d draws=%d kept=%d dtor=%d orders=%s" % (
            cc["ret"], node[0x44], node[8], int.from_bytes(bytes(bud), "little", signed=True), cc["draws"],
            cc["kept"], cc["dtor"], ";".join(ol) or "-")

    gold = []
    for name, seed, budget, drive, exp, prof, grp, own, p1, p2 in S_CASES:
        cc = res.get("S_" + name)
        if not cc or cc["ret"] is None:
            print("case S_%s failed" % name, file=sys.stderr)
            print(r.stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        gold.append("S %s seed=%d budget=%d drive=%d exp=%d prof=%s grp=%s own=%s p1=%s p2=%s %s || %s" % (
            name, seed, budget, drive, exp, ",".join(map(str, prof)), ",".join(map(str, grp)),
            ",".join(map(str, own)), lst(p1, lambda p: "%d:%d:%d" % p), lst(p2, lambda p: "%d:%d:%d" % p),
            inputs_common(TILES_A), outputs(cc)))
    for name, seed, budget, drive, half, near, exp, biz in B_CASES:
        cc = res.get("B_" + name)
        if not cc or cc["ret"] is None:
            print("case B_%s failed" % name, file=sys.stderr)
            print(r.stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        gold.append("B %s seed=%d budget=%d drive=%d half=%d near=%d exp=%d biz=%s %s || %s" % (
            name, seed, budget, drive, half, near, exp, ",".join(map(str, biz)) or "-", inputs_common(TILES_A),
            outputs(cc)))
    print("\n".join(gold))
    if "-n" not in sys.argv:
        open(GOLDEN, "w").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
