# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the original vehicle router functions in the emulator on saved maps (EmuRoute.java oracle).

    python -I tools/routecase.py <cases file> [-proj N] [case name ...]  > golden

The maps are text dumps of saved games (`cargo test --release -p sim --test vehicle_route_saves -- --ignored`
writes them to re/dumps/route_maps/<stem>.txt; original data, git-ignored). Cases file, one case per line:
    NAME MAPSTEM SEED FUNC key=value ...
FUNC and keys (positions x,y,sx,sy; directions -1/0/1):
    route  0x5F2F60 Vehicle_route(queue; from, to, kind, dx, dy)      from= to= kind= dx= dy= [pre=wp;wp]
    main   0x5F4E70 Vehicle_route_main(queue; from, to, kind, dx, dy)  same keys
    slow   0x5F6880 Vehicle_route_slow(queue; from, to, &dx, &dy, f)  from= to= dx= dy= f=
    bridge 0x5F26D0 Vehicle_route_bridge(from, to, out)               from= to=
    probe  0x5F46C0 Vehicle_probe(pos, dest, dx, dy, flag)             from= to= dx= dy= f=
    stop   0x6161E0 Vehicle_find_stop(vehicle; dest, out, &flag, a4)  from= (vehicle +4) to= (dest) heading= dirs=
                    tile=x,y|none (+0x124) f158= (+0x158) a4= [pre=wp;wp] (vehicle queue +0x114)
    dest   0x618360 Vehicle_set_destination(vehicle; from, to)        from= to= heading= dirs= tile= f158= f54= (+0x54)
                    old= (+0x12C, default off the map) [pre=wp;wp]; 0x6145C0 (tile slots) stubbed, slots empty
    park   0x615730 Vehicle_park(vehicle)  from= heading= dirs= f54= f60= f158= state= old= [pre=] chk=x,y;x,y (raw reads)
