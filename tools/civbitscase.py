# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 K4: `Civilian_week` 0x5D1EC0 and the bits 17 / 18 of the flag word `+0x64` (crates/sim/tests/
run35_civbits.rs), EmuMarker on the kept file of the fourth played week of Week 25.011 (`r35k3_w6_Week 25.011.bin`).

    python -I tools/civbitscase.py spec 8cb 1356 8a8 > civ.spec
    python -I tools/weekchain.py ... (or tools\emustream.ps1 -Proj 12 -Out civ.out -ScriptDir <frozen scripts>
        re\original "re\extract\state\r35k3_w6_Week 25.011.bin" civ.spec Yre\notes\doors_r20.bin trig pc53)
    python -I tools/civbitscase.py golden civ.out > crates/sim/tests/run35_civbits/week25_w6.txt

Per id: "civ <id> pre=<+0x64 before> post=<+0x64 after> seed=<seed after> at=<x>,<y>" (flag words masked to the
saved bits 0x3FFF7F).
"""
import sys

SAVED = 0x003FFF7F


def spec(ids):
    out = []
    for i in ids:
        out += ["case c%s" % i, "nodraws", "seed 12345678", "readpre @%s+64 4" % i, "func 5d1ec0", "this @%s" % i,
                "read #9008e4 4", "read @%s+64 4" % i, "read @%s+4 4" % i, "end"]
    return "\n".join(out)


def golden(path):
    out, cur, r, pre = [], None, [], 0
    le = lambda b: sum(v << (8 * k) for k, v in enumerate(b))
    for ln in open(path, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "pre" and t[1].endswith("+64"):
            pre = le([int(x) for x in t[3:7]])
            cur, r = t[1][1:].split("+")[0], []
        elif t[0] == "read" and cur:
            r.append([int(x) for x in t[3:]])
            if len(r) == 3:
                x, y = le(r[2][:2]), le(r[2][2:])
                x, y = (x - 0x10000 if x >= 0x8000 else x), (y - 0x10000 if y >= 0x8000 else y)
                out.append("civ %s pre=%x post=%x seed=%08x at=%d,%d" % (cur, pre & SAVED, le(r[1]) & SAVED, le(r[0]), x, y))
                cur = None
    sys.stdout.reconfigure(newline=chr(10))
    print("\n".join(out))


if __name__ == "__main__":
    a = sys.argv[1:]
    print(spec(a[1:])) if a[0] == "spec" else golden(a[1])
