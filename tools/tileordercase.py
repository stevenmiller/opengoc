# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 AA: emulator cases on the real save "Week 25.011" (crates/sim/tests/run34_tileorder.rs).

- subs: every map tile's save slot +0xC (Tile_write 0x61F690 + the class part) right after the load, the sub-object
  records it writes (the tile list +0x20 head first): the original's in-memory order is the reverse of the file's.
- puff: Tile_impact_puff 0x6201F0 on tile (27, 25) with the target sub-position (0x30, 0x40), the object it appends
  to list +0x164 written by its save slot 0x43E1D0; tick_a<a>_n<n>: animation a, n x Effect07_tick 0x43E230.
- p1 / p2 / p3: a kind-1 projectile (Type7219_ctor 0x7219F0, flag +0x2C = 1, duration = progress = 10) on its last
  step over (27, 27) / (11, 26) (p2: first slot +0xD0(1, 0) of (11, 26)); Projectile_tick 0x721DD0 with seed
  0x1A2B3C4D: the code-3 hit (0x722212: slot +0xD0(3, owner), Block_refresh_damage_looks 0x5560B0); every tile
  record of the 3 x 3 blocks around.

The commands wr / wtiles / t07 / "func 0" are in a private EmuMarker.java copy (run 34 AA; see the hand-over).

    python -I tools/tileordercase.py spec > aa1.spec
    powershell -File tools\emustream.ps1 -Proj 9 -Out aa1.txt -ScriptDir <copy> re\original "re\extract\state\Saved Games_Week 25.011.bin" aa1.spec
    python -I tools/tileordercase.py golden aa1.txt > crates/sim/tests/run34_tileorder/golden.txt
"""
import sys

PROJ = [("p1", 27, 27, None), ("p2", 11, 26, ["tile b 11 26", "pre $b*+d0* $b 1 0"]), ("p3", 11, 26, None),
        ("p4", 26, 26, None), ("p5", 31, 27, None), ("p6", 33, 32, None)]


def fnv(s):
    h = 0xCBF29CE484222325
    for b in s.encode():
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def spec():
    L = ["limit 900", "case subs", "func 0", "wtiles 0 0 199 159 subs", "end"]
    setup = ["tile t 27 25", "let p #30000100", "fill $p 0000000030400000"]
    L += ["case puff"] + setup + ["seed 1a2b3c4d", "func 6201f0", "this $t", "arg $p", "t07", "wr p07 43e1d0 g+164**", "end"]
    for a in range(3):
        for n in range(1, 13):
            L += ["case tick_a%d_n%d" % (a, n)] + setup + ["pre 6201f0 $t $p", "w g+164**+11 %x 1" % a]
            L += ["pre 43e230 g+164**"] * (n - 1)
            L += ["func 43e230", "this g+164**", "wr o 43e1d0 g+164**", "end"]
    # b1: the bomb of p2 alone (slot +0xD0(1, 0) of (11, 26)), seed 0x1A2B3C4D
    L += ["case b1", "tile b 11 26", "seed 1a2b3c4d", "func $b*+d0*", "this $b", "arg 1", "arg 0", "wtiles 5 20 19 34", "end"]
    for name, x, y, pre in PROJ:
        L += ["case " + name, "let o #30000000", "pre 7219f0 $o"] + (pre or [])
        L += ["w $o+18 1 1", "w $o+4 %x 2" % x, "w $o+6 %x 2" % y, "w $o+8 30 1", "w $o+9 30 1", "w $o+c b 2",
              "w $o+e 0 1", "w $o+f 0 1", "w $o+10 0 1", "w $o+11 0 1", "w $o+1a 0 2", "w $o+1c 0 2",
              "w $o+20 a 4", "w $o+24 a 4", "w $o+28 0 4", "w $o+2c 1 1", "seed 1a2b3c4d", "func 721dd0", "this $o",
              "read g+16d8 1", "wtiles %d %d %d %d" % (x // 5 * 5 - 5, y // 5 * 5 - 5, x // 5 * 5 + 9, y // 5 * 5 + 9), "end"]
    return "\n".join(L)


def golden(path):
    out = []
    ws, case, tick = [], None, None
    for line in open(path, encoding="utf-8", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            case = p[1]
            kv = dict(x.split("=", 1) for x in p[2:] if "=" in x)
            if case.startswith("tick_"):
                tick = case[5:].replace("_n", " ").lstrip("a")
            elif case != "subs":
                out.append("case %s %s %s" % (case, kv["draws"], kv["seed"]))
        elif p[0] == "ws":
            ws.append(line.strip())
        elif p[0] == "wr" and case == "puff":
            out.append("puff %s" % p[3])
        elif p[0] == "wr" and case.startswith("tick_"):
            out.append("tick %s %s" % (tick, p[3]))
        elif p[0] == "wt":
            out.append("wt %s %s %s %016x" % (case, p[1], p[2], fnv(p[3])))
        elif p[0] in ("error", "unknown") or "TIMEOUT" in line or (p[0] in ("pre-call", "wcall") and "failed" in line):
            out.append("# " + line.strip())
    multi = [l for l in ws if int(l.split()[3]) >= 2]
    head = ["subs %d %d %016x" % (len(ws), len(multi), fnv("\n".join(ws)))] + multi[:40]
    return "\n".join(["# run 34 AA, tools/tileordercase.py golden (emulator, Week 25.011)"] + head + out)


if __name__ == "__main__":
    print(spec() if sys.argv[1] == "spec" else golden(sys.argv[2]))
