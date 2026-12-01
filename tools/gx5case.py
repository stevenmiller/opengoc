# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 I: emulator cases after a GX5 build on the real save "Week 25.011" (crates/sim/tests/run35_gx5.rs).

GX5 (docs/BUGS.md): Building_construct 0x556110 gives the 9 inner tiles of a big kind-3 building the position bytes
+4 / +5 = (x0 + click x % 5, x0 + click y % 5). Two ways to get there:
- the poke of run 34 AC (tools/tilelookupcase.py): the 9 inner tiles of block (5, 6) (anchor (28, 31), hood 0x1CCE,
  owner gang 0x12AE; 10 people on the anchor's list, 2 on the centre's) get (27, 27) = a click on the block centre;
  (27, 27) is the kind-1 centre of the house block (5, 5);
- the real build "d8b" of run 17 / 18 (crates/sim/tests/run18_build_cases/spec_ctrl.txt): gangster 0x1316 builds
  docks (type 0x8B) at (17, 42) = block 323 (3, 8) through Gangster_report_orders 0x4CD2E0; the inner tiles get
  (17, 17), the kind-1 centre of block (3, 3).

Cases (scratch memory at 0x30000000):
- anch / gx5_anch: Tile_anchor 0x5C4610 ("pre", no draws) on the inner tiles of block (5, 6) and (27, 27), the kind-6
  blocks (38, 9) / (35, 11), the kind-7 blocks (27, 19) / (1, 6), the kind-8 blocks (36, 5) / (5, 7) / (33, 15);
  gx5_ also pokes other bytes into some kind-6 / 7 / 8 tiles (KPOKE: the door searches 0x5C4950 / 0x5C4700 /
  0x5C4A60 start from the tile's +4 / +5). Lines "pre #30000000 = <x 4 bytes> <y 4 bytes>": input, then result.
- bw / gx5_bw: Block_tiles_week 0x557A40 on block (5, 6) (its Tile_anchor test on each tile's own +4 / +5, the
  weekly +0x18: 0x6272B0 for the anchor, Tile_week_generic 0x527640 for the linked parts that pass); tlist after,
  wtiles of the 3 x 3 blocks around (5, 6) and (5, 5), the hood's attitude bytes, the gang's cash.
- rm / gx5_rm: as bw with flag 0x80 (shut down) on the anchor (+0x38 bit 10): the removal 0x557AF0.
- door / gx5_door: Building_street_door 0x6071E0 on the centre (27, 32) of block (5, 6) (one tile west = a part,
  Tile_anchor, the door search); door6c / door6: on the centre (192, 47) of the kind-6 block (38, 9), door6 with the
  bytes of (191, 47) poked to (176, 57) (a tile of the kind-6 block (35, 11)).
- build: the d8b build ("pre"), then Tile_anchor on block 323's inner tiles and (17, 17), Building_street_door on
  the centre (17, 42), Block_tiles_week on block 323; "readpre #9008e4 4" (the seed) after each step.

    python -I tools/gx5case.py spec <case> > c.spec          # one case per JVM
    powershell -File tools\emustream.ps1 -Proj 20 -Out c.txt -ScriptDir <frozen copy> re\original "re\extract\state\Saved Games_Week 25.011.bin" c.spec
    python -I tools/gx5case.py golden c1.txt [c2.txt ...] > crates/sim/tests/run35_gx5/golden.txt

The frozen copy is `git archive HEAD tools/ghidra_scripts` with re/notes/run34_tileorder_emumarker.patch applied.
"""
import sys

KIND3 = [(x, y) for y in (31, 32, 33) for x in (26, 27, 28)] + [(27, 27)]
KIND6 = [(x, y) for y in (46, 47, 48) for x in (191, 192, 193)] + [(x, y) for y in (56, 57, 58) for x in (176, 177, 178)]
KIND7 = [(x, y) for y in (96, 97, 98) for x in (136, 137, 138)] + [(6, 32), (7, 32), (8, 32)]
KIND8 = [(x, y) for y in (26, 27, 28) for x in (181, 182, 183)] + [(x, y) for y in (36, 37, 38) for x in (26, 27, 28)] + \
    [(166, 76), (166, 77), (166, 78)]
PROBES = KIND3 + KIND6 + KIND7 + KIND8
# (tile x, y) -> new bytes +4 / +5 (gx5_anch)
KPOKE = [((191, 46), (177, 57)), ((193, 48), (101, 101)), ((136, 96), (7, 32)), ((138, 98), (137, 97)),
         ((181, 26), (27, 37)), ((182, 27), (166, 77)), ((183, 28), (51, 106))]
BUILD = [(x, y) for y in (41, 42, 43) for x in (16, 17, 18)] + [(17, 17)]
S = 0x30000000


def gx5(bx=5, by=6):
    """The 9 inner tiles of block (bx, by) get the bytes (x0 + 2, x0 + 2), x0 = 5 bx (GX5, click on the centre)."""
    L = []
    v = bx * 5 + 2
    for i in range(9):
        x, y = bx * 5 + 1 + i % 3, by * 5 + 1 + i // 3
        L += ["tile i%d %d %d" % (i, x, y), "w $i%d+4 %x 1" % (i, v), "w $i%d+5 %x 1" % (i, v)]
    return L


def poke(x, y, nx, ny, n):
    return ["tile p%d %d %d" % (n, x, y), "w $p%d+4 %x 1" % (n, nx), "w $p%d+5 %x 1" % (n, ny)]


def anchors(ps):
    L = []
    for x, y in ps:
        L += ["w #%x %x 4" % (S, x), "w #%x %x 4" % (S + 4, y), "readpre #%x 8" % S,
              "pre 5c4610 0 #%x #%x" % (S, S + 4), "readpre #%x 8" % S]
    return L


def door(x, y, at=S + 0x10):
    return ["w #%x %x 4" % (at, (y << 16) | x), "w #%x 3030 2" % (at + 4)]


D8B = """let me @1316
let o @1462+54*
let blk g*+50c*
w $me+54 $o 4
w $o+10 9 1
w $o+c 820 4
w $o+14 11 2
w $o+16 2a 2
w $o+20 3e8 4
w $o+48 3 1
w $o+49 8b 1
w $o+4a 002a0011 4
w $o+4e 5566 2
let tl g+48*
let pv $tl+8*
w $pv+4 0 4
w g+48 $pv 4
w g+50 3 4
seed a6395cc1
pre 4cd2e0 $me $o+4""".split("\n")


def spec(only=()):
    L = ["limit 900"]
    for name, p in (("anch", False), ("gx5_anch", True)):
        L += ["case " + name] + (gx5() if p else [])
        if p:
            for n, ((x, y), (nx, ny)) in enumerate(KPOKE):
                L += poke(x, y, nx, ny, n)
        L += ["seed 1a2b3c4d"] + anchors(PROBES) + ["func 0", "end"]
    for name, p, rm in (("bw", False, False), ("gx5_bw", True, False), ("rm", False, True), ("gx5_rm", True, True)):
        L += ["case " + name] + (gx5() if p else []) + ["tile a 28 31"] + (["wm $a+38 ffffffff 400"] if rm else [])
        L += ["seed 1a2b3c4d", "readpre @1cce+18 8", "readpre @12ae+514 4", "pre 557a40 g*+3d4*", "readpre #9008e4 4",
              "tlist 20 25 34 39 after", "readpre @1cce+18 8", "readpre @12ae+514 4", "func 0",
              "wtiles 20 20 34 39", "end"]
    # rm1 / rm2: the removal 0x557AF0 alone (ECX = block (5, 6)) on the GX5 part (26, 31), then (rm2) on the anchor
    for name, steps in (("gx5_rm1", 1), ("gx5_rm2", 2)):
        L += ["case " + name] + gx5() + ["tile a 28 31", "tile p 26 31", "wm $a+38 ffffffff 400", "seed 1a2b3c4d",
                                         "readpre $a+28 16", "pre 557af0 g*+3d4* $p", "readpre #9008e4 4", "readpre $a+28 16"]
        if steps == 2:
            L += ["pre 557af0 g*+3d4* $a", "readpre #9008e4 4", "readpre $a+28 16"]
        L += ["func 0", "wtiles 20 20 34 39", "end"]
    for name, p, (x, y), kp in (("door", False, (27, 32), None), ("gx5_door", True, (27, 32), None),
                                ("door6c", False, (192, 47), None), ("door6", False, (192, 47), ((191, 47), (176, 57)))):
        L += ["case " + name] + (gx5() if p else []) + (poke(*kp[0], *kp[1], 9) if kp else [])
        L += door(x, y, S) + ["seed 1a2b3c4d", "func 6071e0", "this #%x" % S, "read #%x 6" % S, "end"]
    L += ["case build"] + D8B + ["readpre #9008e4 4"] + anchors(BUILD) + door(17, 42, S + 0x10) + \
        ["pre 6071e0 #%x" % (S + 0x10), "readpre #%x 6" % (S + 0x10), "readpre #9008e4 4", "pre 557a40 g*+50c*",
         "readpre #9008e4 4", "tlist 10 35 24 49 after", "func 0", "wtiles 10 35 24 49", "wtiles 10 10 24 24", "end"]
    if only:
        keep, on = ["limit 900"], False
        for l in L[1:]:
            if l.startswith("case "):
                on = l.split()[1] in only
            if on:
                keep.append(l)
        L = keep
    return "\n".join(L)


def fnv(s):
    h = 0xCBF29CE484222325
    for b in s.encode():
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def golden(*paths):
    out = []
    for path in paths:
        lines = open(path, encoding="utf-8", errors="replace").read().split("\n")
        case, buf = None, []
        for line in lines:
            p = line.split()
            if not p:
                continue
            if p[0] == "case" and len(p) > 2:
                kv = dict(x.split("=", 1) for x in p[2:] if "=" in x)
                name = p[1]
                if kv.get("ok") != "true" or any(l.startswith("# ") for l in buf):
                    out.append("# case %s failed (%s)" % (name, " ".join(p[2:5])))
                else:
                    out.append("case %s %s %s" % (name, kv.get("draws"), kv.get("seed")))
                    out += [l.replace("@CASE@", name) for l in buf]
                case, buf = name, []
                continue
            if p[0] == "pre" and p[1] != "#30000000":
                buf.append("pre @CASE@ %s %s" % (p[1], " ".join(p[3:])))
            elif p[0] == "pre":
                buf.append("pre @CASE@ %s %s" % (p[1], " ".join(p[3:])))
            elif p[0] == "tl":
                buf.append("tl @CASE@ " + " ".join(p[1:]))
            elif p[0] == "read" and case is not None:
                out.append("read %s %s %s" % (case, p[1], " ".join(p[3:])))
            elif p[0] == "wt" and case is not None:
                out.append("wt %s %s %s %016x" % (case, p[1], p[2], fnv(p[3])))
            elif p[0] in ("error", "unknown") or "TIMEOUT" in line or (p[0] in ("pre-call", "wcall") and "failed" in line):
                buf.append("# " + line.strip())
    return "\n".join(["# run 35 I, tools/gx5case.py golden (emulator, Week 25.011, one JVM per case)"] + out)


if __name__ == "__main__":
    print(spec(sys.argv[2:]) if sys.argv[1] == "spec" else golden(*sys.argv[2:]))
