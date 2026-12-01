# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the original Vehicle_fill_slots 0x6145C0 in the emulator (EmuRoute.java) on saved maps.

    python -I tools/slotcase.py gen [seed] > crates/sim/tests/slot_cases/cases.txt
    python -I tools/slotcase.py run <cases file> [-proj N] > crates/sim/tests/slot_cases/golden.txt

Maps: re/dumps/route_maps/<stem>.txt and <stem>.junc (junction tiles and kinds), written by
`cargo test --release -p sim --test vehicle_route_saves -- --ignored` and
`cargo test --release -p sim --test vehicle_slots_saves -- --ignored` (original data, git-ignored).
Case line: NAME MAPSTEM SEED pos=x,y,sx,sy f54= f140= f158= j= (+0x128) cnt= (old +0x144)
           old=x,y,bits;... (old slots, the rest empty) pre=wp;wp (kind,x,y,sx,sy,b8,b9,dx,dy)
           objs=x,y,class,state;... (objects on tiles, list order as given) set=x,y,f2c;... (tile +0x2C before)
Output: NAME draws=N cnt=C ahead=I (index into objs, -1 none) f54=X j=J slots=x,y,bits,tile;... (12)
        t=x,y,f2c;... (tiles in a box of 13 around pos whose +0x2C changed)
