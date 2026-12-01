# SPDX-License-Identifier: GPL-3.0-or-later
"""Vehicle_tick 0x611300 with filled tile slots (step 10: the road ahead) in the emulator (EmuRoute.java).

    python -I tools/step10case.py gen [seed] > crates/sim/tests/step10_cases/cases.txt
    python -I tools/step10case.py spec <cases file> <spec out>      (then, without -ExecutionPolicy Bypass:
        tools/ghidra.ps1 -Proj N EmuRoute.java re/original <spec out>  > out.txt)
    python -I tools/step10case.py parse <cases file> <out.txt> > crates/sim/tests/step10_cases/golden.txt

The cases reuse the slot golden (crates/sim/tests/slot_cases: a vehicle's position, way-points and its 12 tile slots
as Vehicle_fill_slots 0x6145C0 left them, tile +0x2C after it) on the saved map `week25` (re/dumps/route_maps, see
slotcase.py), with random speeds, kinds and extra lane / taken bits on the tile of slot 1. The vehicle is queued
(`+0x140` bit 6) without a junction index (`+0x128` = -1), so Junction_enter / requeue are never reached (their
emulator check is the junction golden). `Vehicle_move` is cut off (jump 0x612126 -> 0x61212F): EAX = the stride.
Case line: NAME STEM SEED pos=x,y,sx,sy kind= tpl=11 hex bytes spd= (game speed) v=+0x48,+0x49,+0x50,+0x4F
           f54= f140= f158= axes=ax,ay,dx,dy cnt= slots=x,y,bits;.. (12) set=x,y,f2c;.. pre=wp;..
Output: NAME draws=N eax=E ret=0|1 (1 = returned at the Vehicle_move cut) v=48,49,50,4f sub=sx,sy f54= f140=
        wps=N first=kind,x,y,sx,sy,b8,b9,dx,dy
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import routecase as rc  # noqa: E402
import slotcase as sc  # noqa: E402

ROOT = rc.ROOT
GAME = rc.GAME
VEH, TPL, PLAN = sc.VEH, 0x21008F00, 0x21008F40
NODES = sc.NODES
VT_VEHICLE = 0x780780


def gen(seed):
    rnd = random.Random(seed)
    d = os.path.join(ROOT, "crates", "sim", "tests", "slot_cases")
    gold = {}
    for line in open(os.path.join(d, "golden.txt")):
        p = line.split()
        if p and p[1] != "FAIL":
            gold[p[0]] = dict(a.split("=", 1) for a in p[1:])
    out = []
    for line in open(os.path.join(d, "cases.txt")):
        p = line.split()
        if not p or p[1] != "week25" or p[0] not in gold:
            continue
        kv = dict(a.split("=", 1) for a in p[3:])
        if kv.get("fn") == "release" or "pre" not in kv:
            continue
        g = gold[p[0]]
        wps = [[int(v) for v in w.split(",")] for w in kv["pre"].split(";")]
        k0 = next((w for w in wps if w[0] == 0), None)
        if k0 is None:
            continue
        dx, dy = k0[7], k0[8]
        axes = (0x10000, 0, dx, 0) if dx else (0, 0x10000, 0, dy)
        kind = rnd.choice([0xD, 0xD, 0xD, 0xC, 8])
        tpl = [0x10, 6, 4, 2, rnd.choice([2, 3, 4]), rnd.choice([3, 4, 5]), 2, 4, 0x18, 0x30, 0]
        spd = rnd.choice([1, 2, 2, 3, 4])
        v = (rnd.randrange(0, 6), rnd.randrange(0, 6), rnd.randrange(0, 6), rnd.choice([0, 1, 4]))
        f54 = (int(g["f54"], 16) & 0x7B) | rnd.choice([0, 0, 1])
        f140 = 0x40 | rnd.choice([0, 0x80]) | rnd.randrange(0, 0x40)
        f158 = rnd.choice([0, 4])
        sets = {}
        for o in (kv.get("set", "") + ";" + g.get("t", "")).split(";"):
            if o:
                x, y, f = o.split(",")
                sets[(int(x), int(y))] = int(f, 16)
        slots = [s.split(",") for s in g["slots"].split(";")]
        s1 = slots[1]
        if s1[3] == "1" and rnd.random() < 0.6:
            key = (int(s1[0]), int(s1[1]))
            base = sets.get(key, sc.f2c_of(sc.load_map("week25"), *key) or 0)
            sets[key] = base | rnd.randrange(0, 0x10) | rnd.choice([0, 0, 0x80])
        sx, sy = [int(v) for v in kv["pos"].split(",")][2:]
        if rnd.random() < 0.5:  # near the tile edge in the direction of travel
            if dx:
                sx = 0x5F - rnd.randrange(0, 12) if dx > 0 else rnd.randrange(0, 12)
            elif dy:
                sy = 0x5F - rnd.randrange(0, 12) if dy > 0 else rnd.randrange(0, 12)
        x, y = [int(v) for v in kv["pos"].split(",")][:2]
        s = "t%d week25 %08x pos=%d,%d,%d,%d kind=%x tpl=%s spd=%d v=%d,%d,%d,%d f54=%x f140=%x f158=%x axes=%d,%d,%d,%d" % (
            len(out), rnd.getrandbits(32), x, y, sx, sy, kind, ",".join("%x" % b for b in tpl), spd, *v, f54, f140, f158,
            *axes)
        s += " cnt=%s slots=%s" % (g["cnt"], ";".join("%s,%s,%s" % (a[0], a[1], a[2]) for a in slots))
        if sets:
            s += " set=" + ";".join("%d,%d,%x" % (a, b, f) for (a, b), f in sorted(sets.items()))
        s += " pre=" + kv["pre"]
        out.append(s)
        if len(out) >= 60:
            break
    for s in out:
        print(s)


def cases(path):
    for line in open(path):
        p = line.split("#")[0].split()
        if p:
            yield p[0], p[1], p[2], dict(a.split("=", 1) for a in p[3:])


def spec(cases_file, spec_out):
    tmp = os.path.dirname(os.path.abspath(spec_out))
    m = sc.load_map("week25")
    img = os.path.join(tmp, "step10_week25.bin")
    open(img, "wb").write(sc.image(m))
    sp = []
    for name, stem, seed, kv in cases(cases_file):
        x, y, sx, sy = (int(v) for v in kv["pos"].split(","))
        ax, ay, dx, dy = (int(v) for v in kv["axes"].split(","))
        v48, v49, v50, v4f = (int(v) for v in kv["v"].split(","))
        sp += ["case " + name, "func 611300", "seed " + seed, "load %x %s" % (GAME, img), "w 7c0024 %x 4" % GAME,
               "w %x %x 1" % (GAME + 0x16D8, int(kv["spd"])), "jump J612126:61212f", "this %x" % VEH,
               "w %x %x 4" % (VEH, VT_VEHICLE),
               "w %x %x 2" % (VEH + 4, x & 0xFFFF), "w %x %x 2" % (VEH + 6, y & 0xFFFF),
               "w %x %x 1" % (VEH + 8, sx & 0xFF), "w %x %x 1" % (VEH + 9, sy & 0xFF),
               "w %x %s 1" % (VEH + 0xA, kv["kind"]), "w %x 9 2" % (VEH + 0xC), "w %x 3 1" % (VEH + 0xE),
               "w %x 0 1" % (VEH + 0x18), "w %x 0 4" % (VEH + 0x28),
               "w %x %x 1" % (VEH + 0x48, v48), "w %x %x 1" % (VEH + 0x49, v49), "w %x %x 1" % (VEH + 0x50, v50),
               "w %x %x 1" % (VEH + 0x4F, v4f),
               "w %x %s 4" % (VEH + 0x54, kv["f54"]), "w %x 0 4" % (VEH + 0x60), "w %x %s 4" % (VEH + 0x158, kv["f158"]),
               "w %x %x 4" % (VEH + 0x64, ax), "w %x %x 4" % (VEH + 0x68, ay),
               "w %x %x 4" % (VEH + 0x6C, dx & 0xFFFFFFFF), "w %x %x 4" % (VEH + 0x70, dy & 0xFFFFFFFF),
               "w %x %x 4" % (VEH + 0x120, TPL), "w %x %x 4" % (VEH + 0x13C, PLAN), "w %x 0 1" % PLAN,
               "w %x %s 4" % (VEH + 0x140, kv["f140"]), "w %x ffffffff 4" % (VEH + 0x128),
               "w %x %s 1" % (VEH + 0x144, kv["cnt"]), "w %x 0 4" % (VEH + 0x148)]
        for i, b in enumerate(kv["tpl"].split(",")):
            sp.append("w %x %s 1" % (TPL + i, b))
        cur = sc.tile_addr(m, x, y) if sc.is_road(m, x, y) else 0
        sp.append("w %x %x 4" % (VEH + 0x124, cur))
        for i, s in enumerate(kv["slots"].split(";")):
            a = VEH + 0x84 + 12 * i
            ox, oy, bits = s.split(",")
            ox, oy = int(ox), int(oy)
            tp = sc.tile_addr(m, ox, oy) if ox != 255 and sc.is_road(m, ox, oy) else 0
            sp += ["w %x %x 1" % (a, ox), "w %x %x 1" % (a + 1, oy), "w %x %s 4" % (a + 4, bits), "w %x %x 4" % (a + 8, tp)]
        for o in kv.get("set", "").split(";"):
            if o:
                tx, ty, f = o.split(",")
                sp.append("w %x %s 4" % (sc.tile_addr(m, int(tx), int(ty)) + 0x2C, f))
        nb, n, head, tail = rc.nodes(kv.get("pre", ""))
        nb = bytearray(nb)
        for i in range(n):
            for off in (0x10, 0x14):
                val = struct.unpack_from("<I", nb, 0x18 * i + off)[0]
                if val:
                    struct.pack_into("<I", nb, 0x18 * i + off, val - rc.NODES + NODES)
        if n:
            pn = os.path.join(tmp, "step10_%s_n.bin" % name)
            open(pn, "wb").write(bytes(nb))
            sp.append("load %x %s" % (NODES, pn))
            head, tail = head - rc.NODES + NODES, tail - rc.NODES + NODES
        sp += ["w %x %x 4" % (VEH + 0x114, n), "w %x %x 4" % (VEH + 0x118, head), "w %x %x 4" % (VEH + 0x11C, tail)]
        sp += ["read %x 24" % (VEH + 0x48), "read %x 2" % (VEH + 8), "read %x 4" % (VEH + 0x140),
               "read %x 8" % (VEH + 0x114), "read %x 4" % (VEH + 0x54), "wps %x" % (VEH + 0x114)]
        sp.append("end")
    open(spec_out, "w").write("\n".join(sp) + "\n")


def parse(cases_file, out_file):
    names = [c[0] for c in cases(cases_file)]
    cur, res = None, {}
    for line in open(out_file, encoding="utf-8-sig", errors="replace"):
        l = line.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "reads": [], "eax": None, "err": [], "wp": None}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            res[cur]["eax"] = l
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
        elif l.startswith("wp ") and res[cur]["wp"] is None:
            res[cur]["wp"] = ",".join(l.split()[1:])
        elif "ERROR" in l or "Exception" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None or r["eax"] is None or "returned true" not in r["eax"]:
            print(n, "FAIL", *(r["err"][:2] if r else []))
            continue
        eax = int(r["eax"].split("EAX=")[1].split()[0], 16)
        rd = r["reads"]
        v = rd[0]
        cnt, head = struct.unpack("<II", rd[3])
        s = "%s draws=%d eax=%x v=%d,%d,%d,%d sub=%d,%d f54=%x f140=%x wps=%d" % (
            n, r["draws"], eax, v[0], v[1], v[8], v[7], struct.unpack("<b", rd[1][:1])[0],
            struct.unpack("<b", rd[1][1:])[0], struct.unpack("<I", rd[4])[0], struct.unpack("<I", rd[2])[0], cnt)
        if r["wp"]:
            s += " first=" + r["wp"]
        print(s)


def main():
    a = sys.argv[1:]
    if a[0] == "gen":
        gen(int(a[1]) if len(a) > 1 else 1)
    elif a[0] == "spec":
        spec(a[1], a[2])
    else:
        parse(a[1], a[2])


if __name__ == "__main__":
    main()
