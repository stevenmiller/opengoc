# SPDX-License-Identifier: GPL-3.0-or-later
"""0x609F40 Pos_street_tile_near on the centre tile of a fabricated 1 x 1 block map (EmuMap.java oracle).

    python -I tools/recruitcase.py            prints the golden lines used by sim::gang_ai_recruit tests

Block: street ring (kind 0x14), building tiles of class 0x7801B0 inside. Centre tile (2, 2) = building of type 2 (not
kind 2 -> block search). Ring tiles in search order (x outer, y inner): (1,1) (1,2) (1,3) (2,1) (2,3) (3,1) (3,2) (3,3).
A case is 8 tokens: first char '.' unowned, 'o' owner (+0x30) = gang 1, 'c' controller (+0x2C) = gang 1, 'x' owner =
gang 2; second char = building type (1 = no doors, 2 = doors on all sides). Output: name ret draws.
"""
import os
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapcase as mc  # noqa: E402

ROOT = mc.ROOT
GANGS = 0x21100000
RING = [(1, 1), (1, 2), (1, 3), (2, 1), (2, 3), (3, 1), (3, 2), (3, 3)]
CASES = [
    ("none", ".2", ".2", ".2", ".2", ".2", ".2", ".2", ".2"),
    ("first_owned", "o2", ".2", ".2", ".2", ".2", ".2", ".2", ".2"),
    ("last_owned", ".2", ".2", ".2", ".2", ".2", ".2", ".2", "o2"),
    ("ctrl_only", ".2", ".2", "c2", ".2", ".2", ".2", ".2", ".2"),
    ("other_gang", "x2", "x2", ".2", ".2", ".2", ".2", ".2", ".2"),
    ("nodoor_first", "o1", "o1", "o2", ".2", ".2", ".2", ".2", ".2"),
    ("all_nodoor", "o1", "o1", "o1", "o1", "o1", "o1", "o1", "o1"),
    ("second_ok", "x2", "c2", "o2", ".2", ".2", ".2", ".2", ".2"),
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
            elif (x, y) == (2, 2):
                row.append("#2")
            else:
                row.append("#" + tokens[RING.index((x, y))][1])
        text.append("row %d %s" % (y, " ".join(row)))
    return "\n".join(text) + "\n"


def run(cases):
    tmp = tempfile.mkdtemp(prefix="recruitcase")
    spec = []
    for c in cases:
        name, toks = c[0], c[1:]
        mp = os.path.join(tmp, name + ".txt")
        open(mp, "w").write(build(toks))
        img = bytearray(mc.image(mc.parse_map(mp)))
        gang = bytearray(0x600)
        for g in (1, 2):
            gang[g * 0x200 + 0xF8] = g
            gang[g * 0x200 + 10] = 0x1E
            struct.pack_into("<I", gang, g * 0x200 + 0x84, g)
        for (x, y), t in zip(RING, toks):
            ta = mc.TILES + (y * 5 + x) * 0x80
            if t[0] == "o":
                struct.pack_into("<I", img, ta + 0x30 - mc.GAME, GANGS + 0x200)
            elif t[0] == "c":
                struct.pack_into("<I", img, ta + 0x2C - mc.GAME, GANGS + 0x200)
            elif t[0] == "x":
                struct.pack_into("<I", img, ta + 0x30 - mc.GAME, GANGS + 0x400)
        ip = os.path.join(tmp, name + ".bin")
        open(ip, "wb").write(img)
        pa = os.path.join(tmp, name + "_a.bin")
        open(pa, "wb").write(mc.pos("2,2,0,0"))
        gp = os.path.join(tmp, name + "_g.bin")
        open(gp, "wb").write(gang)
        spec += ["case " + name, "func 609f40", "seed 3039", "load %x %s" % (mc.GAME, ip), "w 7c0024 %x 4" % mc.GAME,
                 "load %x %s" % (mc.POS_A, pa), "load %x %s" % (GANGS, gp), "this %x" % mc.POS_A, "arg 1", "end"]
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", "7", "EmuMap.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = [None, 0]
        elif cur and l.startswith("rand#"):
            res[cur][1] += 1
        elif cur and l.startswith("returned"):
            res[cur][0] = int(l.split("EAX=")[1].split()[0], 16) & 0xFF if "true" in l else "FAIL"
    return res, out


if __name__ == "__main__":
    res, out = run(CASES)
    for c in CASES:
        print(c[0], *res.get(c[0], ["NO RESULT", 0]))
    if "-v" in sys.argv:
        print(out)
