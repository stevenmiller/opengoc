# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 K3: `Civilian_week` 0x5D1EC0 on people with goals (crates/sim/tests/run35_civweek.rs), EmuMarker on the
kept file of the fourth played week of Week 25.011 (`r35k3_w6_Week 25.011.bin`, crates/sim/tests/run35_week6.rs).

    python -I tools/civweekcase.py spec 8cd 1356 > civ.spec
    tools\emustream.ps1 -Proj 12 -Out civ.out -ScriptDir <frozen scripts> re\original \
        "re\extract\state\r35k3_w6_Week 25.011.bin" civ.spec Yre\notes\doors_r20.bin trig pc53
    python -I tools/civweekcase.py golden civ.out > crates/sim/tests/run35_civweek/week25_w6.txt

Per id: "civ <id> seed=<seed after> goals=<route +0x58> f=<route flags +0x0C bits 10-14> at=<x>,<y>".
"""
import sys


def spec(ids):
    out = []
    for i in ids:
        out += ["case c%s" % i, "nodraws", "seed 12345678", "func 5d1ec0", "this @%s" % i,
                "read #9008e4 4", "read @%s+54*+58 2" % i, "read @%s+54*+c 4" % i, "read @%s+4 4" % i, "end"]
    return "\n".join(out)


def golden(path):
    out, cur, r = [], None, []
    le = lambda b: sum(v << (8 * k) for k, v in enumerate(b))
    for ln in open(path, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "case" and t[1].startswith("c"):
            cur, r = t[1][1:], []
        elif t[0] == "read" and cur:
            r.append([int(x) for x in t[3:]])
            if len(r) == 4:
                x, y = le(r[3][:2]), le(r[3][2:])
                x, y = (x - 0x10000 if x >= 0x8000 else x), (y - 0x10000 if y >= 0x8000 else y)
                out.append("civ %s seed=%08x goals=%d f=%x at=%d,%d" % (cur, le(r[0]), le(r[1]), (le(r[2]) >> 10) & 0x1F, x, y))
    sys.stdout.reconfigure(newline=chr(10))
    print("\n".join(out))


if __name__ == "__main__":
    a = sys.argv[1:]
    print(spec(a[1:])) if a[0] == "spec" else golden(a[1])
