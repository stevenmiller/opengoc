# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 AC: emulator cases on the real save "Week 25.011" (crates/sim/tests/run34_tilelookup.rs).

GX5 state: the 9 inner tiles of the kind-3 big building of block (5, 6) (anchor (28, 31), parts a = 3, b = 1) get the
position bytes +4 / +5 = (27, 27), what Building_construct 0x556110 (bug GX5) writes for a click on the block's
centre (x0 + 2, x0 + 2 with x0 = 25); (27, 27) is the kind-1 centre tile of block (5, 5).

- ret46: Actor_retire 0x5A3830 on the actor 0x46 (home (138, 98), a kind-7 part whose Tile_anchor is (136, 96)):
  the home tile's slots +0xA8 / +0xAC forward to the anchor, whose Tile_set_controller(0) runs.
- ctrl / gx5_ctrl: Tile_set_controller 0x525710 on the anchor (28, 31) with the 0x1C hood 0x12B2: the block centre
  is Map_tile_at of (+4 - +4 % 5 + 2, +5 - +5 % 5 + 2) and the presence byte +0x6A + g of the block of +4 / +5.
- front / gx5_front: 0x6EC950 on the kind-2 tile (27, 7) with its front +0x56 / +0x58 = the part (26, 31):
  Tile_anchor gives the anchor's own +4 / +5, written back to +0x56 / +0x58.
- b1..b8 / gx5_b1..gx5_b8: slot +0xD0(1, 0) of a part of a kind-3 big building (BOMBS; gx5_: its block's inner
  tiles get (x0 + 2, x0 + 2)): the part forwards to its anchor +0x6C (Block_read 0x54EE90: the block's pointer
  5 a + b), not to a tile found through its +4 / +5; tiles of the 3 x 3 blocks around (and around (x0 + 2, x0 + 2)).

The commands wr / wtiles / "func 0" are in a private EmuMarker.java copy (re/notes/run34_tileorder_emumarker.patch).

    python -I tools/tilelookupcase.py spec [case ...] > c.spec      # all cases, or only the named ones
    powershell -File tools\emustream.ps1 -Proj 9 -Out c.txt -ScriptDir <copy> re\original "re\extract\state\Saved Games_Week 25.011.bin" c.spec
    python -I tools/tilelookupcase.py golden c1.txt [c2.txt ...] > crates/sim/tests/run34_tilelookup/golden.txt

