# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate emulator cases for the path finder golden tests (crates/sim/src/path_maps/cases.txt).

    python -I tools/pathcases_gen.py > crates/sim/src/path_maps/cases.txt
"""
import os
import random

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPS = ["grid3", "maze3", "town4", "river5"]


def tiles(name):
    rows = {}
    for line in open(os.path.join(ROOT, "crates/sim/src/path_maps", name + ".txt")):
        p = line.split()
        if p and p[0] == "row":
            rows[int(p[1])] = p[2:]
    return rows


def main():
    rnd = random.Random(1998)
    n = 0
    for name in MAPS:
        rows = tiles(name)
        walk = [(x, y) for y, r in rows.items() for x, t in enumerate(r) if t[0] in "SB"]
        other = [(x, y) for y, r in rows.items() for x, t in enumerate(r) if t[0] not in "SB"]
        mf = "crates/sim/src/path_maps/%s.txt" % name

        def pos(pool):
            x, y = rnd.choice(pool)
            return "%d,%d,%d,%d" % (x, y, rnd.randrange(0, 96), rnd.randrange(0, 96))

        for k in range(14):
            a = pos(walk if k % 4 else other)
            b = pos(walk if k % 3 else other)
            print("%s_plan%d %s %x plan from=%s to=%s run=%d flag=%d" % (name, k, mf, rnd.randrange(1 << 31), a, b,
                                                                       k & 1, (k >> 1) & 1))
        for k in range(4):
            print("%s_snap%d %s %x snap pos=%s other=%s" % (name, k, mf, rnd.randrange(1 << 31), pos(other + walk), pos(walk)))
        for k in range(2):
            print("%s_spiral%d %s %x spiral pos=%s" % (name, k, mf, rnd.randrange(1 << 31), pos(other)))
            print("%s_pavsub%d %s %x pavsub pos=%s" % (name, k, mf, rnd.randrange(1 << 31), pos(walk)))
        for k in range(3):
            print("%s_leg%d %s %x leg from=%s to=%s run=0 flag=1 mode=%d" % (name, k, mf, rnd.randrange(1 << 31), pos(walk),
                                                                          pos(walk), k & 1))
    mf = "crates/sim/src/path_maps/river5.txt"
    for k, (a, b) in enumerate([("3,5,48,48", "20,20,48,48"), ("22,0,10,10", "1,24,80,80"), ("0,20,48,48", "24,4,48,48")]):
        print("river5_bridge%d %s %x bridge from=%s to=%s" % (k, mf, rnd.randrange(1 << 31), a, b))

# Hand-made cases appended by hand to cases.txt (buildings with doors, town4 types: door 0 = west 48, north 30):
#   town4_door0 .. town4_door3


def stop_cases():
    """Vehicle_find_stop cases (empty way-point queue): python -I tools/pathcases_gen.py stop"""
    rnd = random.Random(1999)
    k = 0
    for name in ["town4", "river5", "grid3"]:
        rows = tiles(name)
        streets = [(x, y) for y, r in rows.items() for x, t in enumerate(r) if t[0] != "#"]
        mf = "crates/sim/src/path_maps/%s.txt" % name
        for heading, tile in [(0, False), (4, False), (8, True), (12, False), (3, True), (5, False), (7, True), (9, True)]:
            x, y = rnd.choice(streets)
            extra = " tile=%d,%d" % rnd.choice(streets) if tile else ""
            print("stop%d %s %x stop pos=%d,%d,48,48 heading=%d dirs=16%s" % (k, mf, rnd.randrange(1 << 31), x, y, heading, extra))
            k += 1


if __name__ == "__main__":
    import sys
    stop_cases() if sys.argv[1:] == ["stop"] else main()
