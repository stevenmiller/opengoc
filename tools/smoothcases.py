# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for GoalList_smooth 0x563670 (sim::tick::goals::list, docs/systems/behaviour.md section 12).

    python -I tools/smoothcases.py spec <out spec>          write the EmuMap spec
    python -I tools/smoothcases.py gold <EmuMap output>     print the Rust golden table (goal_list_gold.rs)

Run:  tools\\ghidra.ps1 -Proj 4 EmuMap.java <game dir> <spec>  > out.txt

Memory: goal list object at LIST (+4 count, +8 head, +0xC tail), goals at GOALS + k*0x40 (vtable GVT, slot 0 =
the 1-argument stub 0x40101E as destructor), the start position at START, the goal pool's free list 0x79D598 ->
four zeroed records at POOL + k*0x40.
"""
import random
import sys

LIST, GOALS, START, POOL, GVT = 0x23100054, 0x23200000, 0x20000000, 0x23600000, 0x24100000
S1 = 0x40101E


def w(out, addr, val, size):
    out.append("w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size))


CASES = []  # (name, start (x, y, sx, sy), recs [(flag, kind, dx, dy, x, y, sx, sy, run, look)])


def walk(flag, dx, dy, tot, run=0, look=0):
    x, sx = divmod(tot[0], 96)
    y, sy = divmod(tot[1], 96)
    return (flag, 2, dx, dy, x, y, sx, sy, run, look)


def path(rng, start, n, diag=0.0, back=False):
    """A planner-like path: straight legs along alternating axes (sometimes the same axis twice)."""
    tot = [start[0] * 96 + start[2], start[1] * 96 + start[3]]
    recs = []
    axis = rng.randrange(2)
    for _ in range(n):
        if rng.random() < 0.25:
            axis ^= 0  # same axis again
        else:
            axis ^= 1
        sign = rng.choice((-1, 1))
        length = rng.choice((rng.randrange(1, 9), rng.randrange(9, 40), rng.randrange(40, 400)))
        if rng.random() < diag:
            dx, dy = rng.choice((-1, 1)), rng.choice((-1, 1))
            tot[0] += dx * length
            tot[1] += dy * length
        else:
            dx, dy = (sign, 0) if axis == 0 else (0, sign)
            tot[0] += dx * length
            tot[1] += dy * length
        recs.append(walk(0, dx, dy, tot, run=rng.randrange(2), look=rng.randrange(2)))
    return recs


def define():
    rng = random.Random(0x563670)
    st = (10, 10, 48, 48)
    t = lambda x, y: (x * 96 + 48, y * 96 + 48)
    # hand-made
    CASES.append(("one", st, [walk(0, 1, 0, t(12, 10))]))
    CASES.append(("corner_long", st, [walk(0, 1, 0, t(13, 10)), walk(0, 0, 1, t(13, 14), run=1)]))
    CASES.append(("corner_long_yx", st, [walk(0, 0, -1, t(10, 7)), walk(0, -1, 0, t(6, 7), run=1)]))
    CASES.append(("corner_short_b", st, [walk(0, 1, 0, t(13, 10)), walk(0, 0, 1, (13 * 96 + 48, 10 * 96 + 53))]))
    CASES.append(("corner_short_a", st, [walk(0, 1, 0, (10 * 96 + 53, 10 * 96 + 48)), walk(0, 0, 1, (10 * 96 + 53, 13 * 96 + 48))]))
    CASES.append(("corner_both_short", st, [walk(0, 1, 0, (10 * 96 + 53, 10 * 96 + 48)), walk(0, 0, 1, (10 * 96 + 53, 10 * 96 + 52))]))
    CASES.append(("corner_short_b_yx", st, [walk(0, 0, 1, t(10, 13)), walk(0, -1, 0, (10 * 96 + 41, 13 * 96 + 48))]))
    CASES.append(("corner_short_a_yx", st, [walk(0, 0, 1, (10 * 96 + 48, 10 * 96 + 50)), walk(0, -1, 0, (8 * 96, 10 * 96 + 50))]))
    CASES.append(("merge_same", st, [walk(0, 1, 0, t(12, 10)), walk(0, 1, 0, t(15, 10)), walk(0, 0, 1, t(15, 12))]))
    CASES.append(("dup", st, [walk(0, 1, 0, t(12, 10)), walk(0, 1, 0, t(12, 10)), walk(0, 0, 1, t(12, 12))]))
    CASES.append(("null_dest", st, [walk(0, 1, 0, t(12, 10)), (0, 2, 1, 0, -1, -1, 48, 48, 0, 0), walk(0, 0, 1, t(12, 13))]))
    CASES.append(("null_dir_skip", st, [(0, 2, 0, 0, 11, 10, 48, 48, 0, 0), (0, 2, 0, 0, 12, 10, 48, 48, 0, 0),
                                        walk(0, 0, 1, t(10, 13)), (0, 2, 0, 0, 3, 3, 3, 3, 0, 0)]))
    CASES.append(("flagged", st, [walk(2, 1, 0, t(13, 10)), walk(0, 0, 1, t(13, 14))]))
    CASES.append(("stop_between", st, [walk(0, 1, 0, t(13, 10)), (0, 1, 0, 0, 5, 0, 0, 0, 0, 0), walk(0, 0, 1, t(13, 14))]))
    CASES.append(("diag", st, [walk(0, 1, 1, t(13, 13)), walk(0, 0, 1, t(13, 16)), walk(0, 1, 0, t(17, 16))]))
    CASES.append(("staircase", st, [walk(0, 1, 0, t(11, 10)), walk(0, 0, 1, t(11, 11)), walk(0, 1, 0, t(12, 11)),
                                     walk(0, 0, 1, t(12, 12)), walk(0, 1, 0, t(13, 12))]))
    CASES.append(("edge_sub", (0, 0, 2, 2), [walk(0, 1, 0, (0 * 96 + 90, 2)), walk(0, 0, 1, (90, 300)), walk(0, -1, 0, (3, 300))]))
    # random planner-like paths
    for k in range(40):
        s = (rng.randrange(5, 40), rng.randrange(5, 40), rng.randrange(96), rng.randrange(96))
        CASES.append(("rand%d" % k, s, path(rng, s, rng.randrange(2, 8), diag=0.1 if k % 4 == 0 else 0.0)))


def spec(out):
    for name, st, recs in CASES:
        out.append("case %s" % name)
        out.append("func 563670")
        out.append("this %x" % LIST)
        out.append("arg %x" % START)
        out.append("stub %x:4:0" % S1)
        w(out, GVT, S1, 4)
        w(out, START, st[0], 2)
        w(out, START + 2, st[1], 2)
        w(out, START + 4, st[2], 1)
        w(out, START + 5, st[3], 1)
        for k in range(4):
            w(out, POOL + k * 0x40 + 0x20, POOL + (k + 1) * 0x40 if k < 3 else 0, 4)
        w(out, 0x79D598, POOL, 4)
        addrs = [GOALS + k * 0x40 for k in range(len(recs))]
        prev = 0
        for k, r in enumerate(recs):
            a = addrs[k]
            w(out, a, GVT, 4)
            w(out, a + 4, r[0], 1)
            w(out, a + 5, r[1], 1)
            w(out, a + 8, r[2], 1)
            w(out, a + 9, r[3], 1)
            w(out, a + 0xA, r[4], 2)
            w(out, a + 0xC, r[5], 2)
            w(out, a + 0xE, r[6], 1)
            w(out, a + 0xF, r[7], 1)
            w(out, a + 0x10, r[8], 1)
            w(out, a + 0x11, r[9], 1)
            w(out, a + 0x20, addrs[k + 1] if k + 1 < len(recs) else 0, 4)
            w(out, a + 0x24, prev, 4)
            prev = a
        w(out, LIST + 4, len(recs), 2)
        w(out, LIST + 8, addrs[0], 4)
        w(out, LIST + 0xC, addrs[-1], 4)
        out.append("goals %x" % LIST)
        out.append("end")


def gold(path_):
    res = {}
    cur = None
    for line in open(path_, encoding="utf-8-sig", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            cur = res.setdefault(p[1], {"goals": []})
        elif cur is None:
            continue
        elif p[0] == "returned":
            cur["ok"] = p[1] == "true"
        elif p[0] == "count":
            cur["count"] = int(p[1])
        elif p[0] == "goal":
            v = [int(x) for x in p[1:]]
            # flag kind dx dy x y sx sy run look (signed bytes printed)
            cur["goals"].append((v[0] & 0xFF, v[1] & 0xFF, v[2], v[3], v[4], v[5], v[6], v[7], v[8] & 0xFF, v[9] & 0xFF))
    o = ["// Generated by tools/smoothcases.py gold (EmuMap on the original GoalList_smooth 0x563670); do not edit.",
         "const GOLD_SMOOTH: &[GoldSmooth] = &["]

    def recs(rs):
        return "&[" + ", ".join("(%d, %d, %d, %d, %d, %d, %d, %d, %d, %d)" % r for r in rs) + "]"

    def sb(v):
        return v - 256 if v > 127 else v

    for name, st, rs in CASES:
        c = res[name]
        assert c.get("ok"), name
        assert c["count"] == len(c["goals"]), name
        rs2 = [(a, b, c_, d, e, f, sb(g), sb(h), i, j) for (a, b, c_, d, e, f, g, h, i, j) in rs]
        o.append("    GoldSmooth { name: \"%s\", start: (%d, %d, %d, %d), goals: %s, out: %s }," % (
            name, st[0], st[1], sb(st[2]), sb(st[3]), recs(rs2), recs(c["goals"])))
    o.append("];")
    return "\n".join(o)


if __name__ == "__main__":
    define()
    if sys.argv[1] == "spec":
        out = []
        spec(out)
        open(sys.argv[2], "w").write("\n".join(out) + "\n")
    else:
        print(gold(sys.argv[2]))