Run 34 AG: run **one case per JVM** (`spec <case>`), default set-up (cinit, sprites, heads, JIT). The golden of
run 34 AC (several cases per JVM, in parts after "Java heap space") had the wrong draws for 14 of the 16 bomb cases
with people (e.g. b5 756 for 818; its draws / seeds repeat other cases') and 60-80 divisions by zero per case; one
case per JVM gives divzero=0 in every case and Rust's draws. (The tables were not missing: Game_ctor 0x650EE0 reads
crime.txt to game +0x16F8 and Business Suspicion to +0x25F8 in the emulator too.) A case the emulator did not finish
(gx5_b7 / gx5_b8: the original crashes, docs/BUGS.md GX6) is left out of the golden as a "# case ... failed" line.
"""
import sys

# kind-3 big buildings of Week 25.011: (name, block x, block y, a part tile x, y)
BOMBS = [("b1", 5, 6, 26, 32), ("b2", 8, 6, 41, 31), ("b3", 17, 13, 86, 66), ("b4", 19, 13, 96, 66),
         ("b5", 28, 13, 142, 66), ("b6", 27, 9, 136, 46), ("b7", 32, 12, 161, 61), ("b8", 32, 5, 161, 26)]


def gx5(bx=5, by=6):
    """The 9 inner tiles of block (bx, by) get the bytes (x0 + 2, x0 + 2), x0 = 5 bx (GX5, click on the centre)."""
    L = []
    v = bx * 5 + 2
    for i in range(9):
        x, y = bx * 5 + 1 + i % 3, by * 5 + 1 + i // 3
        L += ["tile i%d %d %d" % (i, x, y), "w $i%d+4 %x 1" % (i, v), "w $i%d+5 %x 1" % (i, v)]
    return L


def around(x, y):
    """wtiles of the 3 x 3 blocks around map tile (x, y)."""
    return "wtiles %d %d %d %d" % (x // 5 * 5 - 5, y // 5 * 5 - 5, x // 5 * 5 + 9, y // 5 * 5 + 9)


def fnv(s):
    h = 0xCBF29CE484222325
    for b in s.encode():
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def spec(only=()):
    L = ["limit 900"]
    L += ["case ret46", "seed 1a2b3c4d", "func 5a3830", "this @46", "wtiles 130 90 144 104", "end"]
    for name, poke in (("ctrl", False), ("gx5_ctrl", True)):
        L += ["case " + name] + (gx5() if poke else []) + ["tile a 28 31", "seed 1a2b3c4d", "func 525710", "this $a",
              "arg @12b2", "read g*+334*+6a 4", "read g*+3d4*+6a 4", "wtiles 20 25 34 39", "end"]
    # the crime.txt suspicion of illegal type 3 (record 0x30, game +0x16F8 + 0x20 r + 0xC) is set to 20 (the shipped
    # value) and the Business Suspicion entry (business 139 of the anchor (28, 31), type 3; game +0x25F8 + 15 b + t,
    # 0 in the shipped table) to 2, so +0x44 is not 0 (Rust's test sets the same entry; both tables are loaded)
    for name, poke in (("front", False), ("gx5_front", True)):
        L += ["case " + name] + (gx5() if poke else []) + ["w g+1d04 14 1", "w g+2e20 2 1", "tile k 27 7", "w $k+56 1a 2", "w $k+58 1f 2",
              "seed 1a2b3c4d", "func 6ec950", "this $k", "arg $k+56", "read $k+44 1", "read $k+56 4", "end"]
    for name, bx, by, x, y in BOMBS:
        for case, poke in ((name, False), ("gx5_" + name, True)):
            v = bx * 5 + 2
            L += ["case " + case] + (gx5(bx, by) if poke else []) + ["tile b %d %d" % (x, y), "seed 1a2b3c4d",
                  "func $b*+d0*", "this $b", "arg 1", "arg 0", around(x, y)] + ([around(v, v)] if poke else []) + ["end"]
    if only:
        keep, on = ["limit 900"], False
        for l in L[1:]:
            if l.startswith("case "):
                on = l.split()[1] in only
            if on:
                keep.append(l)
        L = keep
    return "\n".join(L)


def golden(*paths):
    out, case = [], None
    for line in (l for path in paths for l in open(path, encoding="utf-8", errors="replace")):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            case = p[1]
            kv = dict(x.split("=", 1) for x in p[2:] if "=" in x)
            if kv.get("ok") != "true":
                # the emulator stopped (e.g. "Java heap space"): the case is left out
                out.append("# case %s failed (%s)" % (case, " ".join(p[2:5])))
                case = None
                continue
            out.append("case %s %s %s" % (case, kv.get("draws"), kv.get("seed")))
        elif case is None:
            continue
        elif p[0] == "read":
            out.append("read %s %s %s" % (case, p[1], " ".join(p[3:])))
        elif p[0] == "wt":
            out.append("wt %s %s %s %016x" % (case, p[1], p[2], fnv(p[3])))
        elif p[0] in ("error", "unknown") or "TIMEOUT" in line or (p[0] in ("pre-call", "wcall") and "failed" in line):
            out.append("# " + line.strip())
    return "\n".join(["# run 34 AC, tools/tilelookupcase.py golden (emulator, Week 25.011)"] + out)


if __name__ == "__main__":
    print(spec(sys.argv[2:]) if sys.argv[1] == "spec" else golden(*sys.argv[2:]))
