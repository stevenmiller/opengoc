# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the original Vehicle_park 0x615730 in the emulator (EmuRoute.java) with live tile slots (run 35 M2).

    python -I tools/parkslotcase.py gen > crates/sim/tests/route_cases/park_slot_cases.txt
    python -I tools/parkslotcase.py run <cases file> [-proj N] > crates/sim/tests/route_cases/park_slot_golden.txt

The park cases of tools/routecase.py (func park) stub Vehicle_fill_slots 0x6145C0 and start with empty slots; here
0x614040 / 0x6145C0 run (only Junction_leave 0x47C910 is stubbed, as in tools/slotcase.py) on a vehicle with old
slots, objects on the tiles ahead and the junction table of the map (re/dumps/route_maps/<stem>.junc).
Case line: NAME MAPSTEM SEED  park keys of routecase (from= heading= dirs= f54= f60= f158= state= old= pre=)
           slot keys of slotcase (f140= j= cnt= slots=x,y,bits;... objs=x,y,class,state;... set=x,y,f2c;...)
           chk=x,y;... (tiles whose +0x2C is compared besides the box of 13 around from=)
Output: NAME draws=N f60=X f158=X dest=x,y,sx,sy st=N f54=X cnt=C ahead=I j=J slots=x,y,bits,tile;... (12)
        [t=x,y,f2c;... changed tiles] [wps=...]