pre= way-points already in the queue: kind,x,y,sx,sy,b8,b9,dx,dy separated by ';'.
Prints one line per case: NAME ret=R draws=N [pos=..] [dir=dx,dy] [wps=kind,x,y,sx,sy,b8,b9,dx,dy;...]
"""
import os
import re
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GAME, PTRS, BLOCKS, TILES, GRIDS = 0x21000000, 0x21010000, 0x21020000, 0x21100000, 0x21400000
TSTRIDE = 0x40
QUEUE, POS_A, POS_B, DIRS, NODES = 0x21008800, 0x21008820, 0x21008830, 0x21008840, 0x21008900
VT_STREET, VT_BUILDING = 0x782040, 0x7801B0
FUNCS = {"dest": 0x618360, "route": 0x5F2F60, "main": 0x5F4E70, "slow": 0x5F6880, "bridge": 0x5F26D0, "probe": 0x5F46C0, "stop": 0x6161E0, "place": 0x614E10, "goto": 0x617010, "gotoq": 0x617010, "move2": 0x6121F0, "spot": 0x60BAB0, "park": 0x615730}
VEH, TEMPLATE, FLAG = 0x21009000, 0x21009200, 0x21009210
SLOW_MARK = 0x5F7980  # node mark of 0x5F6880: a cap on runaway searches (see GR2)
SLOW_LOOP = 0x5F68A4  # outer retry loop of 0x5F6880 (endless when no path is found twice)


def parse_map(path):
    m = {"stem": os.path.splitext(os.path.basename(path))[0], "bands": [(0xFE, 0)] * 40, "btype": {}, "rows": {}, "tram": [0] * 8, "g14d8": (0, 0)}
    for line in open(path):
        p = line.split()
        if not p:
            continue
        if p[0] == "size":
            m["w"], m["h"] = int(p[1]), int(p[2])
        elif p[0] == "band":
            m["bands"][int(p[1])] = (int(p[2], 16), int(p[3]))
        elif p[0] == "btype":
            m["btype"][(int(p[1]), int(p[2]))] = int(p[3], 16)
        elif p[0] == "tram":
            m["tram"] = [int(v) for v in p[1:9]]
        elif p[0] == "g14d8":
            m["g14d8"] = (int(p[1]), int(p[2]))
        elif p[0] == "row":
            m["rows"][int(p[1])] = p[2:]
        else:
            raise ValueError(line)
    return m


def image(m):
    w, h = m["w"], m["h"]
    img = bytearray(GRIDS - GAME + 4 * 0x1000)

    def put(addr, fmt, *v):
        struct.pack_into("<" + fmt, img, addr - GAME, *v)

    put(GAME, "I", PTRS)
    put(GAME + 0x2C8, "iiii", w, h, w * 5, h * 5)
    for c, (v, s) in enumerate(m["bands"]):
        put(GAME + 0x1398 + 8 * c, "II", v, s & 0xFF)
    put(GAME + 0x14D8, "BB", *m["g14d8"])
    for i in range(4):
        put(GAME + 0x320 + 0x44 * i, "i", m["tram"][i])
        put(GAME + 0x430 + 0x44 * i, "i", m["tram"][4 + i])
    for by in range(h):
        for bx in range(w):
            bi = by * w + bx
            ba = BLOCKS + bi * 0x80
            put(PTRS + 4 * bi, "I", ba)
            put(ba + 0x64, "I", m["btype"].get((bx, by), 0))
            put(ba + 0x70, "BB", bx, by)
            for k in range(25):
                x, y = bx * 5 + k % 5, by * 5 + k // 5
                ta = TILES + (y * w * 5 + x) * TSTRIDE
                put(ba + ((x % 5) * 5 + y % 5) * 4, "I", ta)
                tok = m["rows"][y][x]
                if tok.startswith("#"):
                    put(ta, "I", VT_BUILDING)
                    put(ta + 4, "BBBB", x, y, 0xFF, 10)
                else:
                    put(ta, "I", VT_STREET)
                    put(ta + 4, "BBBB", x, y, 0xFF, 0)
                    tok, _, f2c = tok.partition(":")
                    put(ta + 0x28, "BB", {"S": 1, "R": 2, "B": 3, "X": 0}[tok[0]], int(tok[1:], 16))
                    put(ta + 0x2C, "I", int(f2c or "0", 16))
    q = os.path.join(ROOT, "re", "dumps", "route_maps", m.get("stem", "") + ".quarters")
    if m.get("stem") and os.path.exists(q):  # quarter table game +0x1220 (hex, from the spot_golden dump)
        qb = bytes.fromhex(open(q).read().strip())[:0x100]  # kinds < 0x40 (the bands start at +0x1398)
        img[0x1220:0x1220 + len(qb)] = qb
    # the four 200 x 160 bit grids of 0x5F6880 (static objects 0x8007E0 .. 0x800810: data, w, h, bytes)
    return bytes(img)


def pos(s):
    x, y, sx, sy = (int(v, 0) for v in s.split(","))
    return struct.pack("<hhbb", x, y, sx, sy)


def nodes(pre, tag=False):
    """Way-point nodes (0x18 bytes) for the queue; returns (bytes, count, head, tail). `tag` (run 51 o): node i's
    +0xC word = 0xC0DE0000 + i (else 0)."""
    wps = [[int(v) for v in w.split(",")] for w in pre.split(";")] if pre else []
    b = bytearray(0x18 * len(wps))
    for i, (k, x, y, sx, sy, b8, b9, dx, dy) in enumerate(wps):
        a = NODES + 0x18 * i
        nxt = a + 0x18 if i + 1 < len(wps) else 0
        prv = a - 0x18 if i else 0
        struct.pack_into("<BBhhbbBBbbIII", b, 0x18 * i, k, 0, x, y, sx, sy, b8 & 0xFF, b9 & 0xFF, dx, dy, (0xC0DE0000 + i) if tag else 0, nxt, prv)
    n = len(wps)
    return bytes(b), n, (NODES if n else 0), (NODES + 0x18 * (n - 1) if n else 0)


def main():
    args = sys.argv[1:]
    proj = "3"
    if "-proj" in args:
        i = args.index("-proj")
        proj = args[i + 1]
        del args[i:i + 2]
    cases_file, only = args[0], set(args[1:])
    tmp = tempfile.mkdtemp(prefix="routecase")
    spec, images, names, images_w = [], {}, [], {}
    funcs_of = {}
    for line in open(cases_file):
        p = line.split("#")[0].split()
        if not p or (only and p[0] not in only):
            continue
        name, stem, seed, func = p[:4]
        kv = dict(a.split("=", 1) for a in p[4:])
        if stem not in images:
            path = os.path.join(tmp, stem + ".bin")
            open(path, "wb").write(image(parse_map(os.path.join(ROOT, "re", "dumps", "route_maps", stem + ".txt"))))
            images[stem] = path
            images_w[stem] = parse_map(os.path.join(ROOT, "re", "dumps", "route_maps", stem + ".txt"))["w"] * 5
        names.append(name)
        funcs_of[name] = func
        spec += ["case " + name, "func %x" % FUNCS[func], "seed " + seed, "load %x %s" % (GAME, images[stem]),
                 "w 7c0024 %x 4" % GAME, "limit %x 4" % SLOW_LOOP, "limit %x 60000" % SLOW_MARK]
        for i in range(4):
            g = 0x8007E0 + 0x10 * i
            spec += ["w %x %x 4" % (g, GRIDS + 0x1000 * i), "w %x c8 4" % (g + 4), "w %x a0 4" % (g + 8),
                     "w %x fa0 4" % (g + 12)]
        pa, pb, pn = (os.path.join(tmp, name + s + ".bin") for s in ("_a", "_b", "_n"))
        open(pa, "wb").write(pos(kv["from"]))
        open(pb, "wb").write(pos(kv.get("to", kv["from"])))
        spec += ["load %x %s" % (POS_A, pa), "load %x %s" % (POS_B, pb)]
        dx, dy = int(kv.get("dx", "0")), int(kv.get("dy", "0"))
        if func in ("route", "main", "slow"):
            nb, n, head, tail = nodes(kv.get("pre", ""))
            if n:
                open(pn, "wb").write(nb)
                spec += ["load %x %s" % (NODES, pn)]
            spec += ["w %x %x 4" % (QUEUE, n), "w %x %x 4" % (QUEUE + 4, head), "w %x %x 4" % (QUEUE + 8, tail),
                     "this %x" % QUEUE, "arg %x" % POS_A, "arg %x" % POS_B]
            if func == "slow":
                spec += ["w %x %x 1" % (DIRS, dx & 0xFF), "w %x %x 1" % (DIRS + 1, dy & 0xFF), "arg %x" % DIRS,
                         "arg %x" % (DIRS + 1), "arg %x" % int(kv.get("f", "0")), "read %x 2" % DIRS]
            else:
                spec += ["arg %x" % int(kv.get("kind", "0")), "arg %x" % (dx & 0xFF), "arg %x" % (dy & 0xFF)]
            spec += ["read %x 6" % POS_B, "wps %x" % QUEUE]
        elif func == "stop":
            nb, n, head, tail = nodes(kv.get("pre", ""))
            if n:
                open(pn, "wb").write(nb)
                spec += ["load %x %s" % (NODES, pn)]
            q = VEH + 0x114
            mw = images_w[stem]
            spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                     "load %x %s" % (VEH + 4, pa), "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0"))),
                     "w %x %x 1" % (TEMPLATE, int(kv.get("dirs", "16"))), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                     "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)), "w %x 0 4" % FLAG]
            if kv.get("tile", "none") != "none":
                tx, ty = (int(v) for v in kv["tile"].split(","))
                spec += ["w %x %x 4" % (VEH + 0x124, TILES + (ty * mw + tx) * TSTRIDE)]
            spec += ["this %x" % VEH, "arg %x" % POS_B, "arg %x" % POS_A, "arg %x" % FLAG,
                     "arg %x" % int(kv.get("a4", "0")), "read %x 6" % POS_A, "read %x 1" % FLAG, "wps %x" % q]
        elif func == "dest":
            # tagc=1 (run 82 o): tagged pre= nodes and wpc= after the call (each queue node's address and +0xC), for the
            # way-point pool order of the route (vehicle_route::PoolLog)
            nb, n, head, tail = nodes(kv.get("pre", ""), kv.get("tagc") == "1")
            if n:
                open(pn, "wb").write(nb)
                spec += ["load %x %s" % (NODES, pn)]
            q = VEH + 0x114
            mw = images_w[stem]
            po = os.path.join(tmp, name + "_o.bin")
            open(po, "wb").write(pos(kv.get("old", "-1,-1,48,48")))
            spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                     "load %x %s" % (VEH + 4, pa), "load %x %s" % (VEH + 0x12C, po),
                     "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0"))),
                     "w %x %x 1" % (TEMPLATE, int(kv.get("dirs", "16"))), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                     "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)),
                     "w %x %x 4" % (VEH + 0x54, int(kv.get("f54", "0"), 0)), "stub 6145c0:0:0"]
            tx, ty = (int(v) for v in kv.get("tile", ",".join(kv["from"].split(",")[:2])).split(","))
            spec += ["w %x %x 4" % (VEH + 0x124, TILES + (ty * mw + tx) * TSTRIDE)]
            bx, by = (int(v) for v in kv["to"].split(",")[:2])
            spec += ["this %x" % VEH, "arg %x" % POS_A, "arg %x" % POS_B, "read %x 6" % POS_B,
                     "read %x 6" % (VEH + 0x12C), "read %x 4" % (TILES + (by * mw + bx) * TSTRIDE + 0x2C), "wps %x" % q]
            if kv.get("tagc") == "1":
                spec += ["wpc %x" % q]
        elif func == "park":
            # Vehicle_park 0x615730 (helper vpark; ECX = vehicle): from= (+4) heading= dirs= f54= f60= f158= state= (+0x4F)
            # old= (+0x12C) [pre=] chk=x,y;x,y (tiles whose +0x2C is read after). 0x6145C0 (tile slots) stubbed.
            # Reads: +0x60 (4), +0x158 (4), +0x12C (6), +0x4F (1), then each chk tile's +0x2C (4); wps
            # tagc=1 (run 51 o): the pre= nodes carry +0xC tags; after the call each queue node's address and +0xC (wpc=)
            nb, n, head, tail = nodes(kv.get("pre", ""), kv.get("tagc") == "1")
            if n:
                open(pn, "wb").write(nb)
                spec += ["load %x %s" % (NODES, pn)]
            q = VEH + 0x114
            mw = images_w[stem]
            po = os.path.join(tmp, name + "_o.bin")
            open(po, "wb").write(pos(kv.get("old", "-1,-1,48,48")))
            tx, ty = (int(v) for v in kv["from"].split(",")[:2])
            spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                     "load %x %s" % (VEH + 4, pa), "load %x %s" % (VEH + 0x12C, po),
                     "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0"))), "w %x %x 1" % (VEH + 0x4F, int(kv.get("state", "0"))),
                     "w %x %x 1" % (TEMPLATE, int(kv.get("dirs", "16"))), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                     "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)), "w %x %x 4" % (VEH + 0x60, int(kv.get("f60", "0"), 0)),
                     "w %x %x 4" % (VEH + 0x54, int(kv.get("f54", "0"), 0)), "w %x 0 4" % FLAG, "stub 6145c0:0:0",
                     "w %x %x 4" % (VEH + 0x124, TILES + (ty * mw + tx) * TSTRIDE)]
            spec += ["this %x" % VEH, "read %x 4" % (VEH + 0x60), "read %x 4" % (VEH + 0x158), "read %x 6" % (VEH + 0x12C),
                     "read %x 1" % (VEH + 0x4F)]
            for c in filter(None, kv.get("chk", "").split(";")):
                cx, cy = (int(v) for v in c.split(","))
                spec += ["read %x 4" % (TILES + (cy * mw + cx) * TSTRIDE + 0x2C)]
            spec += ["wps %x" % q]
            if kv.get("tagc") == "1":
                spec += ["wpc %x" % q]
        elif func in ("place", "goto", "gotoq"):
            # police cars (helper polcar2): place = Vehicle_place_at 0x614E10(station = to=) on a new car (+0x12C = -1,-1);
            # goto = Vehicle_go_to 0x617010(dest = to=) on a placed car (from= = +4, old= = +0x12C, heading=, f54=, f60=);
            # raw reads follow: +4 (6), +0x12C (6), +0x48..+0x50 (9), +0x54, +0x60, +0x64..+0x84 (0x20), +0x80 id, tile +0x2C of
            # to= and of the stop (4 each), +0x13C plan kind (1); wps = the car's queue
            nb, n, head, tail = nodes("")
            q = VEH + 0x114
            mw = images_w[stem]
            VT, SPR, SCR = VEH + 0x400, VEH + 0x600, VEH + 0x800
            po = os.path.join(tmp, name + "_o.bin")
            open(po, "wb").write(pos(kv.get("old", "-1,-1,48,48")))
            tb = [16, 6, 4, 2, 3, 4, 2, 4, 0x18, 0x30, 2]
            spec += ["load %x %s" % (VEH + 4, pa), "load %x %s" % (VEH + 0x12C, po), "w %x %x 4" % (VEH, VT),
                     "w %x 615e80 4" % (VT + 4), "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0"))),
                     "w %x %x 2" % (VEH + 0xC, 13), "w %x %x 1" % (VEH + 0xA, 13), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                     "w %x %x 4" % (VEH + 0x54, int(kv.get("f54", "0"), 0)), "w %x %x 4" % (VEH + 0x60, int(kv.get("f60", "0"), 0)),
                     "w %x %x 4" % (VEH + 0x128, 0xFFFFFFFF), "w %x %x 4" % (GAME + 0x940, SPR),
                     "w %x %x 4" % (GAME + 0x16F4, 1000), "w %x %x 4" % (VEH + 0x1C, SCR), "w %x %x 4" % (VEH + 0x20, SCR + 0x40),
                     "w %x %x 4" % (VEH + 0x14C, SCR + 0x80), "w %x %x 4" % (VEH + 0x150, SCR + 0xC0),
                     "w %x %x 4" % (q, 0), "w %x 0 4" % (q + 4), "w %x 0 4" % (q + 8), "w %x %x 4" % (0x7a5920, NODES),
                     "w %x 100 4" % 0x7a5924, "w %x %x 1" % (VEH + 0x158, 0)]
            spec += ["w %x %x 1" % (TEMPLATE + i, b) for i, b in enumerate(tb)]
            if func == "gotoq":
                # run 20 piece O (tools/gotocase.py): a driving car: queue pre=, f158=, plan=<kind> (default 0; a plan
                # object at VEH+0xA00), state= (+0x4F), oldf= (hex, tile +0x2C of old=). Reads after the goto ones:
                # +0x15C (6), the argument (6), +0x4F (1), +0x158 (4), plan kind (1), tile +0x2C of old= (4); tagc=1 (run
                # 51 o): tagged +0xC words in the pre= nodes, wpc= after the reads (as park)
                nb, n, head, tail = nodes(kv.get("pre", ""), kv.get("tagc") == "1")
                if n:
                    open(pn, "wb").write(nb)
                    spec += ["load %x %s" % (NODES, pn)]
                PLAN = VEH + 0xA00
                ox, oy = (int(v) for v in kv["old"].split(",")[:2])
                spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                         "w %x %x 4" % (0x7a5920, NODES + 0x400), "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)),
                         "w %x %x 4" % (VEH + 0x13C, PLAN), "w %x %x 1" % (PLAN, int(kv.get("plan", "0"))),
                         "w %x %x 1" % (VEH + 0x4F, int(kv.get("state", "0"))),
                         "w %x %s 4" % (TILES + (oy * mw + ox) * TSTRIDE + 0x2C, kv.get("oldf", "0"))]
            if func in ("goto", "gotoq"):
                tx, ty = (int(v) for v in kv.get("tile", ",".join(kv["from"].split(",")[:2])).split(","))
                spec += ["w %x %x 4" % (VEH + 0x124, TILES + (ty * mw + tx) * TSTRIDE)]
            sx, sy = (int(v) for v in kv["to"].split(",")[:2])
            spec += ["this %x" % VEH, "arg %x" % POS_B, "read %x 6" % (VEH + 4), "read %x 6" % (VEH + 0x12C),
                     "read %x 9" % (VEH + 0x48), "read %x 4" % (VEH + 0x54), "read %x 4" % (VEH + 0x60),
                     "read %x 32" % (VEH + 0x64), "read %x 4" % (VEH + 0x80), "read %x 4" % (TILES + (sy * mw + sx) * TSTRIDE + 0x2C),
                     "read %x 1" % (VEH + 0x13C), "read %x 4" % (VEH + 0x13C), "wps %x" % q]
            if func == "gotoq":
                spec += ["read %x 6" % (VEH + 0x15C), "read %x 6" % POS_B, "read %x 1" % (VEH + 0x4F), "read %x 4" % (VEH + 0x158),
                         "read %x 1" % (VEH + 0xA00), "read %x 4" % (TILES + (oy * mw + ox) * TSTRIDE + 0x2C)]
            if "stop" in kv:
                ex, ey = (int(v) for v in kv["stop"].split(",")[:2])
                spec += ["read %x 4" % (TILES + (ey * mw + ex) * TSTRIDE + 0x2C)]
            if kv.get("tagc") == "1":
                spec += ["wpc %x" % q]
        elif func == "move2":
            # kind-2 way-point of Vehicle_move 0x6121F0 (helper waypt2): the way-point is pre= (kind,x,y,sx,sy,b8,b9,dx,dy;...),
            # from= = +4, f2c= (hex, the car's tile +0x2C), slot0=x,y,bits,hasTile|none, f54= f60= f158= state= speed= plan=<kind>
            # d= (stride). Reads: tile +0x2C, +0x4F, +0x54, +0x5E, +0x158, +0x84 (2), +0x88, +0x8C; wps. The second round of
            # the original's loop (the drive plan branch) is cut off by a limit on WaypointQueue_nth.
            nb, n, head, tail = nodes(kv.get("pre", ""))
            if n:
                open(pn, "wb").write(nb)
                spec += ["load %x %s" % (NODES, pn)]
            q = VEH + 0x114
            mw = images_w[stem]
            tx, ty = (int(v) for v in kv["from"].split(",")[:2])
            tile = TILES + (ty * mw + tx) * TSTRIDE
            PLAN = VEH + 0xA00
            tb = [16, 6, 4, 2, 3, 4, 2, 4, 0x18, 0x30, 2]
            spec += ["limit 5f25f0 %s" % kv.get("lim", "3"), "w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                     "load %x %s" % (VEH + 4, pa), "w %x %x 4" % (VEH + 0x124, tile), "w %x %s 4" % (tile + 0x2C, kv.get("f2c", "0")),
                     "w %x %x 4" % (VEH + 0x120, TEMPLATE), "w %x %x 4" % (VEH + 0x54, int(kv.get("f54", "0"), 0)),
                     "w %x %x 4" % (VEH + 0x60, int(kv.get("f60", "0"), 0)), "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)),
                     "w %x %x 1" % (VEH + 0x4F, int(kv.get("state", "0"))), "w %x %x 4" % (GAME + 0x16D8, int(kv.get("speed", "1"))),
                     "w %x %x 1" % (VEH + 0x144, 5), "w %x %x 4" % (VEH + 0x13C, PLAN), "w %x %x 1" % (PLAN, int(kv.get("plan", "0"))),
                     "w %x %x 4" % (0x7a5920, NODES + 0x400), "w %x 100 4" % 0x7a5924, "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0")))]
            spec += ["w %x %x 1" % (TEMPLATE + i, b) for i, b in enumerate(tb)]
            for i in range(12):
                spec += ["w %x ff 1" % (VEH + 0x84 + 12 * i)]
            if kv.get("slot0", "none") != "none":
                sx_, sy_, sb, st_ = (int(v) for v in kv["slot0"].split(","))
                spec += ["w %x %x 1" % (VEH + 0x84, sx_), "w %x %x 1" % (VEH + 0x85, sy_), "w %x %x 4" % (VEH + 0x88, sb),
                         "w %x %x 4" % (VEH + 0x8C, tile if st_ else 0)]
            spec += ["this %x" % VEH, "arg %x" % int(kv.get("d", "1")), "read %x 4" % (tile + 0x2C), "read %x 1" % (VEH + 0x4F),
                     "read %x 4" % (VEH + 0x54), "read %x 1" % (VEH + 0x5E), "read %x 4" % (VEH + 0x158), "read %x 2" % (VEH + 0x84),
                     "read %x 4" % (VEH + 0x88), "read %x 4" % (VEH + 0x8C), "wps %x" % q]
        elif func == "spot":
            # Spot_next 0x60BAB0 (helper carpass): spot= x,y,sx,sy,f8,size,f10,sign (the iterator at VEH, 0x18 bytes);
            # arg = the out position POS_B. Reads: out (6), iterator after (0x18)
            x_, y_, sx_, sy_, f8_, sz_, f10_, sg_ = (int(v) for v in kv["spot"].split(","))
            spec += ["w %x %s 2" % (VEH, hex(x_ & 0xFFFF)[2:]), "w %x %s 2" % (VEH + 2, hex(y_ & 0xFFFF)[2:]),
                     "w %x %x 1" % (VEH + 4, sx_ & 0xFF), "w %x %x 1" % (VEH + 5, sy_ & 0xFF),
                     "w %x %x 4" % (VEH + 8, f8_ & 0xFFFFFFFF), "w %x %x 4" % (VEH + 0xC, sz_),
                     "w %x %x 4" % (VEH + 0x10, f10_), "w %x %x 4" % (VEH + 0x14, sg_ & 0xFFFFFFFF),
                     "this %x" % VEH, "arg %x" % POS_B, "read %x 6" % POS_B, "read %x 24" % VEH]
        elif func == "bridge":
            spec += ["w %x ffffffff 4" % DIRS, "w %x 3030 2" % (DIRS + 4), "arg %x" % POS_A, "arg %x" % POS_B,
                     "arg %x" % DIRS, "read %x 6" % DIRS]
        elif func == "probe":
            spec += ["arg %x" % POS_A, "arg %x" % POS_B, "arg %x" % (dx & 0xFFFFFFFF), "arg %x" % (dy & 0xFFFFFFFF),
                     "arg %x" % int(kv.get("f", "1"))]
        spec.append("end")
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    # ROUTECASE_SPEC_ONLY=1: print the spec path and stop (run `tools\ghidra.ps1 -Proj N EmuRoute.java <re\original>
    # <spec>` yourself, saving its output); ROUTECASE_OUT=<that output file>: parse it instead of running Ghidra
    if os.environ.get("ROUTECASE_SPEC_ONLY"):
        print(sp)
        return
    if os.environ.get("ROUTECASE_OUT"):
        out = open(os.environ["ROUTECASE_OUT"], encoding="utf-8-sig", errors="replace").read()
    else:
        out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                              "-Proj", proj, "EmuRoute.java", os.path.join(ROOT, "re", "original"), sp],
                             capture_output=True, text=True).stdout
    if os.environ.get('ROUTECASE_DEBUG'):
        print(out, file=sys.stderr)
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "wps": [], "ret": None, "reads": [], "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            res[cur]["ret"] = int(m.group(2), 16) if m.group(1) == "true" else "FAIL"
        elif l.startswith("wp "):
            res[cur]["wps"].append(tuple(int(v) for v in l.split()[1:]))
        elif l.startswith("wpc "):
            res[cur].setdefault("wpc", []).append(":".join(l.split()[1:]))
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
        elif "ERROR" in l or "Exception" in l or "limit hit" in l or "STOPPED" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None:
            print(n, "NO RESULT")
            continue
        ret = r["ret"] if isinstance(r["ret"], str) else (r["ret"] if r["ret"] is not None else None)
        s = "%s ret=%s draws=%d" % (n, ret, r["draws"])
        if funcs_of.get(n) in ("place", "goto", "gotoq", "move2", "spot", "park"):
            s += " " + " ".join("r=" + b.hex() for b in r["reads"])
            if r["wps"]:
                s += " wps=" + ";".join(",".join(map(str, w)) for w in r["wps"])
            if r.get("wpc"):
                s += " wpc=" + ";".join(r["wpc"])
            print(s)
            continue
        for b in r["reads"]:
            if len(b) == 1:
                s += " flag=%d" % b[0]
            elif len(b) == 4:
                s += " f2c=%x" % struct.unpack("<I", b)[0]
            elif len(b) == 6:
                s += " pos=%s" % ",".join(map(str, struct.unpack("<hhbb", b)))
            else:
                s += " dir=%s" % ",".join(map(str, struct.unpack("<bb", b)))
        if r["wps"]:
            s += " wps=" + ";".join(",".join(map(str, w)) for w in r["wps"])
        if r.get("wpc"):
            s += " wpc=" + ";".join(r["wpc"])
        print(s)
        for e in r["err"][:3]:
            print("   ", e)


if __name__ == "__main__":
    main()
