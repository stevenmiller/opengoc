# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the order steps extort 0x4D0B10, collect 0x4CD730, bribe 0x4D0060 and intimidate 0x4D1200 on
the real save "Week 25.011" (crates/sim/tests/order_steps_golden.rs; EmuSteps.java loads the save once and puts the
memory back before every case).

    python -I tools/ordstepcases.py gen > crates/sim/tests/order_steps_cases/cases.txt
    python -I tools/ordstepcases.py spec crates/sim/tests/order_steps_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 3 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/ordstepcases.py golden emu.txt > crates/sim/tests/order_steps_cases/golden.txt

Case line: NAME op=<ty> me=<id> gang=<id> seed=<hex> phase=P timer=T flags=F pos=x,y skill=S intel=I tgt=<id|0>
           money=M hf=<id>:h:f,... biz=x:y:owner:fee:arrears:till,...   (ids hex; owner 0 = none, else a gang id)
The gangster gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54 with type ty,
flag word (phase << 10) | F, timer, target position (x, y, 0x30, 0x30), counter +0x20 = money, target +0x1C.
Optional keys (phases 0 / 1, helper run8misc): grid=WxH:x.y/x.y/.. = the order's area grid +0x28 (BitGrid {data,
w, h}; data at GRID, tile cells for extort / intimidate, block cells for collect), tiles=x:y,.. = the tiles to
read (default: the order's tile, collect the 3 x 3 of its block), goals=1 = also read the first / last goal of the
order's list (+0x5C / +0x60, bytes +4..+0x1F). `gen01` writes the phase 0 / 1 cases
(crates/sim/tests/order_steps01_cases/), `genfwd` the linked-part cases (crates/sim/tests/order_steps_fwd_cases/).
Golden: the emulator's "case" line and its "read <expr> = bytes" lines (expressions named in READS below).
"""
import random
import sys

ORDER = 0x30000000
GANGP = 0x30002000
GRID = 0x30004000

# businesses near the gangsters (Week 25.011): (x, y, controller id)
BIZ0 = [(76, 76, 0x1D6), (77, 76, 0x1D5), (78, 76, 0x1D4), (76, 77, 0x1D7), (76, 78, 0x1D8), (77, 78, 0x1D9), (78, 78, 0x1D2)]
BIZ1 = [(77, 86, 0x197), (78, 86, 0x198), (76, 87, 0x196), (78, 87, 0x199), (87, 81, 0x108), (91, 81, 0xC5)]
GANGS = [0x12AE, 0x12AF, 0x12B0, 0x12B1]
# (gangster id, gang id, nearby businesses)
ME = [(0x1316, 0x12AE, BIZ0), (0x19D1, 0x12AF, BIZ1), (0x12B3, 0x12AF, BIZ1)]
TIME = {7: 166, 17: 500, 18: 166, 19: 333}


def gen():
    rng = random.Random(0x4D0B10)
    lines = []

    def att(cid):
        r = rng.random()
        if r < 0.3:
            return "%x:%d:%d" % (cid, rng.randrange(0, 40), rng.randrange(150, 256))
        if r < 0.6:
            return "%x:%d:%d" % (cid, rng.randrange(200, 256), rng.randrange(0, 40))
        return "%x:%d:%d" % (cid, rng.randrange(256), rng.randrange(256))

    k = 0
    for op in (18, 7, 17, 19):
        for i in range(14):
            me, gang, biz = ME[i % len(ME)]
            x, y, cid = rng.choice(biz)
            phase = 3
            timer = TIME[op]
            if i == 12:
                timer = rng.randrange(1, TIME[op])
            if i == 13:
                timer = 0
            if i == 11:
                phase = 2
            skill = rng.choice([rng.randrange(256), rng.randrange(20, 120)])
            intel = rng.randrange(256)
            hf = [att(cid)]
            bz = []
            owner = rng.choice([0, gang, gang, rng.choice(GANGS)])
            if op == 7:
                # the 3 x 3 tiles of the block: some pay us
                bx, by = x // 5 * 5, y // 5 * 5
                for (bxx, byy, c2) in biz:
                    if bx < bxx < bx + 4 and by < byy < by + 4:
                        o2 = rng.choice([gang, gang, 0, rng.choice(GANGS)])
                        bz.append("%d:%d:%x:%d:%d:%d" % (bxx, byy, o2, rng.randrange(0, 300), rng.randrange(0, 200), rng.choice([0, 50, rng.randrange(0, 2000)])))
                        if c2 != cid:
                            hf.append(att(c2))
            else:
                bz.append("%d:%d:%x:%d:%d:%d" % (x, y, owner, rng.randrange(0, 300), rng.randrange(0, 100), rng.choice([0, 20, rng.randrange(0, 3000)])))
            tgt = cid if op in (17, 19) else 0
            money = rng.choice([0, 100, rng.randrange(0, 5000)]) if op == 17 else 0
            lines.append("os%d op=%d me=%x gang=%x seed=%x phase=%d timer=%d flags=0 pos=%d,%d skill=%d intel=%d tgt=%x money=%d hf=%s biz=%s" % (
                k, op, me, gang, rng.randrange(1 << 31), phase, timer, x, y, skill, intel, tgt, money, ",".join(hf), ",".join(bz)))
            k += 1
    return "\n".join(lines)


def gen01():
    """Phases 0 / 1 of extort / collect / bribe / intimidate (the squads of these gangsters are empty: ready)."""
    rng = random.Random(0x4D8950)
    lines = []
    k = 0

    def biz_entry(bx, by, gang):
        own = rng.choice([0, 0, gang, rng.choice(GANGS)])
        return "%d:%d:%x:%d:%d:%d" % (bx, by, own, rng.randrange(0, 300), rng.randrange(0, 100), rng.choice([0, 20, rng.randrange(0, 3000)]))

    plan = [(18, 0, 8), (18, 1, 6), (7, 0, 4), (7, 1, 4), (17, 0, 4), (17, 1, 4), (19, 0, 6), (19, 1, 6)]
    for op, phase, n in plan:
        for i in range(n):
            me, gang, biz = ME[i % len(ME)]
            sub = rng.sample(biz, rng.randrange(1, 4))
            x, y, cid = sub[0]
            flags = rng.choice([0, 0, 0x10, 0x20, 0x100]) if phase == 1 else rng.choice([0, 0x10, 0x8])
            tgt = cid if op in (17, 19) and (op == 17 or i % 2 == 0) else 0
            extra = ""
            if op == 7:
                bx, by = x // 5 * 5, y // 5 * 5
                sub = [b for b in biz if bx < b[0] < bx + 4 and by < b[1] < by + 4]
                if phase == 0:
                    extra = " grid=40x32:%d.%d" % (x // 5, y // 5)
            elif op in (18, 19) and phase == 0 and not tgt:
                extra = " grid=200x160:" + "/".join("%d.%d" % (b[0], b[1]) for b in sub)
            bz = []
            seen = set()
            for (bx2, by2, c2) in sub:
                if (bx2, by2) not in seen:
                    seen.add((bx2, by2))
                    e = biz_entry(bx2, by2, gang)
                    if op == 7:  # collect needs our own businesses
                        e = "%d:%d:%x:%s" % (bx2, by2, rng.choice([gang, gang, 0]), e.split(":", 3)[3])
                    bz.append(e)
            tiles = ",".join("%d:%d" % t for t in sorted(seen))
            hf = ",".join("%x:%d:%d" % (c2, rng.randrange(256), rng.randrange(256)) for (_, _, c2) in sub[:2])
            lines.append("p%d op=%d me=%x gang=%x seed=%x phase=%d timer=%d flags=%d pos=%d,%d skill=%d intel=%d tgt=%x money=%d hf=%s biz=%s tiles=%s goals=%d%s" % (
                k, op, me, gang, rng.randrange(1 << 31), phase, TIME[op], flags, x, y, rng.randrange(256), rng.randrange(256),
                tgt, 100 if op == 17 else 0, hf, ",".join(bz), tiles, 1 if phase == 0 else 0, extra))
            k += 1
    return "\n".join(lines)


def genfwd():
    """Linked kind-3 parts (vtable 0x781260, every tile virtual forwards to the anchor +0x6C): extort / intimidate
    with the order on a part, collect on the part's block (crates/sim/tests/order_steps_fwd_cases/). Week 25.011:
    (76,86) and (76,88) are parts of the business at (76,87) (controller 0x196)."""
    rng = random.Random(0x781260)
    lines = []
    k = 0
    anchor = (76, 87, 0x196)
    for op, phase, n in [(18, 3, 8), (18, 0, 3), (18, 1, 3), (19, 3, 4), (7, 3, 6)]:
        for i in range(n):
            me, gang, _ = ME[1 + i % 2]
            x, y = rng.choice([(76, 86), (76, 88)])
            if op == 7:
                x, y = 77, 87
            owner = rng.choice([0, gang, rng.choice(GANGS)]) if op != 7 else rng.choice([gang, gang, 0])
            hf = "%x:%d:%d" % (anchor[2], rng.choice([rng.randrange(0, 40), rng.randrange(200, 256), rng.randrange(256)]),
                               rng.choice([rng.randrange(150, 256), rng.randrange(0, 40), rng.randrange(256)]))
            till = rng.choice([0, 20, rng.randrange(0, 3000)])
            bz = "76:87:%x:%d:%d:%d" % (owner, rng.randrange(0, 300), rng.randrange(0, 200), till)
            tgt = anchor[2] if op == 19 else 0
            extra = ""
            if op != 7:
                extra = " tiles=%d:%d,76:87" % (x, y)
                if phase == 0:
                    extra += " goals=1 grid=200x160:%d.%d" % (x, y)
            lines.append("of%d op=%d me=%x gang=%x seed=%x phase=%d timer=%d flags=%d pos=%d,%d skill=%d intel=%d tgt=%x money=0 hf=%s biz=%s%s" % (
                k, op, me, gang, rng.randrange(1 << 31), phase, TIME[op], 0, x, y,
                rng.choice([rng.randrange(256), rng.randrange(20, 120)]), rng.randrange(256), tgt, hf, bz, extra))
            k += 1
    return "\n".join(lines)


def parse(line):
    p = line.split()
    kv = dict(a.split("=", 1) for a in p[1:])
    return p[0], kv


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        me = int(kv["me"], 16)
        x, y = (int(v) for v in kv["pos"].split(","))
        out += ["case " + name, "let me @%x" % me, "let gang @%s" % kv["gang"], "let o #%x" % ORDER,
                "pre 568670 $o",
                "w $o+10 %x 1" % int(kv["op"]), "w $o+c %x 2" % ((int(kv["phase"]) << 10) | int(kv["flags"])),
                "w $o+8 %x 2" % (int(kv["timer"]) & 0xFFFF), "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1", "w $o+19 30 1",
                "w $o+20 %x 4" % int(kv["money"])]
        if kv["tgt"] != "0":
            out.append("w $o+1c @%s 4" % kv["tgt"])
        out += ["w $me+54 $o 4", "w $me+b2 %x 1" % int(kv["skill"]), "w $me+80 %x 1" % int(kv["intel"]),
                "w #%x $gang 4" % GANGP]
        for h in kv["hf"].split(","):
            cid, hh, ff = h.split(":")
            gi = GANGS.index(int(kv["gang"], 16))
            out += ["w @%s+%x %x 1" % (cid, 0x18 + gi, int(hh)), "w @%s+%x %x 1" % (cid, 0x1C + gi, int(ff))]
        # tiles: the order's tile and (collect) the 3 x 3 of its block
        tiles = [(x, y)]
        if kv["op"] == "7":
            tiles = [(x // 5 * 5 + r, y // 5 * 5 + c) for c in range(1, 4) for r in range(1, 4)]
        if "tiles" in kv:
            tiles = [tuple(int(v) for v in t.split(":")) for t in kv["tiles"].split(",")]
        if "grid" in kv:
            dims, _, cells = kv["grid"].partition(":")
            gw, gh = (int(v) for v in dims.split("x"))
            data = bytearray((gw * gh + 7) // 8)
            for c in filter(None, cells.split("/")):
                cx, cy = (int(v) for v in c.split("."))
                i = cy * gw + cx
                data[i >> 3] |= 0x80 >> (i & 7)
            out += ["fill #%x %s" % (GRID, data.hex()), "w $o+28 %x 4" % GRID, "w $o+2c %x 4" % gw, "w $o+30 %x 4" % gh]
        for n, (tx, ty) in enumerate(tiles):
            out.append("tile t%d %d %d" % (n, tx, ty))
        for b in kv["biz"].split(","):
            bx, by, own, fee, arr, till = b.split(":")
            n = tiles.index((int(bx), int(by)))
            out += ["w $t%d+30 %s 4" % (n, "@" + own if own != "0" else "0"), "w $t%d+4e %x 2" % (n, int(fee)),
                    "w $t%d+54 %x 2" % (n, int(arr)), "w $t%d+48 %x 4" % (n, int(till))]
        out.append("seed %s" % kv["seed"])
        out += ["func %x" % {7: 0x4CD730, 17: 0x4D0060, 18: 0x4D0B10, 19: 0x4D1200}[int(kv["op"])], "this $me"]
        reads = ["$o+8 2", "$o+c 2", "$o+14 6", "$o+58 2", "$me+134 4", "$gang+500 4", "$gang+514 4", "#%x 4" % GANGP]
        for n in range(len(tiles)):
            reads += ["$t%d+28 4" % n, "$t%d+2c 4" % n, "$t%d+30 4" % n, "$t%d+38 4" % n, "$t%d+40 4" % n, "$t%d+48 4" % n,
                      "$t%d+4e 2" % n, "$t%d+54 2" % n]
        for h in kv["hf"].split(","):
            reads.append("@%s+18 8" % h.split(":")[0])
        for r in reads:
            out.append("readpre " + r)
            out.append("read " + r)
        if kv.get("goals") == "1":
            out += ["read $o+5c*+4 28", "read $o+60*+4 28"]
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
    elif cmd == "gen01":
        print(gen01())
    elif cmd == "genfwd":
        print(genfwd())
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
