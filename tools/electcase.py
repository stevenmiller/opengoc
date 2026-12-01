# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracles for the mayor election with gang candidates and the patrol orders (helper run9_elect):
`Gang_election_shares` 0x4BC3F0 with its real helpers 0x4BD7E0 / 0x4BD890 / 0x4BD9A0 / 0x4BDA70 / 0x4BC9C0,
`Election_start` 0x4BCD00 and `GangPlan_patrol_orders` 0x675A30 (docs/systems/election.md, gang_ai.md); writes the
golden files read by crates/sim/tests/election_shares.rs.

    python -I tools/electcase.py <part> [proj] [-n] [--spec=F] [--out=F]     part = shares | start | patrol

`powershell -File` is blocked by the execution policy here: write the case file with --spec=F, run
`tools\\ghidra.ps1 -Proj 12 EmuCases.java re\\original F > out.txt` from PowerShell, then parse it with --out=out.txt.

shares: a fabricated 40 x 32 block map ([game +0] = block pointer array, filler blocks shared), tiles with a fake
vtable (vt +0x20 kind byte +0x30, +0x11C dword +0x38, +0xA8 dword +0x2C, +0x12C byte +0x3C), controllers with a
fake vtable whose +0x68 sets the hostility byte (Actor_set_hostility); the anchor searches 0x5C4950 / 0x5C4700 /
0x5C4A60 replaced by code that returns the tile's bytes +0x40 / +0x41 as the anchor; Map_tile_at 0x664D50 reads a
table; everything else real (Actor_attitude, Person_is_hood_class, BitGrid, Election_block_filter, Charity_type /
Kind8_subtype). Golden line: NAME <inputs> | votes=v0,..,v5
"""
import os
import re
import subprocess
import os as _o, sys as _s; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__))); import pe_emu  # GOC_EMU=pe switch
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASEDIR = os.path.join(ROOT, "crates", "sim", "tests", "job_cases")
GAME = 0x20200000
ELEC = GAME + 0x2554
TGANG = 0x20600000
BLKARR, BLK, FILL = 0x20800000, 0x20810000, 0x2080F000
TILES, PERS = 0x20A00000, 0x20B00000
FVT, PVT = 0x20C00000, 0x20C01000
CODE = 0x73A8A0  # dead goal handler 27, used as scratch for the fake virtuals
TBL = 0x20D00000
ONODE, OTILE = 0x20E00000, 0x20E80000
W, H = 40, 32


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def le(v):
    return list((v & 0xFFFFFFFF).to_bytes(4, "little"))


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def run_spec(text, proj):
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
        f.write(text)
        path = f.name
    r = pe_emu.run(["powershell", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                        "-Proj", proj, "EmuCases.java", os.path.join(ROOT, "re", "original"), path],
                       capture_output=True, text=True)
    return parse_out(r.stdout)


def parse_out(stdout):
    res, cur = {}, None
    for line in stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"hits": [], "reads": [], "ret": None, "draws": 0, "lists": [], "objs": []}
        elif cur and line.startswith("hit "):
            res[cur]["hits"].append(line.split()[1:])
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16)
        elif cur and line.startswith("list "):
            res[cur]["lists"].append([int(v, 16) for v in line.split("=")[1].split()])
        elif cur and line.startswith("obj "):
            a, b = line[4:].split("=", 1)
            res[cur]["objs"].append((int(a, 16), [int(v) for v in b.split()]))
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
        elif cur and "rand" in line:
            res[cur]["draws"] += 1
    return res, stdout


def u32(b, o):
    return int.from_bytes(bytes(b[o:o + 4]), "little")


def i32(b, o):
    v = u32(b, o)
    return v - (1 << 32) if v >= 1 << 31 else v


def bitgrid(addr, data_addr, cells, gw=W, gh=H):
    """a BitGrid {+0 data, +4 w, +8 h, +0xC bytes} with the given cells set (MSB first, row by row)"""
    n = gw * gh // 8
    data = [0] * n
    for (x, y) in cells:
        i = y * gw + x
        data[i >> 3] |= 0x80 >> (i & 7)
    return [w(addr, data_addr, 4), w(addr + 4, gw, 4), w(addr + 8, gh, 4), w(addr + 0xC, n, 4)] + [
        w(data_addr + k, v, 1) for k, v in enumerate(data) if v]


# ---------------------------------------------------------------------------------------------------------------
# Gang_election_shares 0x4BC3F0

def V(cls, g74=-1, f8=0, h=(128, 128, 128, 128), f=(0, 0, 0, 0)):
    """a controller: class, gang (+0x74 -> index, -1 = null), byte +0xF8, hostility[4], fear[4]"""
    return (cls, g74, f8, tuple(h), tuple(f))


def T(x, y, kind, ctrl=-1, linked=0, anchor=1, sub=0):
    """a tile at (x, y): kind, controller index (-1 none), linked part, anchor search ok (kinds 6/7/8), +0x44"""
    return (x, y, kind, ctrl, linked, anchor, sub)


SH_BASE = dict(fn="votes", fill=1, blocks={}, terr={}, run=(0, 0, 0, 0), offices={}, civ=((128,) * 4 + (0,) * 4,) * 2,
               slots=(0,), tiles=(), ctrls=())


def sh(name, **kw):
    d = dict(SH_BASE)
    d.update(kw)
    return (name, d)


def VA(cls, a, g74=-1, f8=0):
    """a controller whose attitude to every gang is a: (h - f + 256) >> 1 = a"""
    hf = (2 * a - 256, 0) if a >= 128 else (0, 256 - 2 * a)
    return V(cls, g74, f8, (hf[0],) * 4, (hf[1],) * 4)


ME = 1
SH_CASES = [
    sh("empty_gang"),
    sh("plain_terr", terr={1: [(3, 3), (4, 3), (5, 3)]}, slots=(1,)),
    sh("own_hood_kind2", terr={1: [(3, 3)]}, slots=(1,),
       ctrls=(V(0x1C, 1, 0, (200,) * 4, (10,) * 4), V(0x15, -1, 1, (240,) * 4, (0,) * 4)),
       tiles=(T(16, 16, 2, 0), T(17, 16, 2, 1))),
    sh("thresholds", terr={1: [(2, 2), (3, 2), (4, 2), (5, 2), (6, 2)]}, slots=(1,),
       ctrls=(VA(0x15, 163), VA(0x15, 164), VA(0x15, 64), VA(0x15, 63)),
       tiles=(T(11, 11, 3, 0), T(16, 11, 3, 1), T(21, 11, 3, 2), T(26, 11, 3, 3))),
    sh("keep_fraction", terr={1: [(x, 5) for x in range(2, 12)]}, slots=(1,),
       ctrls=(VA(0x15, 100), VA(0x15, 150)),
       tiles=tuple(T(bx * 5 + 2, 27, 9, 0 if bx % 2 else 1) for bx in range(2, 12))),
    sh("kinds", terr={2: [(4, 4), (5, 4), (6, 4)]}, slots=(2,),
       ctrls=(V(0x1C, 2, 0, (250,) * 4), V(0x1E, -1, 2, (250,) * 4), V(0x15, -1, 2, (180,) * 4),
              V(0x1C, 0, 2, (200,) * 4), V(0x14, -1, 0, (150,) * 4, (40,) * 4)),
       tiles=(T(21, 21, 3, 0), T(22, 21, 3, 1, linked=1), T(23, 21, 9, 2), T(21, 22, 6, 1), T(22, 22, 7, 3, sub=1),
              T(23, 22, 8, 0, sub=2), T(21, 23, 6, 4, anchor=0), T(26, 21, 2, 2), T(27, 21, 2, 3),
              T(28, 21, 4, 4), T(26, 22, 5, 4), T(27, 22, 8, 4, anchor=0), T(31, 21, 7, 1), T(32, 21, 9, 0, linked=1),
              T(33, 22, 3, 4))),
    sh("special_types", blocks={(3, 3): 4, (4, 3): 7, (5, 3): 11, (6, 3): 14, (7, 3): 10}, slots=(1,),
       terr={1: [(3, 3), (4, 3), (5, 3), (6, 3), (7, 3)]}, ctrls=(V(0x15, h=(250,) * 4),),
       tiles=(T(16, 16, 3, 0), T(21, 16, 3, 0), T(26, 16, 3, 0), T(31, 16, 3, 0), T(36, 16, 3, 0))),
    sh("free_blocks_weights", run=(0, 1, 1, 0), slots=(1, 2),
       blocks={(10, 10): 11, (11, 10): 12, (12, 10): 13, (13, 10): 14, (14, 10): 15, (10, 11): 11, (11, 11): 12,
               (12, 11): 11, (13, 11): 11, (14, 11): 11},
       offices={1: [(13, 3, 0x71, 0)], 2: [(13, 3, 0x70, 0), (12, 3, 0x71, 0)]},
       ctrls=(V(0x15, h=(120,) * 4), V(0x1C, 1, 1, (120,) * 4), V(0x20, h=(220,) * 4)),
       tiles=(T(51, 51, 3, 0), T(56, 51, 3, 0), T(61, 51, 3, 1), T(66, 51, 3, 2), T(71, 51, 3, 0), T(51, 56, 3, 2),
              T(56, 56, 3, 0), T(61, 56, 3, 0), T(66, 56, 9, 0), T(71, 56, 3, 0)),
       terr={1: [(1, 1)], 2: [(2, 2)]}),
    sh("weights_linked_front", run=(1, 1, 0, 1), slots=(0, 1, 3),
       blocks={(x, 20): 13 for x in range(20, 30)},
       offices={0: [(13, 3, 0x71, 1)], 1: [(13, 9, 0x71, 0)], 3: [(13, 3, 0x71, 0), (13, 3, 0x10, 0)]},
       ctrls=(V(0x15, h=(90,) * 4), V(0x11, h=(140,) * 4, f=(20,) * 4)),
       tiles=tuple(T(bx * 5 + 1, 101, 3, bx % 2) for bx in range(20, 30)),
       terr={0: [(0, 0), (1, 0)], 1: [(30, 30)], 3: [(39, 31)]}),
    sh("civ_attitudes", civ=((200, 100, 50, 0, 10, 100, 200, 0), (30, 60, 90, 120, 0, 0, 0, 0)), slots=(0, 2),
       terr={0: [(9, 9)], 2: [(9, 10), (9, 11)]}),
    sh("fill0_few_voters", fill=0, blocks={(x, y): 1 for x in range(5) for y in range(5)}, slots=(3,),
       terr={3: [(0, 0), (1, 1)]}),
    sh("four_gangs", slots=(0, 1, 2, 3), run=(1, 0, 0, 1),
       offices={0: [(13, 1, 0, 0)], 3: [(13, 3, 0x71, 0)]},
       blocks={(20, 20): 11, (21, 20): 12, (22, 20): 13},
       ctrls=(V(0x15, h=(60,) * 4), V(0x15, h=(100,) * 4)),
       tiles=(T(101, 101, 3, 0), T(106, 101, 3, 0), T(111, 101, 3, 1), T(6, 6, 3, 1), T(11, 6, 3, 0)),
       terr={0: [(1, 1), (2, 1)], 1: [(30, 1)], 2: [(30, 2), (31, 2), (32, 2)], 3: [(5, 25)]}),
]


ROW = lambda y, x0=0, x1=W: [(x, y) for x in range(x0, x1)]
SH_CASES += [
    sh("sh_two_rows", fn="shares", fill=0, blocks={(x, 30): 1 for x in range(40)}, slots=(1,),
       terr={1: ROW(3) + ROW(4)}, ctrls=(VA(0x15, 100), VA(0x15, 150), VA(0x15, 200)),
       tiles=tuple(T(bx * 5 + 2, 17, 3, bx % 3) for bx in range(0, 40, 2))),
    sh("sh_weights", fn="shares", fill=0, run=(0, 1, 1, 0), slots=(1, 2),
       blocks=dict([((x, 10), 11 + x % 4) for x in range(40)] + [((x, 31), 1) for x in range(30)]),
       offices={1: [(13, 3, 0x71, 0)], 2: [(13, 3, 0x70, 0)]},
       ctrls=(VA(0x15, 120), VA(0x1C, 120, 1, 1), VA(0x20, 220)),
       tiles=tuple(T(bx * 5 + 1, 51, 3, bx % 3) for bx in range(40)),
       terr={1: ROW(1, 0, 20), 2: ROW(2, 0, 30)}),
    sh("sh_four", fn="shares", fill=1, run=(1, 0, 1, 1), slots=(0, 1, 2, 3),
       civ=((180, 120, 90, 60, 10, 20, 30, 40), (100, 140, 160, 0, 50, 0, 0, 200)),
       offices={0: [(13, 1, 0, 0)], 2: [(13, 3, 0x71, 1)], 3: [(13, 3, 0x71, 0)]},
       blocks={(x, 20): 12 for x in range(10, 30)},
       ctrls=(VA(0x15, 60), VA(0x15, 100), VA(0x1E, 140, -1, 2)),
       tiles=tuple(T(bx * 5 + 1, 101, 3, bx % 2) for bx in range(10, 30)) + (T(6, 6, 3, 1), T(11, 6, 2, 2)),
       terr={0: ROW(1) + ROW(2), 1: ROW(5) * 1 + ROW(6), 2: ROW(8, 0, 10), 3: ROW(12) + ROW(13) + ROW(14)}),
]
PGRID = 0x20F00000


def sh_spec():
    out = ["# generated by tools/electcase.py shares"]
    for name, d in SH_CASES:
        out += ["case " + name]
        if d["fn"] == "votes":
            g = d["slots"][0]
            out += ["func 4bda70", "this %x" % ELEC, "arg %x" % g, "arg %x" % PGRID]
            out += bitgrid(PGRID, PGRID + 0x100, d["terr"].get(g, []))
        else:
            out += ["func 4bc3f0", "this %x" % ELEC]
        out += [w(0x7C0024, GAME, 4),
                w(GAME + 0x2C8, W, 4), w(GAME + 0x2CC, H, 4), w(GAME, BLKARR, 4)]
        for i in range(4):
            out += [w(GAME + 0x320 + 0x44 * i, 99, 4), w(GAME + 0x430 + 0x44 * i, 99, 4)]
        for i in range(W):
            out += [w(GAME + 0x1398 + 8 * i, 0xFE, 4)]
        out += code(CODE, [0x8A, 0x41, 0x30, 0xC3, 0x8B, 0x41, 0x38, 0xC3, 0x8B, 0x41, 0x2C, 0xC3, 0x8A, 0x41, 0x3C, 0xC3,
                           0x8B, 0x44, 0x24, 0x04, 0x8A, 0x54, 0x24, 0x08, 0x88, 0x54, 0x01, 0x18, 0xC2, 0x08, 0x00])
        out += [w(FVT + 0x20, CODE, 4), w(FVT + 0x11C, CODE + 4, 4), w(FVT + 0xA8, CODE + 8, 4),
                w(FVT + 0x12C, CODE + 12, 4), w(PVT + 0x68, CODE + 16, 4)]
        # anchor searches: *x = tile +0x40, *y = tile +0x41, return 1
        for addr, xo, ret in ((0x5C4950, 8, 0xC), (0x5C4700, 0xC, 0x10), (0x5C4A60, 0xC, 0x10)):
            out += code(addr, [0x8B, 0x44, 0x24, 0x04, 0x0F, 0xB6, 0x50, 0x40, 0x8B, 0x4C, 0x24, xo, 0x89, 0x11,
                               0x0F, 0xB6, 0x50, 0x41, 0x8B, 0x4C, 0x24, xo + 4, 0x89, 0x11,
                               0xB8, 1, 0, 0, 0, 0xC2, ret, 0])
        out += code(0x664D50, [0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0x69, 0xC9, 0xC8, 0, 0, 0, 0x01, 0xC8,
                               0x8B, 0x04, 0x85] + le(TBL) + [0xC2, 0x08, 0x00])
        # blocks: filler (shared) + the listed ones; every block with a tile or a listed type gets its own object
        own = set(d["blocks"]) | {(t[0] // 5, t[1] // 5) for t in d["tiles"]}
        out.append(w(FILL + 0x64, d["fill"], 4))
        badr = {}
        for j, b in enumerate(sorted(own)):
            badr[b] = BLK + 0x80 * j
            out.append(w(badr[b] + 0x64, d["blocks"].get(b, d["fill"]), 4))
        for by in range(H):
            for bx in range(W):
                out.append(w(BLKARR + 4 * (by * W + bx), badr.get((bx, by), FILL), 4))
        ft = TILES + 0x7F000  # filler tile: kind 1, no controller
        out += [w(ft, FVT, 4), w(ft + 0x30, 1, 1)]
        tiles = {}
        for k, (x, y, kind, ci, linked, anchor, sub) in enumerate(d["tiles"]):
            a = TILES + 0x80 * k
            tiles[(x, y)] = a
            out += [w(a, FVT, 4), w(a + 4, x, 1), w(a + 5, y, 1), w(a + 0x30, kind, 1), w(a + 0x44, sub, 1),
                    w(a + 0x40, x if anchor else x + 1, 1), w(a + 0x41, y, 1)]
            if linked:
                out.append(w(a + 0x38, a, 4))
            if ci >= 0:
                out.append(w(a + 0x2C, PERS + 0x100 * ci, 4))
        for b, ba in badr.items():
            for tx in range(1, 4):
                for ty in range(1, 4):
                    t = tiles.get((b[0] * 5 + tx, b[1] * 5 + ty), ft)
                    out.append(w(ba + 4 * (tx * 5 + ty), t, 4))
        for i, (cls, g74, f8, hh, ff) in enumerate(d["ctrls"]):
            p = PERS + 0x100 * i
            out += [w(p, PVT, 4), w(p + 0xA, cls, 1), w(p + 0xF8, f8, 1)]
            out += [w(p + 0x18 + g, hh[g], 1) for g in range(4)] + [w(p + 0x1C + g, ff[g], 1) for g in range(4)]
            if g74 >= 0:
                out.append(w(p + 0x74, TGANG + 0x1000 * g74, 4))
        for k, c in enumerate(d["civ"]):
            p = PERS + 0xF000 + 0x100 * k
            out += [w(p, PVT, 4), w(p + 0xA, 0x15, 1)] + [w(p + 0x18 + g, c[g], 1) for g in range(4)] + [
                w(p + 0x1C + g, c[4 + g], 1) for g in range(4)]
            out.append(w(ELEC + 0xC + 4 * k, p, 4))
        for g in range(4):
            ga = TGANG + 0x1000 * g
            out += [w(GAME + 0x1FC + 4 * g, ga, 4), w(ga + 0xF8, g, 1), w(ga + 0x4CB, d["run"][g], 1)]
            out += bitgrid(ga + 0x54C, ga + 0x800, d["terr"].get(g, []))
            offs = d["offices"].get(g, [])
            for j, (b54, fk, bt, lk) in enumerate(offs):
                nd, ot = ONODE + 0x1000 * g + 0x10 * j, OTILE + 0x1000 * g + 0x100 * j
                fx, fy = 150 + j, 10 + 10 * g
                ft_ = ot + 0x80
                out += [w(nd, ot, 4), w(nd + 4, nd + 0x10 if j + 1 < len(offs) else 0, 4), w(ot + 0x54, b54, 1),
                        w(ot + 0x56, fx, 2), w(ot + 0x58, fy, 2), w(ft_, FVT, 4), w(ft_ + 0x30, fk, 1),
                        w(TBL + 4 * (fy * 200 + fx), ft_, 4)]
                if lk:
                    anc = ot + 0xC0
                    out += [w(ft_ + 0x38, anc, 4), w(anc, FVT, 4), w(anc + 0x3C, bt, 1)]
                else:
                    out.append(w(ft_ + 0x3C, bt, 1))
            if offs:
                out.append(w(ga + 0x1FC, ONODE + 0x1000 * g, 4))
        out.append(w(ELEC + 8, 2 + len(d["slots"]), 1))
        for k, g in enumerate(d["slots"]):
            out.append(w(ELEC + 0x14 + 4 * k, TGANG + 0x1000 * g, 4))
        # BitGrid_not's static result registers an atexit handler (HeapSize import unhandled): skip it
        out += ["stub 76a2f0:0:0", "read %x 24" % (ELEC + 0x24), "read %x %d" % (PGRID + 0x100, W * H // 8), "end"]
    return "\n".join(out) + "\n"


def sh_line(name, d):
    blocks = ",".join("%d.%d.%d" % (b[0], b[1], t) for b, t in sorted(d["blocks"].items())) or "-"
    terr = "/".join("%d:%s" % (g, "+".join("%d.%d" % c for c in cs)) for g, cs in sorted(d["terr"].items())) or "-"
    offices = "/".join("%d:%s" % (g, "+".join("%d.%d.%d.%d" % o for o in os_)) for g, os_ in
                       sorted(d["offices"].items())) or "-"
    civ = "/".join(".".join(str(v) for v in c) for c in d["civ"])
    tiles = ";".join(".".join(str(v) for v in t) for t in d["tiles"]) or "-"
    ctrls = ";".join("%d.%d.%d.%s.%s" % (c[0], c[1], c[2], ".".join(map(str, c[3])), ".".join(map(str, c[4])))
                     for c in d["ctrls"]) or "-"
    return "%s fn=%s fill=%d blocks=%s terr=%s run=%s offices=%s civ=%s slots=%s tiles=%s ctrls=%s" % (
        name, d["fn"], d["fill"], blocks, terr, "".join(map(str, d["run"])), offices, civ, ",".join(map(str, d["slots"])),
        tiles, ctrls)


def sh_golden(res, stdout):
    gold = []
    for name, d in SH_CASES:
        r = res.get(name)
        if not r or not r["reads"]:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        v, pg = r["reads"]
        if d["fn"] == "votes":
            gold.append("%s | ret=%d grid=%s" % (sh_line(name, d), r["ret"], "".join("%02x" % b for b in pg)))
        else:
            gold.append("%s | votes=%s" % (sh_line(name, d), ",".join(str(i32(v, 4 * k)) for k in range(6))))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Election_start 0x4BCD00 (this = the election): mayor game +0x2A4 (life state +0x6C), judges = game list +0xE4
# (nodes {obj, next, prev}, flag byte +0x80); Person15_ctor 0x408C47 stubbed as a ctor with a vtable whose +0x0C is a
# plain `ret`; the list append 0x45F370 real; the share functions 0x4BC1D0 / 0x4BC3F0 stubbed (hit log). The
# election is preset with junk to show the clearing. Golden line: NAME mayor=<none|flags hex> judges=f,f,.. |
# civ1=.. civ2=.. (M = mayor +0x48, J<i> = judge i, N<k> = k-th new judge) flags=<+0x80 of every list entry>
# week= hold= count= b0= gangs= votes= shares=<called share function or ->

MAYOR, JUD, JNODE, JVT = 0x20300000, 0x20310000, 0x20320000, 0x20C02000
ST_CASES = [
    ("alive_three", dict(mayor=0, judges=(0, 0, 0))),
    ("alive_one_flagged", dict(mayor=0, judges=(0, 1, 0))),
    ("alive_one", dict(mayor=0, judges=(0,))),
    ("alive_high_bit", dict(mayor=0x40000000, judges=(0, 0))),
    ("dead_two", dict(mayor=0x08000000, judges=(0, 0))),
    ("dead_state_6", dict(mayor=0x30000000, judges=(0, 0, 0, 0))),
    ("none_one", dict(mayor=None, judges=(0,))),
    ("none_first_flagged", dict(mayor=None, judges=(1, 0, 0))),
    ("none_last_flagged", dict(mayor=None, judges=(0, 0, 1))),
]


def st_spec():
    out = ["# generated by tools/electcase.py start"]
    for name, d in ST_CASES:
        out += ["case " + name, "func 4bcd00", "this %x" % ELEC, w(0x7C0024, GAME, 4)]
        out += [w(ELEC, 7, 1), w(ELEC + 1, 3, 1), w(ELEC + 4, 1, 4), w(ELEC + 8, 5, 1), w(ELEC + 0xC, 0x1234, 4),
                w(ELEC + 0x10, 0x5678, 4)] + [w(ELEC + 0x14 + 4 * k, 0x9000 + k, 4) for k in range(4)] + [
                w(ELEC + 0x24 + 4 * k, 11 * (k + 1), 4) for k in range(6)]
        if d["mayor"] is not None:
            out += [w(GAME + 0x2A4, MAYOR, 4), w(MAYOR + 0x6C, d["mayor"], 4)]
        js = d["judges"]
        for i, f in enumerate(js):
            j, nd = JUD + 0x100 * i, JNODE + 0x10 * i
            out += [w(j + 0x80, f, 1), w(nd, j, 4), w(nd + 4, nd + 0x10 if i + 1 < len(js) else 0, 4),
                    w(nd + 8, nd - 0x10 if i else 0, 4)]
        if js:
            out += [w(GAME + 0xE4, JNODE, 4), w(GAME + 0xE8, JNODE + 0x10 * (len(js) - 1), 4),
                    w(GAME + 0xF0, len(js), 4)]
        out += code(CODE + 32, [0xC3]) + [w(JVT + 0xC, CODE + 32, 4)]
        out += ["ctor 408c47 0 %x" % JVT, "stub 4bc1d0:0:0", "stub 4bc3f0:0:0", "hit 4bc1d0", "hit 4bc3f0",
                "read %x 60" % ELEC, "objs %x 16 84" % (GAME + 0xE4), "end"]
    return "\n".join(out) + "\n"


def st_golden(res, stdout):
    gold = []
    for name, d in ST_CASES:
        r = res.get(name)
        if not r or not r["reads"]:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        e = r["reads"][0]
        n_new = 0
        tags = {MAYOR + 0x48: "M"}
        for i in range(len(d["judges"])):
            tags[JUD + 0x100 * i] = "J%d" % i
        flags = []
        for a, b in r["objs"]:
            if a not in tags:
                tags[a] = "N%d" % n_new
                n_new += 1
            flags.append(str(b[0x80]))
        tag = lambda a: tags.get(a, "?%x" % a)
        shares = ",".join(h[0] for h in r["hits"]) or "-"
        gold.append("%s mayor=%s judges=%s | civ1=%s civ2=%s flags=%s week=%d hold=%d count=%d b0=%d gangs=%s "
                    "votes=%s shares=%s" % (
                        name, "none" if d["mayor"] is None else "%x" % d["mayor"], ",".join(map(str, d["judges"])),
                        tag(u32(e, 0xC)), tag(u32(e, 0x10)), ",".join(flags), e[1], u32(e, 4), e[8], e[0],
                        ",".join(str(u32(e, 0x14 + 4 * k)) for k in range(4)),
                        ",".join(str(i32(e, 0x24 + 4 * k)) for k in range(6)), shares))
    return gold

# ---------------------------------------------------------------------------------------------------------------
# GangPlan_patrol_orders 0x675A30 (this = a node; args grid, list, n): GangPlan_new_order 0x6751F0 replaced by a bump
# allocator over ORD (0x58 bytes, type at +0x14), the list append / BitGrid code real (areas on the emulator heap,
# read back through the order's +0x2C data pointer). Golden line: NAME n=.. cells=x.y+.. | orders=<cells of each
# order, x.y+.., orders separated by '/'> men=<+0x15 of each>

ORD, BUMP, PLIST, PNODE, PSRC = 0x20400000, 0x20410000, 0x20420000, 0x20430000, 0x20440000
HEAPB, HEAP_READ = 0x10000000, 0x40000


def rect(x0, y0, x1, y1):
    return [(x, y) for y in range(y0, y1) for x in range(x0, x1)]


PT_CASES = [
    ("one", dict(n=8, cells=[(10, 10)])),
    ("row20", dict(n=8, cells=[(x, 5) for x in range(5, 25)])),
    ("square6", dict(n=8, cells=rect(10, 10, 16, 16))),
    ("column0", dict(n=8, cells=[(0, y) for y in range(10)])),
    ("columns01", dict(n=8, cells=[(x, y) for x in (0, 1) for y in range(6)])),
    ("n1", dict(n=1, cells=rect(3, 3, 6, 5))),
    ("n10_scatter", dict(n=10, cells=[((7 * i) % 40, (11 * i + 3) % 32) for i in range(1, 40)])),
    ("corner", dict(n=8, cells=rect(35, 28, 40, 32))),
    ("big", dict(n=8, cells=rect(5, 5, 25, 15))),
    ("edge_rows", dict(n=8, cells=[(x, 0) for x in range(40)] + [(x, 31) for x in range(0, 40, 3)])),
]


def pt_spec():
    out = ["# generated by tools/electcase.py patrol"]
    for name, d in PT_CASES:
        out += ["case " + name, "func 675a30", "this %x" % PNODE, "arg %x" % PSRC, "arg %x" % PLIST,
                "arg %x" % d["n"], w(0x7C0024, GAME, 4), w(BUMP, ORD, 4)]
        out += bitgrid(PSRC, PSRC + 0x100, d["cells"])
        out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        out += ["read %x %d" % (ORD, 0x58 * 64), "read %x %d" % (HEAPB, HEAP_READ), "list %x 64" % PLIST, "end"]
    return "\n".join(out) + "\n"


def pt_golden(res, stdout):
    gold = []
    for name, d in PT_CASES:
        r = res.get(name)
        if not r or len(r["reads"]) < 2:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        ords, heap = r["reads"]
        listed = r["lists"][0] if r["lists"] else []
        areas, men = [], []
        for a in listed:
            o = ords[a - ORD:a - ORD + 0x58]
            data, gw, gh = u32(o, 0x2C), u32(o, 0x30), u32(o, 0x34)
            bs = heap[data - HEAPB:data - HEAPB + gw * gh // 8]
            cells = ["%d.%d" % (i % gw, i // gw) for i in range(gw * gh) if bs[i >> 3] & (0x80 >> (i & 7))]
            areas.append("+".join(cells))
            men.append("%d:%d" % (o[0x14], o[0x15]))
        gold.append("%s n=%d cells=%s | orders=%s men=%s" % (name, d["n"], "+".join("%d.%d" % c for c in d["cells"]),
                                                            "/".join(areas) or "-", ",".join(men) or "-"))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Attack IBusiness 55 (0x73C3B0) / Attack LBusiness 57 (0x73DEE0) with a non-empty intel list, called directly
# (this = node, arg = planning list): our gang 0x20100000 (+0xF8 me, stance +0x4BB + t), the intel list at
# +0x5B8 / +0x5D8 + 0x94 t ({head, tail, cursor +8, count +0xC, flag +0x1C}, nodes {obj, next, prev}); tiles with
# the fake vtable of `shares` plus vt +0x68 = byte +0x31 (Tile_controller_gang); Tile_anchor 0x5C4610 replaced by
# "x += 1"; GangPlan_new_order 0x6751F0 a bump allocator; GangPlan_block_orders 0x6753B0 `ret 0xC` (hit log);
# BitGrid_set 0x405420 logged (explore / strategy-4 blocks). At least 3 entries, so no Obtain Info child.
# Golden line: NAME kind= t= stance= seed= ents=<x.y.ctrl[.lx.ly.lkind.lctrl]>;.. cands=<x.y.kind.linked.gang>;.. |
# orders=<kind@x.y[:ctrl][!flags]>,.. sets=<bx.by>,.. block=<0x6753B0 calls> draws=N

BGANG, BNODE, BTREE, BVT, BLIST = 0x20100000, 0x20000000, 0x20110000, 0x780F5C, 0x20F10000
BORD, BBUMP, BLN = 0x20400000, 0x20410000, 0x20E00000
BCTRL = 0x20B00000


def E(x, y, ctrl=-1, linked=None):
    """an intel-list business at (x, y) with controller index ctrl; linked = (lx, ly, kind, ctrl) for 55"""
    return (x, y, ctrl, linked)


def bz(name, kind, stance, seed, ents, cands=(), t=2):
    return (name, dict(kind=kind, stance=stance, seed=seed, ents=ents, cands=cands, t=t))


ENT3 = (E(51, 51, 0, (61, 56, 3, 1)), E(52, 52, 1), E(71, 66, -1, (73, 68, 2, 2)))
ENT57 = (E(51, 51, 0), E(52, 52, 1), E(71, 66, -1))
CANDS = ((51, 52, 3, 0, 15), (53, 51, 9, 0, 15), (53, 53, 3, 1, 15), (52, 53, 3, 0, 2), (72, 66, 3, 0, 15),
         (73, 67, 9, 0, 15), (71, 67, 4, 0, 15))
BIG = tuple(E(5 * (i % 8) + 6, 5 * (i // 8) + 6, i % 3, (5 * (i % 8) + 7, 5 * (i // 8) + 7, 3, (i + 1) % 3))
            for i in range(16))
BZ_CASES = [bz("ib_s4", 55, 1, 1, ENT3, CANDS), bz("lb_s4", 57, 0, 1, ENT57, CANDS),
            bz("ib_s4_seed7", 55, 1, 7, ENT3, CANDS)] + [
    bz("ib_war_s%d" % s, 55, 4, s, ENT3, CANDS) for s in (1, 2, 3, 5, 8, 13)] + [
    bz("lb_war_s%d" % s, 57, 4, s, ENT57, CANDS) for s in (1, 2, 3, 5, 8, 13)] + [
    bz("ib_cease_s%d" % s, 55, 2, s, ENT3, CANDS) for s in (4, 6)] + [
    bz("ib_big_war_s%d" % s, 55, 4, s, BIG) for s in (1, 2, 3, 5, 8)] + [
    bz("lb_big_war_s%d" % s, 57, 4, s, BIG) for s in (1, 3)] + [
    # War with a Cease Fire draw of index 0: strategies 1 then 0 (torch)
    bz("ib_war_torch_s23", 55, 4, 23, ENT3, CANDS), bz("lb_war_torch_s25", 57, 4, 25, ENT57, CANDS),
    bz("ib_big_war_torch_s27", 55, 4, 27, BIG), bz("lb_big_war_torch_s46", 57, 4, 46, BIG)]


def bz_spec():
    out = ["# generated by tools/electcase.py biz"]
    for name, d in BZ_CASES:
        k, t = d["kind"], d["t"]
        out += ["case " + name, "func %x" % (0x73C3B0 if k == 55 else 0x73DEE0), "this %x" % BNODE, "arg %x" % BLIST,
                "seed %x" % d["seed"], w(0x7C0024, GAME, 4), w(GAME + 0x2C8, W, 4), w(GAME + 0x2CC, H, 4),
                w(GAME, BLKARR, 4), w(BBUMP, BORD, 4)]
        out += [w(BNODE, BVT, 4), w(BNODE + 4, k, 4), w(BNODE + 8, t, 4), w(BNODE + 0x10, BGANG, 4),
                w(BNODE + 0x14, BTREE, 4), w(BNODE + 0x1C, 1, 4), w(BTREE + 4, BGANG, 4), w(BTREE + 0x4C, BNODE, 4),
                w(BTREE + 0xC + k, 1, 1), w(BGANG + 0xF8, 1, 1), w(BGANG + 0x4BB + t, d["stance"], 1)]
        for g in range(4):
            out.append(w(GAME + 0x1FC + 4 * g, TGANG + 0x1000 * g, 4))
        out += code(CODE, [0x8A, 0x41, 0x30, 0xC3, 0x8B, 0x41, 0x38, 0xC3, 0x8B, 0x41, 0x2C, 0xC3, 0x8A, 0x41, 0x31, 0xC3])
        out += [w(FVT + 0x20, CODE, 4), w(FVT + 0x11C, CODE + 4, 4), w(FVT + 0xA8, CODE + 8, 4),
                w(FVT + 0x68, CODE + 12, 4)]
        out += code(0x5C4610, [0x8B, 0x44, 0x24, 0x04, 0xFF, 0x00, 0xC2, 0x08, 0x00])
        out += code(0x664D50, [0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0x69, 0xC9, 0xC8, 0, 0, 0, 0x01, 0xC8,
                               0x8B, 0x04, 0x85] + le(TBL) + [0xC2, 0x08, 0x00])
        out += code(0x6751F0, [0xA1] + le(BBUMP) + [0x83, 0x05] + le(BBUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        out += code(0x6753B0, [0xC2, 0x0C, 0x00])
        tiles, n = {}, [0]

        def tile(x, y, kind, ctrl=-1, linked=0, gang=15, lpos=None):
            a = TILES + 0x80 * n[0]
            n[0] += 1
            tiles[(x, y)] = a
            o = [w(a, FVT, 4), w(a + 4, x, 1), w(a + 5, y, 1), w(a + 0x30, kind, 1), w(a + 0x31, gang, 1)]
            if linked:
                o.append(w(a + 0x38, a, 4))
            if ctrl >= 0:
                o.append(w(a + 0x2C, BCTRL + 0x100 * ctrl, 4))
            if lpos:
                o += [w(a + 0x56, lpos[0], 2), w(a + 0x58, lpos[1], 2)]
            return o

        for i in range(4):
            c = BCTRL + 0x100 * i
            out += [w(c + 0x3E, 10 + 3 * i, 1), w(c + 0x3F, 20 + 5 * i, 1)]
        nodes = []
        for (x, y, ci, lk) in d["ents"]:
            out += tile(x, y, 2 if k == 55 else 3, ci, gang=t, lpos=(lk[0], lk[1]) if lk else (0, 0))
            nodes.append(tiles[(x, y)])
            if lk and k == 55:
                out += tile(lk[0], lk[1], lk[2], lk[3], gang=t)
                out.append(w(TBL + 4 * (lk[1] * 200 + lk[0]), tiles[(lk[0], lk[1])], 4))
        for (x, y, kd, lkd, g) in d["cands"]:
            if (x, y) not in tiles:
                out += tile(x, y, kd, -1, lkd, g)
        rec = BGANG + (0x5B8 if k == 55 else 0x5D8) + 0x94 * t
        for i, a in enumerate(nodes):
            nd = BLN + 0x10 * i
            out += [w(nd, a, 4), w(nd + 4, nd + 0x10 if i + 1 < len(nodes) else 0, 4),
                    w(nd + 8, nd - 0x10 if i else 0, 4)]
        out += [w(rec, BLN, 4), w(rec + 4, BLN + 0x10 * (len(nodes) - 1), 4), w(rec + 0xC, len(nodes), 4)]
        ft = TILES + 0x7F000
        out += [w(ft, FVT, 4), w(ft + 0x30, 1, 1), w(ft + 0x31, 15, 1)]
        blocks = sorted({(x // 5, y // 5) for (x, y) in tiles})
        badr = {b: BLK + 0x80 * j for j, b in enumerate(blocks)}
        for by in range(H):
            for bx in range(W):
                out.append(w(BLKARR + 4 * (by * W + bx), badr.get((bx, by), FILL), 4))
        for b, ba in badr.items():
            for tx in range(1, 4):
                for ty in range(1, 4):
                    out.append(w(ba + 4 * (tx * 5 + ty), tiles.get((b[0] * 5 + tx, b[1] * 5 + ty), ft), 4))
        out += ["stub 76a2f0:0:0", "hitargs 405420 2", "hit 6753b0", "read %x %d" % (BORD, 0x58 * 64), "end"]
    return "\n".join(out) + "\n"


def bz_golden(res, stdout):
    gold = []
    for name, d in BZ_CASES:
        r = res.get(name)
        if not r or not r["reads"] or r["ret"] is None:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        ords = r["reads"][0]
        os_ = []
        for j in range(64):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if not o[0x14]:
                break
            s = "%d@%d.%d" % (o[0x14], u32(o, 0x18) & 0xFFFF, u32(o, 0x1A) & 0xFFFF)
            tg = u32(o, 0x20)
            if tg:
                s += ":%d" % ((tg - BCTRL) // 0x100)
            if u32(o, 0x10):
                s += "!%x" % u32(o, 0x10)
            os_.append(s)
        sets = []
        for h in r["hits"]:
            if h[0] == "405420":
                c = "%d.%d" % (int(h[3], 16), int(h[4], 16))
                if c not in sets:
                    sets.append(c)
        block = sum(1 for h in r["hits"] if h[0] == "6753b0")
        ents = ";".join("%d.%d.%d" % e[:3] + ("" if not e[3] else ".%d.%d.%d.%d" % e[3]) for e in d["ents"])
        cands = ";".join(".".join(map(str, c)) for c in d["cands"]) or "-"
        gold.append("%s kind=%d t=%d stance=%d seed=%d ents=%s cands=%s | orders=%s sets=%s block=%d draws=%d" % (
            name, d["kind"], d["t"], d["stance"], d["seed"], ents, cands, ",".join(os_) or "-",
            ",".join(sets) or "-", block, r["draws"]))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Attack Protection 56 (0x73D500) called directly (this = node, arg = planning list), strategies 1 / 2 / 3 (seeds and
# stances that never draw strategy 0, whose snap 0x60DCC0 needs the street map): our gang 0x20100000 (stance
# +0x4BB + t), intel record +0x5A4 + 0x94 t: grid +0x04 (40 x 32 BitGrid), list +0x74 (tiles, `+0x04/+0x05`);
# the target's territory +0x54C empty (no Obtain Info child); Tile_anchor 0x5C4610 "x += 1"; GangPlan_new_order a
# bump allocator that also copies the node's +0x40 into +0x54; block orders 0x6753B0 `ret 0xC` (hit + args); the
# patrol orders 0x675A30 real (areas read from the emulator heap). Golden line: NAME stance= seed= prio= grid=<cells>
# owned=<x.y>;.. | orders=<21@x.y | 14/p/cells>,.. block=<kinds of the block-order calls> draws=N

def pr(name, stance, seed, grid, owned, prio=0, t=2):
    return (name, dict(stance=stance, seed=seed, grid=grid, owned=owned, prio=prio, t=t))


PGR = [(3, 3), (4, 3), (5, 3), (20, 10), (21, 11), (0, 7), (39, 31)]
POWN = [(16, 16), (21, 16), (26, 21), (31, 26), (36, 31)]
POWN_BIG = [(5 * (i % 10) + 1, 5 * (i // 10) + 2) for i in range(32)]


def war_seeds(first_ok, n):
    """seeds whose third draw (the Cease Fire table at War) gives a first strategy in first_ok"""
    tab = [1, 1, 2, 2, 2, 3, 3, 3, 3, 3]
    out, seed = [], 1
    while len(out) < n:
        s, v = seed, []
        for _ in range(3):
            s = (s * 214013 + 2531011) & 0xFFFFFFFF
            v.append(((s >> 16) & 0x7FFF) % 10)
        if tab[v[2]] in first_ok:
            out.append(seed)
        seed += 1
    return out


PR_CASES = [pr("peace_extort", 1, 1, PGR, POWN), pr("cease_s1", 2, 1, PGR, POWN), pr("cease_s2", 2, 2, PGR, POWN),
            pr("cease_s3", 2, 3, PGR, POWN), pr("aggr_s5", 3, 5, PGR, POWN, prio=3)] + [
    pr("war_s%d" % s, 4, s, PGR, POWN, prio=-2) for s in war_seeds((2, 3), 4)] + [
    pr("war_big_s%d" % s, 4, s, PGR, POWN_BIG) for s in war_seeds((2,), 2)] + [
    pr("cease_big_s%d" % s, 2, s, [(x, y) for x in range(0, 12) for y in range(0, 3)], POWN_BIG) for s in (7, 9)]


def pr_spec():
    out = ["# generated by tools/electcase.py protection"]
    for name, d in PR_CASES:
        t = d["t"]
        rec = BGANG + 0x5A4 + 0x94 * t
        out += ["case " + name, "func 73d500", "this %x" % BNODE, "arg %x" % BLIST, "seed %x" % d["seed"],
                w(0x7C0024, GAME, 4), w(GAME + 0x2C8, W, 4), w(GAME + 0x2CC, H, 4), w(BBUMP, BORD, 4)]
        out += [w(BNODE, BVT, 4), w(BNODE + 4, 56, 4), w(BNODE + 8, t, 4), w(BNODE + 0x10, BGANG, 4),
                w(BNODE + 0x14, BTREE, 4), w(BNODE + 0x1C, 1, 4), w(BNODE + 0x40, d["prio"], 4),
                w(BTREE + 4, BGANG, 4), w(BTREE + 0x4C, BNODE, 4), w(BTREE + 0xC + 56, 1, 1), w(BGANG + 0xF8, 1, 1),
                w(BGANG + 0x4BB + t, d["stance"], 1)]
        for g in range(4):
            ga = TGANG + 0x1000 * g
            out += [w(GAME + 0x1FC + 4 * g, ga, 4)] + bitgrid(ga + 0x54C, ga + 0x800, [])
        out += code(0x5C4610, [0x8B, 0x44, 0x24, 0x04, 0xFF, 0x00, 0xC2, 0x08, 0x00])
        out += code(0x6751F0, [0xA1] + le(BBUMP) + [0x83, 0x05] + le(BBUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0x8B, 0x51, 0x40, 0x89, 0x50, 0x54, 0xC2, 0x04, 0x00])
        out += code(0x6753B0, [0xC2, 0x0C, 0x00])
        out += bitgrid(rec + 4, rec + 0x2000, d["grid"])
        own = d["owned"]
        for i, (x, y) in enumerate(own):
            a, nd = TILES + 0x80 * i, BLN + 0x10 * i
            out += [w(a + 4, x, 1), w(a + 5, y, 1), w(nd, a, 4), w(nd + 4, nd + 0x10 if i + 1 < len(own) else 0, 4),
                    w(nd + 8, nd - 0x10 if i else 0, 4)]
        if own:
            out += [w(rec + 0x74, BLN, 4), w(rec + 0x78, BLN + 0x10 * (len(own) - 1), 4), w(rec + 0x80, len(own), 4)]
        out += ["stub 76a2f0:0:0", "hitargs 6753b0 3", "read %x %d" % (BORD, 0x58 * 64),
                "read %x %d" % (HEAPB, HEAP_READ), "end"]
    return "\n".join(out) + "\n"


def pr_golden(res, stdout):
    gold = []
    for name, d in PR_CASES:
        r = res.get(name)
        if not r or len(r["reads"]) < 2 or r["ret"] is None:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        ords, heap = r["reads"]
        os_ = []
        for j in range(64):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if not o[0x14]:
                break
            if o[0x14] == 14:
                data, gw, gh = u32(o, 0x2C), u32(o, 0x30), u32(o, 0x34)
                bs = heap[data - HEAPB:data - HEAPB + gw * gh // 8]
                cells = "+".join("%d.%d" % (i % gw, i // gw) for i in range(gw * gh) if bs[i >> 3] & (0x80 >> (i & 7)))
                os_.append("14/%d/%d/%s" % (i32(o, 0x54), o[0x15], cells))
            else:
                os_.append("%d@%d.%d" % (o[0x14], u32(o, 0x18) & 0xFFFF, u32(o, 0x1A) & 0xFFFF))
        block = [str(int(h[4], 16)) for h in r["hits"] if h[0] == "6753b0"]
        gold.append("%s stance=%d seed=%d prio=%d grid=%s owned=%s | result=%d orders=%s block=%s draws=%d" % (
            name, d["stance"], d["seed"], d["prio"], "+".join("%d.%d" % c for c in d["grid"]),
            ";".join("%d.%d" % c for c in d["owned"]) or "-", r["ret"] & 0xFF, ",".join(os_) or "-",
            ",".join(block) or "-", r["draws"]))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Attack Protection 56 strategy 0 (helper run10_ai): War seeds whose Cease Fire draw gives strategy 1, so the second
# pass is strategy 0 (smash 27 / torch 28 / bomb 25 by temper +0x4BA). Same fabrication as `protection`, plus
# 0x60B040 (the snap's inner step) stubbed (ret 4, hit counted) and Map_tile_at 0x664D50 a table lookup (y*200+x)
# whose entries at the grid cells x 5 are a tile with vt +0x68 = byte +0x31 (gang controller, 0xF unless listed in
# `bad`; `miss` = no tile, so the snap loops 1000 times). Golden line: NAME stance= seed= temper= grid= owned= bad=
# miss= | result=N orders=<kind@x.y.sx.sy>,.. snaps=N draws=N

def sm(name, seed, temper, grid, owned=(), bad=(), miss=()):
    return (name, dict(stance=4, seed=seed, temper=temper, grid=grid, owned=owned, bad=bad, miss=miss, prio=0, t=2))


SM_SEEDS = war_seeds((1,), 6)
SGR = [(3, 3), (4, 3), (5, 3), (20, 10), (21, 11), (0, 7), (39, 31), (12, 20)]
SM_CASES = [sm("t0_s%d" % SM_SEEDS[0], SM_SEEDS[0], 0, SGR), sm("t1_s%d" % SM_SEEDS[1], SM_SEEDS[1], 1, SGR),
            sm("t2_s%d" % SM_SEEDS[2], SM_SEEDS[2], 2, SGR, POWN[:2]),
            sm("t1_big_s%d" % SM_SEEDS[3], SM_SEEDS[3], 1, [(x, y) for x in range(0, 40, 3) for y in range(0, 32, 4)]),
            sm("t0_one_s%d" % SM_SEEDS[4], SM_SEEDS[4], 0, [(17, 9)], POWN),
            sm("t2_bad_s%d" % SM_SEEDS[5], SM_SEEDS[5], 2, SGR, (), bad=((20, 10), (5, 3))),
            sm("t1_miss_s%d" % SM_SEEDS[0], SM_SEEDS[0], 1, [(30, 30)], (), miss=((30, 30),)),
            sm("t0_empty_s%d" % SM_SEEDS[1], SM_SEEDS[1], 0, [])]


def sm_spec():
    out = ["# generated by tools/electcase.py smash"]
    stile = TILES + 0x40000
    for name, d in SM_CASES:
        t = d["t"]
        rec = BGANG + 0x5A4 + 0x94 * t
        out += ["case " + name, "func 73d500", "this %x" % BNODE, "arg %x" % BLIST, "seed %x" % d["seed"],
                w(0x7C0024, GAME, 4), w(GAME + 0x2C8, W, 4), w(GAME + 0x2CC, H, 4), w(BBUMP, BORD, 4)]
        out += [w(BNODE, BVT, 4), w(BNODE + 4, 56, 4), w(BNODE + 8, t, 4), w(BNODE + 0x10, BGANG, 4),
                w(BNODE + 0x14, BTREE, 4), w(BNODE + 0x1C, 1, 4), w(BNODE + 0x40, d["prio"], 4),
                w(BTREE + 4, BGANG, 4), w(BTREE + 0x4C, BNODE, 4), w(BTREE + 0xC + 56, 1, 1), w(BGANG + 0xF8, 1, 1),
                w(BGANG + 0x4BB + t, d["stance"], 1), w(BGANG + 0x4BA, d["temper"], 1)]
        for g in range(4):
            ga = TGANG + 0x1000 * g
            out += [w(GAME + 0x1FC + 4 * g, ga, 4)] + bitgrid(ga + 0x54C, ga + 0x800, [])
        out += code(0x5C4610, [0x8B, 0x44, 0x24, 0x04, 0xFF, 0x00, 0xC2, 0x08, 0x00])
        out += code(0x6751F0, [0xA1] + le(BBUMP) + [0x83, 0x05] + le(BBUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0x8B, 0x51, 0x40, 0x89, 0x50, 0x54, 0xC2, 0x04, 0x00])
        out += code(0x6753B0, [0xC2, 0x0C, 0x00])
        out += code(CODE, [0x8A, 0x41, 0x31, 0xC3])
        out += code(0x664D50, [0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0x69, 0xC9, 0xC8, 0, 0, 0, 0x01, 0xC8,
                               0x8B, 0x04, 0x85] + le(TBL) + [0xC2, 0x08, 0x00])
        out += [w(FVT + 0x68, CODE, 4)]
        for k, (x, y) in enumerate(d["grid"]):
            if (x, y) in d["miss"]:
                continue
            a = stile + 0x40 * k
            out += [w(a, FVT, 4), w(a + 0x31, 2 if (x, y) in d["bad"] else 0xF, 1),
                    w(TBL + 4 * (5 * y * 200 + 5 * x), a, 4)]
        out += bitgrid(rec + 4, rec + 0x2000, d["grid"])
        own = d["owned"]
        for i, (x, y) in enumerate(own):
            a, nd = TILES + 0x80 * i, BLN + 0x10 * i
            out += [w(a + 4, x, 1), w(a + 5, y, 1), w(nd, a, 4), w(nd + 4, nd + 0x10 if i + 1 < len(own) else 0, 4),
                    w(nd + 8, nd - 0x10 if i else 0, 4)]
        if own:
            out += [w(rec + 0x74, BLN, 4), w(rec + 0x78, BLN + 0x10 * (len(own) - 1), 4), w(rec + 0x80, len(own), 4)]
        out += ["stub 76a2f0:0:0", "stub 60b040:4:0", "hit 60b040", "hitargs 6753b0 3",
                "read %x %d" % (BORD, 0x58 * 64), "end"]
    return "\n".join(out) + "\n"


def sm_golden(res, stdout):
    gold = []
    for name, d in SM_CASES:
        r = res.get(name)
        if not r or not r["reads"] or r["ret"] is None:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        ords = r["reads"][0]
        os_ = []
        for j in range(64):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if not o[0x14]:
                break
            os_.append("%d@%d.%d.%d.%d" % (o[0x14], o[0x18] | o[0x19] << 8, o[0x1A] | o[0x1B] << 8, o[0x1C], o[0x1D]))
        snaps = sum(1 for h in r["hits"] if h[0] == "60b040")
        gold.append("%s stance=%d seed=%d temper=%d grid=%s owned=%s bad=%s miss=%s | result=%d orders=%s snaps=%d "
                    "draws=%d" % (name, d["stance"], d["seed"], d["temper"], "+".join("%d.%d" % c for c in d["grid"]) or "-",
                                  ";".join("%d.%d" % c for c in d["owned"]) or "-",
                                  "+".join("%d.%d" % c for c in d["bad"]) or "-",
                                  "+".join("%d.%d" % c for c in d["miss"]) or "-", r["ret"] & 0xFF,
                                  ",".join(os_) or "-", snaps, r["draws"]))
    return gold


PARTS = {"shares": (sh_spec, sh_golden, "elect_shares.txt"), "start": (st_spec, st_golden, "elect_start.txt"),
         "patrol": (pt_spec, pt_golden, "elect_patrol.txt"),
         "biz": (bz_spec, bz_golden, "elect_biz.txt"),
         "protection": (pr_spec, pr_golden, "elect_protection.txt"),
         "smash": (sm_spec, sm_golden, "elect_smash.txt")}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    part = args[0]
    proj = args[1] if len(args) > 1 else "12"
    spec, golden, fname = PARTS[part]
    opt = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--") and "=" in a)
    if "spec" in opt:
        open(opt["spec"], "w").write(spec())
        return
    if "out" in opt:
        res, stdout = parse_out(open(opt["out"], encoding="utf-8-sig", errors="replace").read())
    else:
        res, stdout = run_spec(spec(), proj)
    gold = golden(res, stdout)
    print("\n".join(gold))
    if "-n" not in sys.argv:
        open(os.path.join(CASEDIR, fname), "w", newline="\n").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
