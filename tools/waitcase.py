# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for Gangster_wait_order 0x4DC130 on the real save "Week 25.011"
(crates/sim/tests/run23_wait_golden.rs; EmuSteps.java loads the save once and puts the memory back before every case).

    python -I tools/waitcase.py gen > crates/sim/tests/run23_wait/cases.txt
    python -I tools/waitcase.py spec crates/sim/tests/run23_wait/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 10 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/waitcase.py golden emu.txt > crates/sim/tests/run23_wait/golden.txt

Case line: NAME me=<id> seed=<hex> [ty=<hex> flags=<hex>] [goal=<6|10>:<phase> car=<id>] [f84=<hex>] [life=<n>]
  [squad=<id,...>] [step=<hex> [pos=x,y] [tgt=<id>] [mpos=x,y] [grid=WxH:x.y/..]]
(ids hex). ty: a current order +0x54 (ctor 0x568670 at 0x30000000) of that type and flag word, place (80, 80, 0x30,
0x30); without ty he has no order. goal: a fabricated goal list of that order: a vehicle goal (kind 10, the phase,
+8 the car) at 0x30002000, alone (10) or as the only goal of a kind-6 tail's sub list (6: tail at 0x30002100, its
list +0xC at 0x30002200). f84 / life: his +0x84 / the life bits 27..29 of +0x24. squad: hoods appended to his
list +0x114 (List_append_unique 0x435ED0). step (run 24): instead of 0x4DC130 the order step function at that address runs
(Rust: order_steps::step), each case reaching one call site of 0x4DC130 (phase 1, flag bit 8): pos = the order's
place (x, y, 0x30, 0x30; default 80, 80), tgt = its target +0x1C, mpos = his own position +4 / +6 (sub 0x30),
grid = the order's area grid +0x28 (BitGrid {data, w, h, byte count} at GRID; BitGrid_count 0x404DD1 reads +0xC). Golden: the "case" line, his new order's type / flags / place, the
queue +0x88, the order id and message id counters, his goals and the squad's.
"""
import random
import sys

ORDER = 0x30000000
ITEM = 0x30001000
GOAL = 0x30002000
TAIL = 0x30002100
LIST = 0x30002200
GOAL_VT = 0x77FC0C
GRID = 0x30004000


def gen():
    rng = random.Random(0x4DC130)
    L = []

    def add(name, rest):
        L.append("%s me=%s seed=%x %s" % (name, rest[0], rng.randrange(1 << 31), rest[1]))

    add("n0", ("1316", ""))
    add("n1", ("1316", "ty=7 flags=420"))
    add("n2", ("1316", "ty=7 flags=400"))
    add("n3", ("1316", "ty=14 flags=1820"))
    add("n4", ("1316", "ty=14 flags=1420"))
    add("n5", ("1316", "ty=19 flags=c24"))
    add("n6", ("1316", "ty=19 flags=1024"))
    add("n7", ("1316", "ty=19 flags=820"))
    add("n8", ("1316", "ty=1 flags=820"))
    add("n9", ("1316", "ty=1f flags=420"))
    add("e0", ("1316", "ty=1e flags=0"))
    add("e1", ("1316", "ty=7 flags=420 f84=200180"))
    add("e2", ("1316", "ty=7 flags=420 life=1"))
    add("e3", ("1316", "ty=7 flags=420 f84=20010f"))
    add("s0", ("1316", "ty=2 flags=420 squad=15e6"))
    add("s1", ("19d1", "ty=9 flags=820 squad=16ce,14d2"))
    add("s2", ("12b3", "ty=f flags=20 squad=1a7c"))
    add("l0", ("1864", "ty=1b flags=820"))
    add("l1", ("12b2", "ty=15 flags=c24"))
    add("c0", ("1316", "ty=0 flags=0 goal=10:2 car=829"))
    add("c1", ("1316", "ty=0 flags=0 goal=10:1 car=829"))
    add("c2", ("1316", "ty=0 flags=0 goal=6:2 car=82d"))
    add("c3", ("1316", "ty=0 flags=0 goal=6:1 car=82d"))
    add("c4", ("1316", "ty=7 flags=420 goal=10:2 car=835"))
    add("c5", ("1316", "ty=7 flags=420 goal=10:1 car=835"))
    add("c6", ("19d1", "ty=7 flags=400 goal=10:3 car=821 squad=16ce,14d2"))
    add("c7", ("12b3", "ty=7 flags=400 goal=6:3 car=821 squad=1a7c"))
    add("c8", ("1864", "ty=0 flags=0 goal=10:2 car=82d"))
    # run 24: one case per call site of 0x4DC130 in the order steps switched from the stub (phase 1, bit 8 + bit 5)
    add("w_col", ("1316", "ty=7 flags=520 step=4cd730 pos=76,77"))
    add("w_ext", ("1316", "ty=12 flags=520 step=4d0b10 pos=76,77"))
    add("w_bri", ("1316", "ty=11 flags=520 step=4d0060 pos=76,77 tgt=1d7"))
    add("w_int_p", ("19d1", "ty=13 flags=520 step=4d1200 pos=78,87 tgt=199"))
    add("w_int_a", ("1316", "ty=13 flags=520 step=4d1200 pos=77,78"))
    add("w_ass_p", ("1316", "ty=18 flags=520 step=4d6060 pos=77,92 tgt=19d1 mpos=77,92"))
    add("w_ass_c", ("1316", "ty=18 flags=520 step=4d6060 pos=76,77 tgt=1d7"))
    add("w_kil_p", ("1316", "ty=1a flags=520 step=4d6e40 pos=77,92 tgt=19d1 mpos=77,92"))
    add("w_kil_c", ("1316", "ty=1a flags=520 step=4d6e40 pos=76,77 tgt=1d7"))
    add("w_pat", ("1316", "ty=e flags=520 step=4cef70 grid=40x32:15.15"))
    add("w_amb", ("1316", "ty=17 flags=520 step=4d2840 grid=40x32:15.15"))
    add("w_buy", ("1316", "ty=6 flags=520 step=4cc470 pos=76,77"))
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let me @%s" % kv["me"]]
        squad = kv["squad"].split(",") if "squad" in kv else []
        for s in squad:
            out += ["w #%x @%s 4" % (ITEM, s), "pre 435ed0 $me+114 #%x" % ITEM]
        if "ty" in kv:
            x, y = (int(v) for v in kv.get("pos", "80,80").split(","))
            out += ["let o #%x" % ORDER, "pre 568670 $o", "w $o+10 %s 1" % kv["ty"], "w $o+c %s 2" % kv["flags"],
                    "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4"]
            if "tgt" in kv:
                out.append("w $o+1c @%s 4" % kv["tgt"])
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
        else:
            out.append("w $me+54 0 4")
        if "mpos" in kv:
            mx, my = (int(v) for v in kv["mpos"].split(","))
            out += ["w $me+4 %x 2" % mx, "w $me+6 %x 2" % my, "w $me+8 30 1", "w $me+9 30 1"]
        if "goal" in kv:
            kind, phase = kv["goal"].split(":")
            out += ["let car @%s" % kv["car"], "fill #%x %s" % (GOAL, "00" * 0x28), "w #%x %x 4" % (GOAL, GOAL_VT),
                    "w #%x 0a 1" % (GOAL + 5), "w #%x $car 4" % (GOAL + 8), "w #%x %s 1" % (GOAL + 0xC, phase)]
            if kind == "10":
                out += ["w $o+58 1 2", "w $o+5c #%x 4" % GOAL, "w $o+60 #%x 4" % GOAL]
            else:
                out += ["fill #%x %s" % (TAIL, "00" * 0x28), "w #%x %x 4" % (TAIL, GOAL_VT), "w #%x 06 1" % (TAIL + 5),
                        "w #%x #%x 4" % (TAIL + 0xC, LIST), "fill #%x %s" % (LIST, "00" * 0x10),
                        "w #%x 1 2" % (LIST + 4), "w #%x #%x 4" % (LIST + 8, GOAL), "w #%x #%x 4" % (LIST + 0xC, GOAL),
                        "w $o+58 1 2", "w $o+5c #%x 4" % TAIL, "w $o+60 #%x 4" % TAIL]
        if "f84" in kv:
            out.append("w $me+84 %s 4" % kv["f84"])
        if "life" in kv:
            out.append("w $me+27 %x 1" % (int(kv["life"]) << 3))
        out += ["readpre #79d59c 2", "readpre #79b64c 4", "seed %s" % kv["seed"], "func %s" % kv.get("step", "4dc130"), "this $me"]
        reads = ["#79d59c 2", "#79b64c 4", "$me+88+c 4"]
        flags = int(kv.get("flags", "0"), 16)
        early = kv.get("ty") == "1e" or int(kv.get("f84", "0"), 16) & 0x80 or "life" in kv
        if not early:
            reads += ["$me+54*+10 1", "$me+54*+c 2", "$me+54*+14 6"]
        if not early and flags & 0x20:
            reads += ["$me+88+4*+10 1", "$me+88+4*+c 2"]
        for r in reads:
            out.append("read " + r)
        if not early:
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