"""
import os
import random
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import routecase as rc  # noqa: E402
import slotcase as sc  # noqa: E402

ROOT = rc.ROOT
GAME, TILES, TSTRIDE = rc.GAME, rc.TILES, rc.TSTRIDE
VEH, TEMPLATE, FLAG = rc.VEH, rc.TEMPLATE, rc.FLAG
OBJS = sc.OBJS
BOX = 13


def gen():
    rnd = random.Random(35)
    src = os.path.join(ROOT, "crates", "sim", "tests", "route_cases", "park_cases.txt")
    maps = {}
    for line in open(src):
        p = line.split("#")[0].split()
        if not p or p[0].startswith("pk_e"):
            continue
        name, stem, seed, _func = p[:4]
        kv = dict(a.split("=", 1) for a in p[4:])
        if stem not in maps:
            maps[stem] = sc.load_map(stem)
        m = maps[stem]
        x, y = (int(v) for v in kv["from"].split(",")[:2])
        pre = [[int(v) for v in w.split(",")] for w in kv.get("pre", "").split(";") if w]
        dx, dy = 0, 0
        for w in pre:
            if w[0] == 0:
                dx, dy = w[7], w[8]
                break
        base = " ".join("%s=%s" % (k, v) for k, v in kv.items() if k != "chk")
        chk = kv.get("chk", "")
        for var in range(3):
            s = "%s_%d %s %08x %s" % (name.replace("pk_", "ps_"), var, stem, rnd.getrandbits(32) if var else int(seed, 16), base)
            f140, j, cnt = 0, -1, 5
            old, objs, sets = [], [], []
            if var:
                cnt = rnd.choice([5, 9])
                f140 = rnd.choice([0, 0x40, 0xC0])
                for t in range(rnd.choice([1, 3, 5, 9])):
                    ox, oy = x - dx * t, y - dy * t
                    if not (0 <= ox < 256 and 0 <= oy < 256):
                        break
                    old.append((ox, oy, rnd.randrange(0, 0x10) | rnd.choice([0, 0x200, 0x400, 0x800])))
                for t in range(1, 5):
                    if rnd.random() < 0.4:
                        objs.append((x + dx * t, y + dy * t, rnd.choice([8, 0xC, 0xD, 0x12]), rnd.choice([0, 1, 4])))
                        ox, oy = objs[-1][:2]
                        if sc.is_road(m, ox, oy) and rnd.random() < 0.7:
                            sets.append((ox, oy, sc.f2c_of(m, ox, oy) | rnd.randrange(1, 0x10)))
                if old and sc.is_road(m, old[0][0], old[0][1]) and rnd.random() < 0.5:
                    sets.append((old[0][0], old[0][1], (sc.f2c_of(m, old[0][0], old[0][1]) or 0) | 0xF))
                if f140 and old and (old[0][0], old[0][1]) in m["jt"]:
                    j = m["jt"][(old[0][0], old[0][1])] >> 5
            s += " f140=%x j=%d cnt=%d" % (f140, j, cnt)
            if old:
                s += " slots=" + ";".join("%d,%d,%x" % o for o in old)
            if objs:
                s += " objs=" + ";".join("%d,%d,%d,%d" % o for o in objs)
            if sets:
                s += " set=" + ";".join("%d,%d,%x" % o for o in sets)
            if chk:
                s += " chk=" + chk
            print(s)


def run(cases_file, proj):
    tmp = tempfile.mkdtemp(prefix="parkslot")
    spec, images, maps, names, info = [], {}, {}, [], {}
    for line in open(cases_file):
        p = line.split("#")[0].split()
        if not p:
            continue
        name, stem, seed = p[:3]
        kv = dict(a.split("=", 1) for a in p[3:])
        if stem not in images:
            maps[stem] = sc.load_map(stem)
            path = os.path.join(tmp, stem + ".bin")
            open(path, "wb").write(sc.image(maps[stem]))
            images[stem] = path
        m = maps[stem]
        mw = m["w"] * 5
        names.append(name)
        spec += ["case " + name, "func 615730", "seed " + seed, "load %x %s" % (GAME, images[stem]),
                 "w 7c0024 %x 4" % GAME, "limit %x 4" % rc.SLOW_LOOP, "limit %x 60000" % rc.SLOW_MARK, "stub 47c910:4:0"]
        for i in range(4):
            g = 0x8007E0 + 0x10 * i
            spec += ["w %x %x 4" % (g, rc.GRIDS + 0x1000 * i), "w %x c8 4" % (g + 4), "w %x a0 4" % (g + 8),
                     "w %x fa0 4" % (g + 12)]
        pa, po, pn = (os.path.join(tmp, name + s + ".bin") for s in ("_a", "_o", "_n"))
        open(pa, "wb").write(rc.pos(kv["from"]))
        open(po, "wb").write(rc.pos(kv.get("old", "-1,-1,48,48")))
        nb, n, head, tail = rc.nodes(kv.get("pre", ""))
        if n:
            open(pn, "wb").write(nb)
            spec += ["load %x %s" % (rc.NODES, pn)]
        q = VEH + 0x114
        x, y = (int(v) for v in kv["from"].split(",")[:2])
        spec += ["w %x %x 4" % (q, n), "w %x %x 4" % (q + 4, head), "w %x %x 4" % (q + 8, tail),
                 "load %x %s" % (VEH + 4, pa), "load %x %s" % (VEH + 0x12C, po),
                 "w %x %x 1" % (VEH + 0x4A, int(kv.get("heading", "0"))), "w %x %x 1" % (VEH + 0x4F, int(kv.get("state", "0"))),
                 "w %x %x 1" % (TEMPLATE, int(kv.get("dirs", "16"))), "w %x %x 4" % (VEH + 0x120, TEMPLATE),
                 "w %x %x 4" % (VEH + 0x158, int(kv.get("f158", "0"), 0)), "w %x %x 4" % (VEH + 0x60, int(kv.get("f60", "0"), 0)),
                 "w %x %x 4" % (VEH + 0x54, int(kv.get("f54", "0"), 0)), "w %x 0 4" % FLAG,
                 "w %x %x 4" % (VEH + 0x124, TILES + (y * mw + x) * TSTRIDE),
                 "w %x %s 4" % (VEH + 0x140, kv.get("f140", "0")),
                 "w %x %x 4" % (VEH + 0x128, int(kv.get("j", "-1")) & 0xFFFFFFFF),
                 "w %x %x 1" % (VEH + 0x144, int(kv.get("cnt", "5"))), "w %x 0 4" % (VEH + 0x148)]
        old = [o.split(",") for o in kv["slots"].split(";")] if kv.get("slots") else []
        for i in range(12):
            a = VEH + 0x84 + 12 * i
            if i < len(old):
                ox, oy, bits = int(old[i][0]), int(old[i][1]), int(old[i][2], 16)
                tp = sc.tile_addr(m, ox, oy) if sc.is_road(m, ox, oy) else 0
                spec += ["w %x %x 1" % (a, ox), "w %x %x 1" % (a + 1, oy), "w %x %x 4" % (a + 4, bits),
                         "w %x %x 4" % (a + 8, tp)]
            else:
                spec += ["w %x ffff 2" % a, "w %x 0 4" % (a + 4), "w %x 0 4" % (a + 8)]
        sets = [o.split(",") for o in kv["set"].split(";")] if kv.get("set") else []
        f2c0 = {}
        for sx_, sy_, val in sets:
            f2c0[(int(sx_), int(sy_))] = int(val, 16)
            spec += ["w %x %s 4" % (sc.tile_addr(m, int(sx_), int(sy_)) + 0x2C, val)]
        objs = [[int(v) for v in o.split(",")] for o in kv["objs"].split(";")] if kv.get("objs") else []
        last = {}
        for i, (ox, oy, cls, st) in enumerate(objs):
            a = OBJS + 0x100 * i
            spec += ["w %x %x 1" % (a + 0xA, cls), "w %x %x 1" % (a + 0x4F, st), "w %x 0 4" % (a + 0x14)]
            if (ox, oy) in last:
                spec += ["w %x %x 4" % (last[(ox, oy)] + 0x14, a)]
            elif sc.is_road(m, ox, oy):
                spec += ["w %x %x 4" % (sc.tile_addr(m, ox, oy) + 0x20, a)]
            last[(ox, oy)] = a
        spec += ["this %x" % VEH, "read %x 4" % (VEH + 0x60), "read %x 4" % (VEH + 0x158), "read %x 6" % (VEH + 0x12C),
                 "read %x 1" % (VEH + 0x4F), "read %x 4" % (VEH + 0x54), "read %x 144" % (VEH + 0x84),
                 "read %x 1" % (VEH + 0x144), "read %x 4" % (VEH + 0x148), "read %x 4" % (VEH + 0x128)]
        box = []
        for ty in range(y - BOX, y + BOX + 1):
            for tx in range(x - BOX, x + BOX + 1):
                if sc.is_road(m, tx, ty):
                    box.append((tx, ty))
        for c in filter(None, kv.get("chk", "").split(";")):
            cx, cy = (int(v) for v in c.split(","))
            if (cx, cy) not in box and sc.is_road(m, cx, cy):
                box.append((cx, cy))
        spec += ["read %x 4" % (sc.tile_addr(m, tx, ty) + 0x2C) for tx, ty in box]
        spec += ["wps %x" % q, "end"]
        info[name] = (m, box, f2c0)
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    if os.environ.get("PARKSLOT_OUT"):
        out = open(os.environ["PARKSLOT_OUT"], encoding="utf-8-sig", errors="replace").read()
    else:
        out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                              "-Proj", proj, "EmuRoute.java", os.path.join(ROOT, "re", "original"), sp],
                             capture_output=True, text=True).stdout
        if os.environ.get("PARKSLOT_SAVE"):
            open(os.environ["PARKSLOT_SAVE"], "w").write(out)
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "reads": [], "ok": False, "err": [], "wps": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            res[cur]["ok"] = l.startswith("returned true")
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
        elif l.startswith("wp "):
            res[cur]["wps"].append(tuple(int(v) for v in l.split()[1:]))
        elif "ERROR" in l or "Exception" in l or "limit hit" in l or "STOPPED" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None or not r["ok"]:
            print(n, "FAIL", *(r["err"][:2] if r else []))
            continue
        m, box, f2c0 = info[n]
        rd = r["reads"]
        u32 = lambda b: struct.unpack("<I", b)[0]  # noqa: E731
        slots = []
        for i in range(12):
            b = rd[5][12 * i:12 * i + 12]
            bits, tp = struct.unpack_from("<II", b, 4)
            slots.append("%d,%d,%x,%d" % (b[0], b[1], bits, 1 if tp else 0))
        ahead = u32(rd[7])
        s = "%s draws=%d f60=%x f158=%x dest=%s st=%d f54=%x cnt=%d ahead=%d j=%d slots=%s" % (
            n, r["draws"], u32(rd[0]), u32(rd[1]), ",".join(map(str, struct.unpack("<hhbb", rd[2]))), rd[3][0],
            u32(rd[4]), rd[6][0], (ahead - OBJS) // 0x100 if ahead else -1, struct.unpack("<i", rd[8])[0], ";".join(slots))
        ch = []
        for (tx, ty), b in zip(box, rd[9:]):
            v = u32(b)
            if v != f2c0.get((tx, ty), sc.f2c_of(m, tx, ty)):
                ch.append("%d,%d,%x" % (tx, ty, v))
        if ch:
            s += " t=" + ";".join(ch)
        if r["wps"]:
            s += " wps=" + ";".join(",".join(map(str, w)) for w in r["wps"])
        print(s)


def main():
    a = sys.argv[1:]
    if a[0] == "gen":
        gen()
    else:
        proj = "3"
        if "-proj" in a:
            i = a.index("-proj")
            proj = a[i + 1]
        run(a[1], proj)


if __name__ == "__main__":
    main()
