# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the explore order step 0x4CE760 on the real save "Week 25.011" (run 24 piece N;
crates/sim/tests/run24_explore_golden.rs; EmuSteps.java loads the save once and puts the memory back before every case).

    python -I tools/explorecase.py gen > crates/sim/tests/run24_explore/cases.txt
    python -I tools/explorecase.py spec crates/sim/tests/run24_explore/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 10 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/explorecase.py golden emu.txt > crates/sim/tests/run24_explore/golden.txt

Case line (as tools/waitcase.py `step=`, ids hex): NAME me=<id> seed=<hex> ty=<hex> flags=<hex> [pos=x,y]
  [mpos=x,y] [f84=<hex>] [timer=<n>] [grid=WxH:x.y/..] [tiles=x.y[n]/..] [squad=<id,..> [hty=<hex>]] [car=<id>]
  [rf84=<id>:<hex>]
The order (ctor 0x568670 at 0x30000000) is his current order +0x54 with place pos (default 80, 80, 0x30, 0x30); mpos
= his own position; f84 = his +0x84; timer = the order's +0x08; grid = the order's area grid +0x28; tiles = tiles
whose +0x28 byte, +0x38 word and controller's +0x84 (not with the suffix n: no controller) are read after the
call; squad = hoods appended to his list +0x114 (List_append_unique 0x435ED0), hty = the type +0x10 written into
each squad hood's current order; car = his car +0x154; rf84 = another person's +0x84 (run 24 R). Golden: the "case" line, his order's
type / flags / place / timer, his position, the queue +0x88, the counters, his goals and the tiles.
"""
import random
import sys

ORDER = 0x30000000
ITEM = 0x30001000
GRID = 0x30004000


def gen():
    rng = random.Random(0x4CE760)
    L = []

    def add(name, rest):
        L.append("%s me=1316 seed=%x ty=c %s" % (name, rng.randrange(1 << 31), rest))

    add("x_wait", "flags=520 pos=76,77")
    add("x_walk", "flags=420 pos=76,77")
    add("x_fail", "flags=420 pos=79,79 mpos=78,78 tiles=78.78")
    add("x_enter", "flags=820 pos=76,77")
    add("x_tick", "flags=c20 timer=10")
    add("x_act", "flags=c20 timer=0 mpos=76,77 f84=200103 tiles=76.77")
    add("x_big", "flags=c20 timer=0 mpos=78,77 f84=200102 tiles=78.77/77.77")
    add("x_pick", "flags=20 grid=40x32:21.20")
    add("x_pick2", "flags=20 grid=40x32:16.15/15.16")
    add("x_none", "flags=20 grid=40x32:15.15")
    add("x_done", "flags=21")
    add("x_ph4", "flags=1020")
    # run 24 R: the controller of the target is he himself (rivals check marks his +0x84), a rival hood on the
    # target, a squad (not ready / walking / entering), a car, the tile classes kind 7 / 8 / linked parts
    add("r_hq", "flags=420 pos=77,77 f84=200102 tiles=77.77")
    add("r_rival", "flags=420 pos=77,86 mpos=78,78 f84=200300 tiles=78.78/77.86")
    add("r_rival0", "flags=420 pos=77,86 f84=200100 tiles=77.86")
    add("r_sqwait", "flags=20 squad=1e43 grid=40x32:21.20")
    add("r_sqwait1", "flags=420 pos=76,77 squad=1e43")
    add("r_sqwalk", "flags=420 pos=76,77 squad=1e43 hty=4")
    add("r_sqpick", "flags=20 squad=1e43 hty=4 grid=40x32:21.20")
    add("r_sqenter", "flags=820 pos=76,77 squad=1e43 hty=4")
    add("r_car", "flags=20 car=829 grid=40x32:21.20")
    add("r_carnear", "flags=20 car=829 grid=40x32:15.15/16.15")
    add("r_k7", "flags=c20 timer=0 mpos=86,86 f84=200103 tiles=86.86")
    add("r_k8", "flags=c20 timer=0 mpos=72,72 f84=200103 tiles=72.72n/71.71n")
    add("r_p9", "flags=c20 timer=0 mpos=77,61 f84=200103 tiles=77.61n/76.62n")
    add("r_p3", "flags=c20 timer=0 mpos=86,66 f84=200103 tiles=86.66n/86.67")
    add("r_pk8", "flags=20 f84=200103 grid=40x32:14.14")
    add("r_pk8v", "flags=20 f84=200100 grid=40x32:14.14")
    add("r_pp9", "flags=20 f84=200100 grid=40x32:15.12")
    add("r_pk7", "flags=20 f84=200103 grid=40x32:17.17")
    add("r_rivalf", "flags=420 pos=77,86 mpos=78,78 f84=200300 rf84=1cd2:301 tiles=78.78/77.86")
    add("r_rivalm", "flags=420 pos=77,86 f84=200100 rf84=1cd2:301 tiles=77.86")
    # run 26 H: kind-6 tiles (3 x 3 docks; run24_explore_golden::discover_k6), with and without a controller
    add("r_k6", "flags=c20 timer=0 mpos=192,47 f84=200103 tiles=192.47n/191.46n")
    add("r_k6c", "flags=c20 timer=0 mpos=192,77 f84=200103 tiles=192.77n/191.76")
    add("r_pk6", "flags=20 f84=200103 mpos=190,45 grid=40x32:38.9")
    add("r_wk6", "flags=420 pos=192,47 mpos=188,47")
    # run 27 C: the rivals check 0x4DD1B0 at phase 1 on a dock part marks the dock anchor's controller (slot +0xA8
    # of the part asks the anchor): 0x132D on (191, 76), 0x1412 on (181, 81)
    add("r_wk6c", "flags=420 pos=192,77 f84=200103 tiles=192.77n/191.76")
    add("r_wk6d", "flags=420 pos=182,82 mpos=182,84 f84=200102 tiles=182.82n/181.81")
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 300"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let me @%s" % kv["me"]]
        squad = kv["squad"].split(",") if "squad" in kv else []
        for s in squad:
            out += ["w #%x @%s 4" % (ITEM, s), "pre 435ed0 $me+114 #%x" % ITEM]
            if "hty" in kv:
                out.append("w @%s+54*+10 %s 1" % (s, kv["hty"]))
        if "car" in kv:
            out.append("w $me+154 @%s 4" % kv["car"])
        if "rf84" in kv:
            rid, rv = kv["rf84"].split(":")
            out.append("w @%s+84 %s 4" % (rid, rv))
        x, y = (int(v) for v in kv.get("pos", "80,80").split(","))
        out += ["let o #%x" % ORDER, "pre 568670 $o", "w $o+10 %s 1" % kv["ty"], "w $o+c %s 2" % kv["flags"],
                "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4"]
        if "timer" in kv:
            out.append("w $o+8 %x 2" % int(kv["timer"]))
        if "grid" in kv:
            dims, _, cells = kv["grid"].partition(":")
            gw, gh = (int(v) for v in dims.split("x"))
            data = bytearray((gw * gh + 7) // 8)
            for c in filter(None, cells.split("/")):
                cx, cy = (int(v) for v in c.split("."))
                i = cy * gw + cx
                data[i >> 3] |= 0x80 >> (i & 7)
            out += ["fill #%x %s" % (GRID, data.hex()), "w $o+28 %x 4" % GRID, "w $o+2c %x 4" % gw, "w $o+30 %x 4" % gh,
                    "w $o+34 %x 4" % len(data)]
        if "mpos" in kv:
            mx, my = (int(v) for v in kv["mpos"].split(","))
            out += ["w $me+4 %x 2" % mx, "w $me+6 %x 2" % my, "w $me+8 30 1", "w $me+9 30 1"]
        if "f84" in kv:
            out.append("w $me+84 %s 4" % kv["f84"])
        tiles = [tuple(int(v) for v in c.rstrip("n").split(".")) for c in filter(None, kv.get("tiles", "").split("/"))]
        noctrl = [c.endswith("n") for c in filter(None, kv.get("tiles", "").split("/"))]
        for i, (tx, ty) in enumerate(tiles):
            out.append("tile t%d %d %d" % (i, tx, ty))
        out += ["readpre #79d59c 2", "readpre #79b64c 4", "seed %s" % kv["seed"], "func 4ce760", "this $me"]
        reads = ["#79d59c 2", "#79b64c 4", "$me+88+c 4", "$me+4 6", "$me+84 4"]
        flags = int(kv["flags"], 16)
        reads += ["$me+54*+10 1", "$me+54*+c 2", "$me+54*+14 6", "$me+54*+8 2"]
        if flags & 0x100:
            reads += ["$me+88+4*+10 1", "$me+88+4*+c 2"]
        for i in range(len(tiles)):
            reads += ["$t%d+28 1" % i, "$t%d+38 2" % i] + ([] if noctrl[i] else ["$t%d+2c*+84 4" % i])
        for r in reads:
            out.append("read " + r)
        out.append("goals me $me+54*+54 8")
        for s in squad:
            out.append("goals %s @%s+54*+54 8" % (s, s))
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
