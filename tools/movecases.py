# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the original vehicle drive helpers in the emulator (EmuRoute.java) on a fabricated vehicle.

    python -I tools/movecases.py gen [seed] [count] > crates/sim/tests/move_cases/cases.txt
    python -I tools/movecases.py run <cases file> [-proj N] > crates/sim/tests/move_cases/golden.txt

Functions (docs/systems/vehicles.md, crates/sim/src/tick/vehicle_move.rs):
    straight  0x613350 Vehicle_drive_straight(d, &posw)      this = vehicle; queue pre=
    start     0x6137D0 Vehicle_script_start(m)
    script    0x6138A0 Vehicle_drive_script(d, &posw)        vehicle state as given (maneuver fields, axis)
Case line: NAME SEED FUNC d= pos=x,y,sx,sy (shorts) h= (heading) cur= (+0x49) f54= f158= wait= m= st= it= rest=
           ax= ay= dx= dy= acc= mn= speed= (game +0x16D8) slot1= (+0x98 tile flags, or none) pre=wp;wp
Output: NAME ret=R pos=x,y,sx,sy mem=<hex of vehicle +0x48..+0x80> [wps=...]
The maneuvers come from re/original/Graphics/VehicleScript.vs (layout of game +0x2590 as read by 0x6137D0,
0x6138A0, 0x613DC0: entry {u16 steps, ptr}, step {i8 delta, u16 len @2, u16 items @4, ptr @8}, item {op, v, u16 at});
the tangent table 0x8FCD70 is written as sim::trig builds it.
"""
import math
import os
import random
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GAME, SCR, VEH, TEMPLATE, POSW, NODES, TILE = 0x21000000, 0x21030000, 0x21009000, 0x21009200, 0x21008820, 0x21008900, 0x21008a00
FUNCS = {"straight": 0x613350, "start": 0x6137D0, "script": 0x6138A0}
PI = 3.1415926536


def scripts():
    d = open(os.path.join(ROOT, "re", "original", "Graphics", "VehicleScript.vs"), "rb").read()
    n = struct.unpack_from("<H", d, 0)[0]
    p, out = 2, []
    for _ in range(n):
        nsteps = struct.unpack_from("<H", d, p + 59)[0]
        p += 111
        steps = []
        for _ in range(nsteps):
            k, a, b = struct.unpack_from("<HBH", d, p)
            p += 5
            items = [struct.unpack_from("<BBH", d, p + 4 * j) for j in range(k)]
            p += 4 * k
            steps.append((a, b, items))
        out.append(steps)
    return out


def tan_table():
    return [int(math.tan(j * PI / 128) * 65536) for j in range(33)]


def set_axis(h, cur, shift=4):
    """0x613680 (as sim::tick::vehicle_move::Mover::set_axis) for the case set-up."""
    u = h << shift
    sx = (int(u < 0x81) - 1) if (u == 0 or u > 0x7F) else 1
    sy = 1 if 0x41 <= u <= 0xBF else (-1 if (u < 0x40 or u > 0xC0) else 0)
    t = tan_table()
    if 0x20 <= u < 0x60 or 0xA0 <= u < 0xE0:
        ax = 0x10000
        if not 0x20 <= u < 0x60:
            i = 0x20 - (u & 0x1F) if u < 0xC0 else u & 0x1F
        else:
            i = 0x20 - (u & 0x1F) if u < 0x40 else u & 0x1F
        ay = t[i]
    else:
        ay = 0x10000
        i = u & 0x1F if (u < 0x20 or 0x80 <= u < 0xE0) else 0x20 - (u & 0x1F)
        ax = t[i]
    mn = sx if ax < ay else sy
    return ax, ay, sx, sy, mn


def image(scr):
    img = bytearray(0x40000)

    def put(a, f, *v):
        struct.pack_into("<" + f, img, a - GAME, *v)

    ent = SCR + 0x10
    put(SCR + 4, "I", ent)
    at = ent + 8 * len(scr)
    for m, steps in enumerate(scr):
        put(ent + 8 * m, "HxxI", len(steps), at)
        st = at
        at += 0xC * len(steps)
        for i, (a, b, items) in enumerate(steps):
            put(st + 0xC * i, "bxHHxxI", a if a < 128 else a - 256, b, len(items), at)
            for j, it in enumerate(items):
                put(at + 4 * j, "BBH", *it)
            at += 4 * len(items) + 4
    put(GAME + 0x2590, "I", SCR)
    return bytes(img)


def gen(seed=7, count=60):
    rnd = random.Random(seed)
    for n in range(count):
        func = rnd.choice(["straight", "straight", "start", "script", "script", "script"])
        h = rnd.choice([0, 4, 8, 12, 2, 6, 9, 15])
        cur = rnd.randint(1, 6)
        x, y = rnd.randint(10, 150), rnd.randint(10, 150)
        pos = "%d,%d,%d,%d" % (x, y, rnd.choice([0x18, 0x48, 0x30, 5, 0x5A]), rnd.choice([0x18, 0x48, 0x30, 3]))
        ax, ay, sx, sy, mn = set_axis(h, cur)
        extra = ""
        d = rnd.choice([1, 3, 5, 8, 12, 20, 40, 96, 200])
        if func == "straight":
            dx, dy = rnd.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])
            k = rnd.randint(0, 3)
            wp = "0,%d,%d,%d,%d,0,%d,%d,%d" % (x + dx * k, y + dy * k, rnd.choice([0x18, 0x48]), rnd.choice([0x18, 0x48]), 0, dx, dy)
            nxt = "0,%d,%d,24,72,0,%d,1,0" % (x + 9, y, rnd.choice([0, 1, 3]))
            extra = " pre=%s" % (wp + (";" + nxt if rnd.random() < 0.6 else ""))
            extra += " slot1=%s" % rnd.choice(["none", "0", "80", "81", "40"])
        elif func == "start":
            extra = " m=%d" % rnd.choice(range(14))
        else:
            m = rnd.choice([0, 1, 0, 1, 2, 4, 8, 10, 11, 3])
            nst = len(SCR_DATA[m])
            st = rnd.randrange(nst)
            rest = rnd.randint(0, SCR_DATA[m][st][1])
            nxt = rnd.choice(["", ";0,%d,%d,24,72,0,0,0,1" % (x, y + 5), ";0,%d,%d,72,24,0,0,1,0" % (x + 5, y)])
            extra = " m=%d st=%d it=%d rest=%d wait=%d pre=1,-1,-1,48,48,%d,0,0,0%s" % (
                m, st, rnd.choice([0, 0, 1]), rest, rnd.choice([0, 0, 0, 3, 9]), m, nxt)
        print("mv_%d %x %s d=%d pos=%s h=%d cur=%d f54=%d f158=%d ax=%d ay=%d dx=%d dy=%d acc=%d mn=%d speed=%d%s" % (
            n, rnd.randrange(1 << 31), func, d, pos, h, cur, rnd.choice([0, 1, 4]), rnd.choice([0, 4, 0x80, 0x84]),
            ax, ay, sx, sy, rnd.choice([0, 0x8000]), mn, rnd.choice([1, 2, 4]), extra))


def nodes(pre):
    wps = [[int(v) for v in w.split(",")] for w in pre.split(";")] if pre else []
    b = bytearray(0x18 * len(wps))
    for i, (k, x, y, sx, sy, b8, b9, dx, dy) in enumerate(wps):
        a = NODES + 0x18 * i
        struct.pack_into("<BBhhbbBBbbIII", b, 0x18 * i, k, 0, x, y, sx, sy, b8 & 0xFF, b9 & 0xFF, dx, dy, 0,
                         a + 0x18 if i + 1 < len(wps) else 0, a - 0x18 if i else 0)
    n = len(wps)
    return bytes(b), n, (NODES if n else 0), (NODES + 0x18 * (n - 1) if n else 0)


def run(cases_file, proj):
    tmp = tempfile.mkdtemp(prefix="movecase")
    img = os.path.join(tmp, "game.bin")
    open(img, "wb").write(image(SCR_DATA))
    tb = os.path.join(tmp, "tan.bin")
    open(tb, "wb").write(struct.pack("<33i", *tan_table()))
    spec, names = [], []
    for line in open(cases_file):
        p = line.split("#")[0].split()
        if not p:
            continue
        name, seed, func = p[:3]
        kv = dict(a.split("=", 1) for a in p[3:])
        g = lambda k, dflt="0": int(kv.get(k, dflt), 0)
        names.append(name)
        x, y, sx, sy = (int(v) for v in kv["pos"].split(","))
        pf = os.path.join(tmp, name + "_p.bin")
        open(pf, "wb").write(struct.pack("<hhhh", x, y, sx, sy))
        spec += ["case " + name, "func %x" % FUNCS[func], "seed " + seed, "load %x %s" % (GAME, img),
                 "load 8fcd70 %s" % tb, "w 7c0024 %x 4" % GAME, "w %x %x 1" % (GAME + 0x16D8, g("speed", "1")),
                 "load %x %s" % (POSW, pf), "w %x %x 4" % (VEH + 4, (x & 0xFFFF) | (y & 0xFFFF) << 16),
                 "w %x %x 1" % (TEMPLATE, 16), "w %x %x 1" % (TEMPLATE + 4, 3), "w %x %x 1" % (TEMPLATE + 5, 4),
                 "w %x %x 1" % (TEMPLATE + 7, 4), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                 "w %x %x 1" % (VEH + 0x4A, g("h")), "w %x %x 1" % (VEH + 0x49, g("cur")),
                 "w %x %x 4" % (VEH + 0x54, g("f54")), "w %x %x 4" % (VEH + 0x158, g("f158")),
                 "w %x %x 1" % (VEH + 0x5E, g("wait")), "w %x %x 2" % (VEH + 0x58, g("m")),
                 "w %x %x 2" % (VEH + 0x5A, g("st")), "w %x %x 2" % (VEH + 0x5C, g("it")),
                 "w %x %x 4" % (VEH + 0x64, g("ax") & 0xFFFFFFFF), "w %x %x 4" % (VEH + 0x68, g("ay") & 0xFFFFFFFF),
                 "w %x %x 4" % (VEH + 0x6C, g("dx") & 0xFFFFFFFF), "w %x %x 4" % (VEH + 0x70, g("dy") & 0xFFFFFFFF),
                 "w %x %x 4" % (VEH + 0x74, g("acc") & 0xFFFFFFFF), "w %x %x 4" % (VEH + 0x78, g("mn") & 0xFFFFFFFF),
                 "w %x %x 4" % (VEH + 0x7C, g("rest") & 0xFFFFFFFF), "w %x %x 1" % (VEH + 0x50, g("cur"))]
        if kv.get("slot1", "none") != "none":
            # a street tile: vtable of the street tile class (slot +0x20 returns 0), flags +0x2C
            spec += ["w %x 782040 4" % TILE, "w %x %x 4" % (TILE + 0x2C, int(kv["slot1"], 16)), "w %x %x 4" % (VEH + 0x98, TILE)]
        nb, n, head, tail = nodes(kv.get("pre", ""))
        if n:
            pn = os.path.join(tmp, name + "_n.bin")
            open(pn, "wb").write(nb)
            spec.append("load %x %s" % (NODES, pn))
        q = VEH + 0x114
        spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail), "this %x" % VEH]
        if func == "start":
            spec.append("arg %x" % g("m"))
        else:
            spec += ["arg %x" % (g("d") & 0xFFFFFFFF), "arg %x" % POSW]
        spec += ["read %x 8" % POSW, "read %x 56" % (VEH + 0x48), "wps %x" % q, "end"]
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", proj, "EmuRoute.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"ret": None, "reads": [], "wps": [], "err": []}
        elif cur is None:
            continue
        elif l.startswith("returned"):
            w = l.split()
            res[cur]["ret"] = int(w[2].split("=")[1], 16) if w[1] == "true" else "FAIL"
        elif l.startswith("wp "):
            res[cur]["wps"].append(",".join(l.split()[1:]))
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
        elif "ERROR" in l or "Exception" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None or len(r["reads"]) < 2:
            print(n, "NO RESULT", *(r["err"][:2] if r else []))
            continue
        ret = r["ret"] if isinstance(r["ret"], str) else struct.unpack("<i", struct.pack("<I", r["ret"]))[0]
        s = "%s ret=%s pos=%s mem=%s" % (n, ret, ",".join(map(str, struct.unpack("<hhhh", r["reads"][0]))), r["reads"][1].hex())
        if r["wps"]:
            s += " wps=" + ";".join(r["wps"])
        print(s)


SCR_DATA = scripts()

if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "gen":
        gen(*(int(v) for v in a[1:3]))
    else:
        proj = "2"
        if "-proj" in a:
            proj = a[a.index("-proj") + 1]
        run(a[1], proj)
