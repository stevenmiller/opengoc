# SPDX-License-Identifier: GPL-3.0-or-later
"""Cases for `Vehicle_go_to` 0x617010 on a car that already drives (run 20, piece O): routecase.py func `gotoq`.

    python -I tools/gotocase.py > crates/sim/tests/route_cases/goto_cases.txt

The car stands at the start of a route the original made (the `dest` cases of route_cases/cases.txt and their
golden way-points), its stop `+0x12C` at the route's end (tile +0x2C marked 0x40 / 0x60), and is sent to a new
place. Variants: plain (queue of straight / corner way-points), a kind-2 way-point in front, a kind-1 one in front
(nothing happens), plan kind 4 (first way-point dropped, the place overwritten), `+0x158` / `+0x54` bit 1 (nothing),
a tile that is no drive tile (`+0x60` bit 6), an empty queue with a plan. The `stop=` key (the new stop's tile, read
back) is filled in by a first emulator run: `python -I tools/gotocase.py --stops <golden of the first run>`.
"""
import os
import random
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RC = os.path.join(ROOT, "crates", "sim", "tests", "route_cases")


def load_map(stem):
    rows = {}
    for line in open(os.path.join(ROOT, "re", "dumps", "route_maps", stem + ".txt")):
        p = line.split()
        if p and p[0] == "row":
            rows[int(p[1])] = p[2:]
    return rows


def street_kind(rows, x, y):
    t = rows[y][x]
    if t.startswith("#"):
        return None
    return int(t.split(":")[0][1:], 16)


def main():
    stops = {}
    if "--stops" in sys.argv:
        for line in open(sys.argv[sys.argv.index("--stops") + 1]):
            p = line.split()
            if not p:
                continue
            r = [t[2:] for t in p if t.startswith("r=")]
            b = bytes.fromhex(r[1])
            x, y = int.from_bytes(b[0:2], "little", signed=True), int.from_bytes(b[2:4], "little", signed=True)
            stops[p[0]] = "%d,%d" % (x, y)
    golden = {}
    for line in open(os.path.join(RC, "golden.txt")):
        p = line.split()
        if p and "wps=" in line:
            golden[p[0]] = (p, line.split("wps=")[1].split()[0])
    rnd = random.Random(20201029)
    maps = {}
    out = ["# run 20 piece O: Vehicle_go_to 0x617010 on a driving car (tools/gotocase.py; routecase.py func gotoq)"]
    n = 0
    lines = [l for l in open(os.path.join(RC, "cases.txt"))]
    # second batch: the car near the end of the route (at the end of the last straight run but one, the rest of the
    # route as its queue): the walk often finds no spot there and the spiral runs (queue cleared, +0x4F = 1)
    for line in lines + ["TAIL " + l for l in lines]:
        tail = line.startswith("TAIL ")
        line = line[5:] if tail else line
        p = line.split("#")[0].split()
        if len(p) < 4 or p[3] != "dest" or p[0] not in golden:
            continue
        name, stem = p[0], p[1]
        kv = dict(a.split("=", 1) for a in p[4:])
        g, wps = golden[name]
        end = [t[4:] for t in g if t.startswith("pos=")][0]
        if stem not in maps:
            maps[stem] = load_map(stem)
        rows = maps[stem]
        h, w = len(rows), len(rows[0])
        f54 = int(kv.get("f54", "0"), 0)
        oldf = 0x60 if f54 & 4 else 0x40
        fx, fy = (int(v) for v in kv["from"].split(",")[:2])
        while True:
            tx, ty = rnd.randrange(8, w - 8), rnd.randrange(8, h - 8)
            if street_kind(rows, tx, ty) is not None:
                break
        to = "%d,%d,%d,%d" % (tx, ty, rnd.choice([0x18, 0x30, 0x48]), rnd.choice([0x18, 0x30, 0x48]))
        variant = ["plain", "plain", "plain", "k2", "k1", "plan4", "b158", "b54", "nodrive", "empty"][n % 10]
        pre, extra = wps, ""
        f158 = int(kv.get("f158", "0"), 0)
        tile = None
        if tail:
            wl = wps.split(";")
            k0 = [i for i, x in enumerate(wl) if x.startswith("0,")]
            if len(k0) < 2:
                continue
            v = wl[k0[-2]].split(",")
            kv["from"] = ",".join(v[1:5])
            fx, fy = int(v[1]), int(v[2])
            kv["heading"] = str({(1, 0): 4, (-1, 0): 12, (0, 1): 8, (0, -1): 0}.get((int(v[7]), int(v[8])), 0))
            pre = ";".join(wl[k0[-2] + 1:])
            variant = ["plain", "plain", "k2", "plain", "empty"][n % 5]
        if variant == "k2":
            pre = "2,%d,%d,%s,1,0,0,0;" % (fx, fy, ",".join(kv["from"].split(",")[2:])) + wps
        elif variant == "k1":
            pre = "1,-1,-1,48,48,3,0,0,0;" + wps
        elif variant == "plan4":
            extra = " plan=4"
        elif variant == "b158":
            f158 |= 2
        elif variant == "b54":
            f54 |= 2
        elif variant == "nodrive":
            cands = [(x, y) for y in range(8, h - 8) for x in range(8, w - 8)
                     if street_kind(rows, x, y) is not None and street_kind(rows, x, y) not in (0, 1, 2, 3, 8, 9, 10, 11, 0x36)]
            tile = "%d,%d" % rnd.choice(cands)
        elif variant == "empty":
            pre = ""
        seed = "%x" % rnd.getrandbits(31)
        c = "go%d %s %s gotoq from=%s to=%s heading=%s f158=%d f54=%d f60=0 old=%s oldf=%x state=%d" % (
            n, stem, seed, kv["from"], to, kv.get("heading", "0"), f158, f54, end, oldf, rnd.choice([0, 1, 4]))
        if pre:
            c += " pre=" + pre
        if tile:
            c += " tile=" + tile
        c += extra
        if ("go%d" % n) in stops:
            c += " stop=" + stops["go%d" % n]
        out.append(c)
        n += 1
    print("\n".join(out))


if __name__ == "__main__":
    main()
