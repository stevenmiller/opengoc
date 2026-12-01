# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate emulator cases for the vehicle router golden tests (crates/sim/tests/route_cases/cases.txt).

    python -I tools/routecases_gen.py [seed] [count-scale] > crates/sim/tests/route_cases/cases.txt

Needs the map dumps of re/dumps/route_maps (see tools/routecase.py). Ends and directions as
Vehicle_set_destination 0x618360 makes them: a road tile with the lane sub-tile of its kerb kind, the direction
of its lane (kinds 0/8 south, 1/9 north, 2/10 west, 3/11 east), the destination a kerb lane spot.
"""
import os
import random
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LANE = {0: (0x48, 0x18, 0, 1), 1: (0x18, 0x48, 0, -1), 2: (0x48, 0x48, -1, 0), 3: (0x18, 0x18, 1, 0)}


def tiles(stem):
    rows = {}
    for line in open(os.path.join(ROOT, "re", "dumps", "route_maps", stem + ".txt")):
        p = line.split()
        if p and p[0] == "row":
            rows[int(p[1])] = p[2:]
    road = []
    for y, r in rows.items():
        for x, t in enumerate(r):
            if t[0] in "RB":
                k = int(t.split(":")[0][1:], 16)
                road.append((x, y, k))
    return road


def end(rnd, road, ys, kerb=True):
    while True:
        x, y, k = rnd.choice(road)
        if not ys(y):
            continue
        base = k & ~8 if k < 16 else None
        if base in LANE:
            sx, sy, dx, dy = LANE[base]
            return "%d,%d,%d,%d" % (x, y, sx, sy), dx, dy
        if not kerb:
            return "%d,%d,%d,%d" % (x, y, rnd.choice([0x18, 0x48]), rnd.choice([0x18, 0x48])), 0, 0


def main():
    seed = int(sys.argv[1]) if len(sys.argv) > 1 else 1998
    scale = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    rnd = random.Random(seed)
    north = lambda y: y < 62
    south = lambda y: y > 117
    river = lambda y: 62 <= y <= 117
    anywhere = lambda y: True
    n = 0
    for stem in ["week25", "sadasd"]:
        road = tiles(stem)
        groups = [("far", north, north, 10), ("far", south, south, 10), ("near", river, anywhere, 8),
                  ("near", north, river, 6), ("cross", north, south, 8), ("cross", south, north, 8),
                  ("any", anywhere, anywhere, 10)]
        for tag, ya, yb, k in groups:
            for _ in range(k * scale):
                a, dx, dy = end(rnd, road, ya, kerb=rnd.random() < 0.85)
                b, _, _ = end(rnd, road, yb)
                if rnd.random() < 0.15:
                    dx = dy = 0
                print("r%s_%s%d %s %x route from=%s to=%s kind=0 dx=%d dy=%d" % (stem[:2], tag, n, stem, rnd.randrange(1 << 31), a, b, dx, dy))
                n += 1
        for _ in range(8 * scale):
            a, dx, dy = end(rnd, road, north if rnd.random() < 0.5 else south)
            b, _, _ = end(rnd, road, anywhere)
            print("m%s_%d %s %x main from=%s to=%s kind=%d dx=%d dy=%d" % (stem[:2], n, stem, rnd.randrange(1 << 31), a, b, rnd.choice([0, 0, 3]), dx, dy))
            n += 1
        for _ in range(6 * scale):
            a, dx, dy = end(rnd, road, anywhere)
            b, _, _ = end(rnd, road, anywhere)
            print("s%s_%d %s %x slow from=%s to=%s dx=%d dy=%d f=%d" % (stem[:2], n, stem, rnd.randrange(1 << 31), a, b, dx, dy, rnd.choice([0, 1])))
            n += 1
        for _ in range(6 * scale):
            a, _, _ = end(rnd, road, north if rnd.random() < 0.5 else south, kerb=False)
            b, _, _ = end(rnd, road, anywhere, kerb=False)
            print("b%s_%d %s %x bridge from=%s to=%s" % (stem[:2], n, stem, rnd.randrange(1 << 31), a, b))
            n += 1
        for _ in range(10 * scale):
            a, _, _ = end(rnd, road, anywhere, kerb=False)
            b, _, _ = end(rnd, road, anywhere, kerb=False)
            d = rnd.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])
            print("p%s_%d %s %x probe from=%s to=%s dx=%d dy=%d f=%d" % (stem[:2], n, stem, rnd.randrange(1 << 31), a, b, d[0], d[1], rnd.choice([0, 1, 1])))
            n += 1


def stop_cases(golden, cases, seed=1999):
    """Vehicle_find_stop cases whose way-point queues are the original's routes of the golden file:
    python -I tools/routecases_gen.py stop <golden> <cases>"""
    rnd = random.Random(seed)
    args = {}
    for line in open(cases):
        p = line.split()
        if p and p[3] == "route":
            args[p[0]] = (p[1], dict(a.split("=", 1) for a in p[4:]))
    n = 0
    for line in open(golden):
        p = line.split()
        if not p or p[0] not in args or not any(w.startswith("wps=") for w in p):
            continue
        wps = [w for w in p if w.startswith("wps=")][0][4:].split(";")
        if len(wps) > 40:
            continue
        stem, kv = args[p[0]]
        x, y = kv["from"].split(",")[:2]
        heading = rnd.choice([0, 4, 8, 12, 2, 6])
        f158 = rnd.choice([0, 0, 0x08, 0x18, 0x20, 0x60, 0x78])
        pre = ";".join(wps)
        if rnd.random() < 0.15:
            pre = "1,%s,%s,24,24,10,0,0,0;" % (x, y) + pre
        print("st_%d %s %x stop from=%s to=%s heading=%d dirs=16 tile=%s,%s f158=%d a4=%d pre=%s" % (
            n, stem, rnd.randrange(1 << 31), kv["from"], kv["to"], heading, x, y, f158, rnd.choice([0, 0, 1]), pre))
        n += 1


def dest_cases(seed=2000, count=40):
    """Vehicle_set_destination 0x618360 cases (away from the river, so that no case runs into GR3):
    python -I tools/routecases_gen.py dest [seed] [count]"""
    rnd = random.Random(seed)
    far = lambda y: y < 60 or y > 120
    n = 0
    for stem in ["week25", "sadasd"]:
        road = tiles(stem)
        for _ in range(count // 2):
            a, dx, dy = end(rnd, road, far, kerb=rnd.random() < 0.8)
            b, _, _ = end(rnd, road, far, kerb=rnd.random() < 0.7)
            ax, ay = a.split(",")[:2]
            if rnd.random() < 0.08:
                b = "%s,%s,24,72" % (ax, ay)
            old, _, _ = end(rnd, road, far)
            extra = ""
            r = rnd.random()
            if r < 0.25:  # a straight way-point ahead (its direction is taken)
                d = rnd.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])
                extra = " pre=0,%d,%d,24,72,0,0,%d,%d" % (int(ax) + 3 * d[0], int(ay) + 3 * d[1], d[0], d[1])
            elif r < 0.45:  # leading kind-1 way-points (kept), then a straight one
                d = rnd.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])
                extra = " pre=1,%s,%s,24,24,%d,0,0,0;1,-1,-1,48,48,0,0,0,0;0,%d,%d,72,24,0,0,%d,%d" % (
                    ax, ay, rnd.choice([2, 4, 5, 10]), int(ax) + 4 * d[0], int(ay) + 4 * d[1], d[0], d[1])
            elif r < 0.55:  # only kind-1 way-points
                extra = " pre=1,%s,%s,24,24,5,0,0,0" % (ax, ay)
            heading = rnd.choice([0, 4, 8, 12, 0, 4, 8, 12, 2, 7])
            print("d%s_%d %s %x dest from=%s to=%s heading=%d dirs=16 f158=%d f54=%d old=%s%s" % (
                stem[:2], n, stem, rnd.randrange(1 << 31), a, b, heading, rnd.choice([0, 0, 0x08, 0x20, 0x18]),
                rnd.choice([0, 4]), old, extra))
            n += 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["stop"]:
        stop_cases(sys.argv[2], sys.argv[3])
    elif sys.argv[1:2] == ["dest"]:
        dest_cases(*(int(v) for v in sys.argv[2:4]))
    else:
        main()
