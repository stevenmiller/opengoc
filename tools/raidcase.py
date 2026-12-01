# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the raid's act: phase 3 of Order_raid_step 0x4D2250 with the timer run down, on the real save
"Week 25.011" (crates/sim/tests/run22_raid_golden.rs; EmuSteps.java loads the save once and puts the memory back
before every case).

    python -I tools/raidcase.py gen > crates/sim/tests/run22_raid/cases.txt
    python -I tools/raidcase.py spec crates/sim/tests/run22_raid/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 14 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/raidcase.py golden emu.txt > crates/sim/tests/run22_raid/golden.txt

Case line: NAME me=<id> gang=<id> seed=<hex> pos=x,y skill=S ctrl=<id> [boss=<id>] [setctrl=1] [hctrl=h]
  [car=<id> load=L [cap=C]] [stock=a:b:c] [rec=l:s:c] [type=T] [ill=cap:f0:f1:f2:f3:f4] [hq=a:b:c]
  [st=a:b:c/a:b:c] [b6a=hex] [anchor=x,y] [profit=P] [rt=T]
(ids hex). The gangster gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54: type
0x15, phase 3 (flag word 0xC00), timer 0, target (x, y, 0x30, 0x30). ctrl = the tile's controller (setctrl=1: written
to tile +0x2C), hctrl = its hostility to our gang before, car = written to the gangster's +0x154 with load +0x4E
(cap: its template byte 3), stock = the tile's +0x64/+0x66/+0x68, rec = the legal record's +0x4E/+0x4F/+0x50 of the
record rt (decimal; type = a new +0x44 for the tile, hex), ill = illegal record 10 +0x4F and +0x50..+0x54, hq = the HQ tile's
+0x68/+0x6A/+0x6C, st = the gang's stores (list +0x23C) +0x64/+0x66/+0x68, b6a = the gangster's block +0x6A,
profit = the tile's (or anchor's) i16 +0x58.
Golden: the emulator's "case" line and its "pre/read <expr> = bytes" lines.
"""
import random
import sys

ORDER = 0x30000000
# (gang id, HQ, stores) of Week 25.011 (discover in run22_raid_golden.rs)
GANG = {0x12AE: ((157, 37), [(181, 81), (191, 76)]), 0x12AF: ((77, 92), []), 0x12B0: ((127, 147), [])}
CARS = [0x1E3A, 0x1E2B, 0x1E2C]
# the gangsters' positions (+4, +6)
ME_POS = {0x1316: (77, 77), 0x19D1: (77, 92)}
# business types (+0x44) of the goods tiles
TYPES = {(88, 81): 52, (88, 82): 65, (81, 73): 52, (86, 83): 57, (91, 81): 11, (76, 86): 128, (81, 72): 150}


def gen():
    rng = random.Random(0x4D2250)
    L = []

    def seed():
        return "%x" % rng.randrange(1 << 31)

    def stk():
        return "%d:%d:%d" % tuple(rng.choice([0, 0, 50, 100, 101, rng.randrange(0, 3000)]) for _ in range(3))

    # 1. class 0x0F controllers, no car (gang 0 gangster on his own block / gang 1 gangster far away)
    L.append("r0 me=1316 gang=12ae seed=%s pos=76,76 skill=40 ctrl=1d6 hctrl=20" % seed())
    L.append("r1 me=19d1 gang=12af seed=%s pos=88,81 skill=200 ctrl=107 hctrl=250" % seed())
    L.append("r2 me=19d1 gang=12af seed=%s pos=77,86 skill=0 ctrl=197 hctrl=3 b6a=ff00ff00" % seed())
    # 2. class 0x1C controller (0x1419 of gang 0): his gang boss 0x12AE gets 0x6DF6E0
    L.append("r3 me=19d1 gang=12af seed=%s pos=78,77 skill=90 ctrl=1419 boss=12ae hctrl=100" % seed())
    L.append("r4 me=19d1 gang=12af seed=%s pos=78,77 skill=90 ctrl=1419 boss=12ae hctrl=250 b6a=1010101" % seed())
    # 3. class 0x1E: a gang boss written as the controller
    L.append("r5 me=19d1 gang=12af seed=%s pos=86,87 skill=120 ctrl=12b0 setctrl=1 hctrl=10" % seed())
    L.append("r6 me=1316 gang=12ae seed=%s pos=78,78 skill=120 ctrl=12af setctrl=1 hctrl=250" % seed())
    # 4. goods: gang 0 (two stores), gang 1 (no stores; HQ only when record 10 is made to take goods)
    for i in range(10):
        me, gang = rng.choice([(0x1316, 0x12AE), (0x1316, 0x12AE), (0x19D1, 0x12AF)])
        x, y, c = rng.choice([(88, 81, 0x107), (88, 82, 0x106), (81, 73, 0x185), (86, 83, 0x103), (91, 81, 0xC5)])
        car = rng.choice(CARS)
        cap = rng.choice(["", "", " cap=%d" % rng.choice([5, 20, 60, 200])])
        load = rng.choice([0, 0, 1, 2, rng.randrange(0, 40)])
        rec = "%d:%d:%d" % tuple(rng.choice([0, 1, 1]) for _ in range(3))
        extra = ""
        if gang == 0x12AF or rng.random() < 0.4:
            extra += " ill=%d:%d:%d:%d:%d:%d" % (rng.choice([3, 10, 40]), rng.choice([0, 1]), rng.choice([0, 1]), rng.choice([0, 1]), 0,
                                               rng.choice([1, 1, 0]))
            extra += " hq=%s" % stk()
        if gang == 0x12AE and rng.random() < 0.6:
            extra += " st=%s/%s" % (rng.choice(["29600:400:0", "31000:500:3500", stk()]), rng.choice(["15400:800:0", stk()]))
        if rng.random() < 0.3:
            extra += " profit=%d" % rng.choice([-1000, -399, 399, 400, 20000, rng.randrange(-500, 3000)])
        L.append("g%d me=%x gang=%x seed=%s pos=%d,%d skill=%d ctrl=%x hctrl=%d car=%x load=%d%s stock=%s rec=%s rt=%d%s" % (
            i, me, gang, seed(), x, y, rng.randrange(256), c, rng.randrange(256), car, load, cap, stk(), rec, TYPES[(x, y)], extra))
    # 5. a linked part (76,86) of the business at (76,87): take, controller and profit from the anchor
    L.append("p0 me=19d1 gang=12af seed=%s pos=76,86 skill=77 ctrl=196 hctrl=50 anchor=76,87" % seed())
    L.append("p1 me=1316 gang=12ae seed=%s pos=76,86 skill=77 ctrl=196 hctrl=50 anchor=76,87 car=1e3a load=0 cap=30 stock=500:500:500 st=0:0:0/100:100:100" % seed())
    # 6. kind 9 (71,87); business type 0x96 (no take)
    L.append("k0 me=19d1 gang=12af seed=%s pos=71,87 skill=150 ctrl=71d hctrl=0" % seed())
    L.append("t0 me=1316 gang=12ae seed=%s pos=81,72 skill=150 ctrl=184 hctrl=0 type=96 car=1e2b load=0 cap=9 rec=1:1:1 rt=150 stock=900:900:900" % seed())
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def block_expr(x, y, bw=40):
    return "g*+%x*" % (4 * ((y // 5) * bw + x // 5))


def spec(path, bw=40):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        x, y = (int(v) for v in kv["pos"].split(","))
        gang = int(kv["gang"], 16)
        hq, stores = GANG[gang]
        out += ["case " + name, "let me @%s" % kv["me"], "let o #%x" % ORDER, "pre 568670 $o",
                "w $o+10 15 1", "w $o+c c00 2", "w $o+8 0 2", "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1",
                "w $o+19 30 1", "w $me+54 $o 4", "w $me+af %x 1" % int(kv["skill"]),
                "tile t %d %d" % (x, y), "tile h %d %d" % hq, "let ctrl @%s" % kv["ctrl"], "let chief g+29c*+48"]
        reads = ["$o+20 4", "$o+c 2", "$me+134 4", "$t+38 4", "$t+64 6", "$ctrl+18 4", "$chief+18 4", "$h+68 6"]
        if "anchor" in kv:
            ax, ay = (int(v) for v in kv["anchor"].split(","))
            out.append("tile a %d %d" % (ax, ay))
            reads.append("$a+38 4")
        tv = "$a" if "anchor" in kv else "$t"
        if kv.get("setctrl") == "1":
            out.append("w $t+2c $ctrl 4")
        if "boss" in kv:
            out.append("let boss @%s" % kv["boss"])
            reads.append("$boss+18 4")
        if "hctrl" in kv:
            gi = list(GANG).index(gang) if gang in GANG else 3
            out.append("w $ctrl+%x %x 1" % (0x18 + gi, int(kv["hctrl"])))
        if "type" in kv:
            out.append("w $t+44 %s 1" % kv["type"])
        if "profit" in kv:
            out.append("w %s+58 %x 2" % (tv, int(kv["profit"]) & 0xFFFF))
        if "car" in kv:
            out += ["let car @%s" % kv["car"], "w $me+154 $car 4", "w $car+4e %x 1" % int(kv["load"])]
            if "cap" in kv:
                out.append("w $car+120*+3 %x 1" % int(kv["cap"]))
            reads += ["$car+4e 1"]
        if "stock" in kv:
            for i, v in enumerate(kv["stock"].split(":")):
                out.append("w $t+%x %x 2" % (0x64 + 2 * i, int(v)))
        if "rec" in kv:
            for i, v in enumerate(kv["rec"].split(":")):
                out.append("w g+9e0*+%x %x 1" % (int(kv["rt"]) * 0x84 + 0x4E + i, int(v)))
        if "ill" in kv:
            v = [int(a) for a in kv["ill"].split(":")]
            base = 0xA2C + 10 * 0x84
            out.append("w g+%x %x 1" % (base + 0x4F, v[0]))
            for i in range(5):
                out.append("w g+%x %x 1" % (base + 0x50 + i, v[1 + i]))
        if "hq" in kv:
            for i, v in enumerate(kv["hq"].split(":")):
                out.append("w $h+%x %x 2" % (0x68 + 2 * i, int(v)))
        for n, (sx, sy) in enumerate(stores):
            out.append("tile s%d %d %d" % (n, sx, sy))
            reads.append("$s%d+64 6" % n)
        if "st" in kv:
            for n, s in enumerate(kv["st"].split("/")):
                for i, v in enumerate(s.split(":")):
                    out.append("w $s%d+%x %x 2" % (n, 0x64 + 2 * i, int(v)))
        mx, my = ME_POS[int(kv["me"], 16)]
        out += ["let bo %s" % block_expr(x, y, bw), "let bm %s" % block_expr(mx, my, bw)]
        reads += ["$bo+68 1", "$bm+68 1"]
        if "b6a" in kv:
            out.append("w $bm+6a %s 4" % kv["b6a"])
        out.append("seed %s" % kv["seed"])
        out += ["func 4d2250", "this $me"]
        for r in reads:
            out.append("readpre " + r)
            out.append("read " + r)
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ")):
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