"""
import os
import random
import re
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import routecase as rc  # noqa: E402

ROOT = rc.ROOT
GAME, TILES, TSTRIDE = rc.GAME, rc.TILES, rc.TSTRIDE
VEH = 0x21009000
JOBJ, OBJS, NODES = 0x21300000, 0x21380000, 0x21390000
BOX = 13


def maps_dir():
    return os.path.join(ROOT, "re", "dumps", "route_maps")


def load_map(stem):
    m = rc.parse_map(os.path.join(maps_dir(), stem + ".txt"))
    m["jt"], m["jk"] = {}, {}
    for line in open(os.path.join(maps_dir(), stem + ".junc")):
        p = line.split()
        if p[0] == "j":
            m["jt"][(int(p[1]), int(p[2]))] = int(p[3], 16)
        elif p[0] == "k":
            m["jk"][int(p[1])] = int(p[2])
    return m


def f2c_of(m, x, y):
    tok = m["rows"][y][x]
    if tok.startswith("#"):
        return None
    return int(tok.partition(":")[2] or "0", 16)


def image(m):
    img = bytearray(rc.image(m))
    w = m["w"] * 5

    def put(addr, fmt, *v):
        struct.pack_into("<" + fmt, img, addr - GAME, *v)

    for (x, y), b30 in m["jt"].items():
        put(TILES + (y * w + x) * TSTRIDE + 0x30, "I", b30)
    for i, k in m["jk"].items():
        put(GAME + 0x6F78 + 4 * i, "I", JOBJ + 0x20 * i)
        put(JOBJ + 0x20 * i, "B", k)
    return bytes(img)


def tile_addr(m, x, y):
    return TILES + (y * m["w"] * 5 + x) * TSTRIDE


def is_road(m, x, y):
    return 0 <= x < m["w"] * 5 and 0 <= y < m["h"] * 5 and f2c_of(m, x, y) is not None


# ---------------------------------------------------------------------------------------------- generator
def gen(seed):
    rnd = random.Random(seed)
    golden = os.path.join(ROOT, "crates", "sim", "tests", "route_cases", "golden.txt")
    cases = os.path.join(ROOT, "crates", "sim", "tests", "route_cases", "cases.txt")
    stems = {}
    for line in open(cases):
        p = line.split()
        if p:
            stems[p[0]] = p[1]
    maps = {}
    out = []
    for line in open(golden):
        mm = re.match(r"(\S+) ret=1 .*? wps=(\S+)", line)
        if not mm or mm.group(1) not in stems:
            continue
        stem = stems[mm.group(1)]
        if stem not in maps:
            maps[stem] = load_map(stem)
        m = maps[stem]
        wps = [[int(v) for v in w.split(",")] for w in mm.group(2).split(";")]
        if len(wps) > 40:
            continue
        # vehicle positions: the start of each kind-0 run (the end of the run before) and tiles along it
        for k, w in enumerate(wps):
            if w[0] != 0 or rnd.random() < 0.5:
                continue
            kind, ex, ey, esx, esy, b8, b9, dx, dy = w
            run = rnd.choice([0, 0, 1, 2, 3, 6, 12])
            x, y = ex - dx * run, ey - dy * run
            if not is_road(m, x, y):
                continue
            sx, sy = esx, esy
            if dx:
                sx = rnd.randrange(0, 0x60)
            if dy:
                sy = rnd.randrange(0, 0x60)
            start = k
            if k > 0 and wps[k - 1][0] == 1 and rnd.random() < 0.6:
                start = k - 1  # keep the corner / lane-change way-point in front
            q = wps[start:]
            old, cnt = [], rnd.choice([5, 9])
            back = rnd.choice([0, 1])
            for t in range(rnd.choice([0, 1, 3, 5, 9])):
                ox, oy = x - dx * (t + back), y - dy * (t + back)
                old.append((ox & 0xFF, oy & 0xFF, rnd.randrange(0, 0x10) | rnd.choice([0, 0x200, 0x400, 0x800])))
            objs, sets = [], []
            for t in range(1, 5):
                if rnd.random() < 0.3:
                    objs.append((x + dx * t, y + dy * t, rnd.choice([8, 0xC, 0xD, 0x12]), rnd.choice([0, 1, 4])))
                    ox, oy = objs[-1][:2]
                    if is_road(m, ox, oy) and rnd.random() < 0.7:
                        sets.append((ox, oy, f2c_of(m, ox, oy) | rnd.randrange(1, 0x10)))
            f140 = rnd.choice([0, 0x40, 0xC0])
            j = -1
            if f140 and old and (old[0][0], old[0][1]) in m["jt"]:
                j = m["jt"][(old[0][0], old[0][1])] >> 5
            name = "s%d" % len(out)
            if old and rnd.random() < 0.15:
                name = "r%d" % len(out)
                sets.append((old[0][0], old[0][1], (f2c_of(m, old[0][0], old[0][1]) or 0) | 0xF))
            s = "%s %s %08x pos=%d,%d,%d,%d f54=%x f140=%x f158=%x j=%d cnt=%d" % (
                name, stem, rnd.getrandbits(32), x, y, sx, sy, rnd.getrandbits(8), f140, rnd.choice([0, 4]), j, cnt)
            if old:
                s += " old=" + ";".join("%d,%d,%x" % o for o in old)
            s += " pre=" + ";".join(",".join(map(str, w)) for w in q)
            if objs:
                s += " objs=" + ";".join("%d,%d,%d,%d" % o for o in objs)
            if name.startswith("r"):
                s += " fn=release"
            if sets:
                s += " set=" + ";".join("%d,%d,%x" % o for o in sets)
            out.append(s)
    for s in out:
        print(s)


# ---------------------------------------------------------------------------------------------- runner
def run(cases_file, proj):
    tmp = tempfile.mkdtemp(prefix="slotcase")
    spec, images, maps, names, info = [], {}, {}, [], {}
    for line in open(cases_file):
        p = line.split("#")[0].split()
        if not p:
            continue
        name, stem, seed = p[:3]
        kv = dict(a.split("=", 1) for a in p[3:])
        if stem not in images:
            maps[stem] = load_map(stem)
            path = os.path.join(tmp, stem + ".bin")
            open(path, "wb").write(image(maps[stem]))
            images[stem] = path
        m = maps[stem]
        names.append(name)
        x, y, sx, sy = (int(v) for v in kv["pos"].split(","))
        spec += ["case " + name, "func %s" % ("614040" if kv.get("fn") == "release" else "6145c0"), "seed " + seed, "load %x %s" % (GAME, images[stem]),
                 "w 7c0024 %x 4" % GAME, "stub 47c910:4:0", "this %x" % VEH,
                 "w %x %x 2" % (VEH + 4, x & 0xFFFF), "w %x %x 2" % (VEH + 6, y & 0xFFFF),
                 "w %x %x 1" % (VEH + 8, sx & 0xFF), "w %x %x 1" % (VEH + 9, sy & 0xFF),
                 "w %x %s 4" % (VEH + 0x54, kv.get("f54", "0")), "w %x %s 4" % (VEH + 0x140, kv.get("f140", "0")),
                 "w %x %s 4" % (VEH + 0x158, kv.get("f158", "0")),
                 "w %x %x 4" % (VEH + 0x128, int(kv.get("j", "-1")) & 0xFFFFFFFF),
                 "w %x %x 1" % (VEH + 0x144, int(kv.get("cnt", "5")))]
        old = [o.split(",") for o in kv["old"].split(";")] if kv.get("old") else []
        for i in range(12):
            a = VEH + 0x84 + 12 * i
            if i < len(old):
                ox, oy, bits = int(old[i][0]), int(old[i][1]), int(old[i][2], 16)
                tp = tile_addr(m, ox, oy) if is_road(m, ox, oy) else 0
                spec += ["w %x %x 1" % (a, ox), "w %x %x 1" % (a + 1, oy), "w %x %x 4" % (a + 4, bits),
                         "w %x %x 4" % (a + 8, tp)]
            else:
                spec += ["w %x ffff 2" % a, "w %x 0 4" % (a + 4), "w %x 0 4" % (a + 8)]
        nb, n, head, tail = rc.nodes(kv.get("pre", ""))
        nb = bytearray(nb)
        for i in range(n):  # rebase the node links from rc.NODES to NODES
            for off in (0x10, 0x14):
                v = struct.unpack_from("<I", nb, 0x18 * i + off)[0]
                if v:
                    struct.pack_into("<I", nb, 0x18 * i + off, v - rc.NODES + NODES)
        if n:
            pn = os.path.join(tmp, name + "_n.bin")
            open(pn, "wb").write(bytes(nb))
            spec += ["load %x %s" % (NODES, pn)]
            head, tail = head - rc.NODES + NODES, tail - rc.NODES + NODES
        spec += ["w %x %x 4" % (VEH + 0x114, n), "w %x %x 4" % (VEH + 0x118, head), "w %x %x 4" % (VEH + 0x11C, tail)]
        sets = [o.split(",") for o in kv["set"].split(";")] if kv.get("set") else []
        f2c0 = {}
        for sx_, sy_, val in sets:
            f2c0[(int(sx_), int(sy_))] = int(val, 16)
            spec += ["w %x %s 4" % (tile_addr(m, int(sx_), int(sy_)) + 0x2C, val)]
        objs = [[int(v) for v in o.split(",")] for o in kv["objs"].split(";")] if kv.get("objs") else []
        last = {}
        for i, (ox, oy, cls, st) in enumerate(objs):
            a = OBJS + 0x100 * i
            spec += ["w %x %x 1" % (a + 0xA, cls), "w %x %x 1" % (a + 0x4F, st), "w %x 0 4" % (a + 0x14)]
            if (ox, oy) in last:
                spec += ["w %x %x 4" % (last[(ox, oy)] + 0x14, a)]
            elif is_road(m, ox, oy):
                spec += ["w %x %x 4" % (tile_addr(m, ox, oy) + 0x20, a)]
            last[(ox, oy)] = a
        spec += ["read %x 144" % (VEH + 0x84), "read %x 1" % (VEH + 0x144), "read %x 4" % (VEH + 0x148),
                 "read %x 4" % (VEH + 0x54), "read %x 4" % (VEH + 0x128)]
        box = []
        for ty in range(y - BOX, y + BOX + 1):
            for tx in range(x - BOX, x + BOX + 1):
                if is_road(m, tx, ty):
                    box.append((tx, ty))
                    spec.append("read %x 4" % (tile_addr(m, tx, ty) + 0x2C))
        info[name] = (m, box, objs, f2c0)
        spec.append("end")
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
            res[cur] = {"draws": 0, "reads": [], "ok": False, "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            res[cur]["ok"] = l.startswith("returned true")
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
        elif "ERROR" in l or "Exception" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None or not r["ok"]:
            print(n, "FAIL", *(r["err"][:2] if r else []))
            continue
        m, box, objs, f2c0 = info[n]
        rd = r["reads"]
        sl = rd[0]
        slots = []
        for i in range(12):
            b = sl[12 * i:12 * i + 12]
            bits, tp = struct.unpack_from("<II", b, 4)
            slots.append("%d,%d,%x,%d" % (b[0], b[1], bits, 1 if tp else 0))
        ahead = struct.unpack("<I", rd[2])[0]
        ai = (ahead - OBJS) // 0x100 if ahead else -1
        s = "%s draws=%d cnt=%d ahead=%d f54=%x j=%d slots=%s" % (
            n, r["draws"], rd[1][0], ai, struct.unpack("<I", rd[3])[0], struct.unpack("<i", rd[4])[0], ";".join(slots))
        ch = []
        for (tx, ty), b in zip(box, rd[5:]):
            v = struct.unpack("<I", b)[0]
            if v != f2c0.get((tx, ty), f2c_of(m, tx, ty)):
                ch.append("%d,%d,%x" % (tx, ty, v))
        if ch:
            s += " t=" + ";".join(ch)
        print(s)


def main():
    a = sys.argv[1:]
    if a[0] == "gen":
        gen(int(a[1]) if len(a) > 1 else 1)
    else:
        proj = "3"
        if "-proj" in a:
            i = a.index("-proj")
            proj = a[i + 1]
        run(a[1], proj)


if __name__ == "__main__":
    main()
