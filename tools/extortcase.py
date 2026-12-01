# SPDX-License-Identifier: GPL-3.0-or-later
"""Extort tile callback 0x690F50 (via 0x690F20) on a fabricated 1 x 1 block map (EmuMap.java oracle).

    python -I tools/extortcase.py [-v]       prints the golden lines used by sim::gang_ai_extort tests

Block: street ring (kind 0x14), inner 3 x 3 tiles. Inner tile token (x outer order as recruitcase.RING, plus the
centre): char 1 kind ('3' kind-3 business, vtable 0x780AC0 whose anchor slot +0x11C returns 0; 'a' plain building
kind 10, vtable 0x7801B0); char 2 '.' nobody, 'o' owner (+0x30) = gang 1, 'c' controller (+0x2C) = gang 1,
'x' controller = gang 2, 'y' owner = gang 2; char 3 building type (1 = no doors, 2 = doors on all sides).
The callback runs for one tile (x, y) as gang 1's Extort node, with flags: G = the cell is already in the search grid,
P = already in the gang's week grid +0x55C, F = count = budget (5). Output: name ret count bit draws.
"""
import os
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapcase as mc  # noqa: E402

ROOT = mc.ROOT
GANGS = 0x21100000          # gang g at GANGS + g * 0x800
NODE = 0x21180000
GRID = 0x21190000           # BitGrid struct, data at GRID + 0x100
P55C_DATA = 0x211A0000      # data of gang 1 +0x55C
COUNT, BUDGET = 0x211B0000, 0x211B0004
VT_K3 = 0x780AC0
INNER = [(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (2, 3), (3, 1), (3, 2), (3, 3)]
FREE = ["3.2"] * 9


def toks(**kw):
    t = list(FREE)
    for k, v in kw.items():
        x, y = int(k[1]), int(k[2])
        t[INNER.index((x, y))] = v
    return t


# name, tokens, (x, y), flags
CASES = [
    ("plain", toks(), (1, 1), ""),
    ("owned_us", toks(t11="3o2"), (1, 1), ""),
    ("ctrl_us", toks(t11="3c2"), (1, 1), ""),
    ("ctrl_other", toks(t11="3x2"), (1, 1), ""),
    ("owned_other", toks(t11="3y2"), (1, 1), ""),
    ("no_door", toks(t11="3.1"), (1, 1), ""),
    ("kind10", toks(t11="a.2"), (1, 1), ""),
    ("full", toks(), (1, 1), "F"),
    ("in_grid", toks(), (1, 1), "G"),
    ("in_55c", toks(), (1, 1), "P"),
    ("centre_none", toks(), (2, 2), ""),
    ("centre_owned_ring", toks(t11="3o2"), (2, 2), ""),
    ("centre_ctrl_ring_nodoor", toks(t11="3c1", t12="3c2"), (2, 2), ""),
    ("edge_33", toks(), (3, 3), ""),
    ("out_of_map", toks(), (200, 3), ""),
]


def build(tokens):
    text = ["size 1 1"]
    for l in open(os.path.join(ROOT, "crates/sim/src/path_maps/grid3.txt")):
        if l.startswith("q "):
            text.append(l.strip())
    text.append("door 2 1 1 1 1")
    for y in range(5):
        row = []
        for x in range(5):
            if x in (0, 4) or y in (0, 4):
                row.append("S14")
            else:
                row.append("#" + tokens[INNER.index((x, y))][2])
        text.append("row %d %s" % (y, " ".join(row)))
    return "\n".join(text) + "\n"


def run(cases):
    tmp = tempfile.mkdtemp(prefix="extortcase")
    spec = []
    for name, tokens, (cx, cy), flags in cases:
        mp = os.path.join(tmp, name + ".txt")
        open(mp, "w").write(build(tokens))
        img = bytearray(mc.image(mc.parse_map(mp)))
        gang = bytearray(0x2000)
        for g in range(4):
            gang[g * 0x800 + 0xF8] = g
            gang[g * 0x800 + 10] = 0x1E
            struct.pack_into("<I", gang, g * 0x800 + 0x84, g)
        # gang 1 +0x55C: 200 x 160 grid
        struct.pack_into("<IIII", gang, 0x800 + 0x55C, P55C_DATA, 200, 160, 4000)
        for (x, y), t in zip(INNER, tokens):
            ta = mc.TILES + (y * 5 + x) * 0x80
            if t[0] == "3":
                struct.pack_into("<I", img, ta - mc.GAME, VT_K3)
                img[ta + 7 - mc.GAME] = 3
            who = {"o": (0x30, 1), "c": (0x2C, 1), "x": (0x2C, 2), "y": (0x30, 2)}.get(t[1])
            if who:
                struct.pack_into("<I", img, ta + who[0] - mc.GAME, GANGS + who[1] * 0x800)
        ip = os.path.join(tmp, name + ".bin")
        open(ip, "wb").write(img)
        gp = os.path.join(tmp, name + "_g.bin")
        open(gp, "wb").write(gang)
        cell = cy * 200 + cx
        lines = ["case " + name, "func 690f50", "seed 3039", "load %x %s" % (mc.GAME, ip), "w 7c0024 %x 4" % mc.GAME,
                 "load %x %s" % (GANGS, gp), "w %x %x 4" % (NODE + 0x10, GANGS + 0x800),
                 "w %x %x 4" % (GRID, GRID + 0x100), "w %x c8 4" % (GRID + 4), "w %x a0 4" % (GRID + 8),
                 "w %x fa0 4" % (GRID + 12), "w %x %x 4" % (COUNT, 5 if "F" in flags else 0), "w %x 5 4" % BUDGET]
        if "G" in flags:
            lines.append("w %x %x 1" % (GRID + 0x100 + (cell >> 3), 0x80 >> (cell & 7)))
        if "P" in flags:
            lines.append("w %x %x 1" % (P55C_DATA + (cell >> 3), 0x80 >> (cell & 7)))
        lines += ["this %x" % NODE, "arg %x" % cx, "arg %x" % cy, "arg %x" % GRID, "arg %x" % COUNT, "arg %x" % BUDGET,
                  "read %x 4" % COUNT, "read %x 1" % (GRID + 0x100 + (cell >> 3)), "read %x 1" % (P55C_DATA + (cell >> 3)),
                  "end"]
        spec += lines
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    out = subprocess.run(["powershell", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", "9", "EmuMap.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"ret": None, "draws": 0, "reads": []}
        elif cur and l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif cur and l.startswith("returned"):
            res[cur]["ret"] = int(l.split("EAX=")[1].split()[0], 16) & 0xFF if "true" in l else "FAIL"
        elif cur and l.startswith("read "):
            res[cur]["reads"].append([int(v) for v in l.split("=")[1].split()])
    return res, out


if __name__ == "__main__":
    res, out = run(CASES)
    for name, tokens, (x, y), flags in CASES:
        r = res.get(name)
        if not r or r["ret"] in (None, "FAIL") or len(r["reads"]) < 3:
            print(name, "NO RESULT")
            continue
        cell = y * 200 + x
        count = int.from_bytes(bytes(r["reads"][0]), "little")
        bit = int(bool(r["reads"][1][0] & (0x80 >> (cell & 7))))
        pbit = int(bool(r["reads"][2][0] & (0x80 >> (cell & 7))))
        print(name, ",".join(tokens), x, y, flags or "-", r["ret"], count, bit, pbit, r["draws"])
    if "-v" in sys.argv:
        print(out)
