# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 55 c: a detective (Detective_die 0x7450F0) / FBI leader (Leader_die 0x582820) killed while driving with his
squad (in car: vt +0xA4), on a state the port wrote (crates/sim/tests/run55_officer_car.rs, `scan_driving_officers`);
test `officer_car_golden`. As tools/officerdiereal.py, plus the entity list of the map tile (tile +0x20, linked
through the entity's +0x14, ids at +0x40) where the first member stood: 0x745305 / 0x582B77 unlink the new boss and
the promoted member from the map (0x712810).

    python -I tools/officercarcase.py spec crates/sim/tests/run55_officer_car/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 7 EmuSteps.java <game dir> <state .bin> <spec> Y<doors.bin> > emu.txt
    python -I tools/officercarcase.py golden crates/sim/tests/run55_officer_car/cases.txt emu.txt > crates/sim/tests/run55_officer_car/golden.txt

Case line: NAME boss=<id> k=12|14 seed=<hex> ids=<members, first = successor> at=<x>,<y> (the first member's tile).
Golden line: the officerdiereal.py line, then " tile=<ids head first>" (the people, class byte +0x0A >= 0x10, among
the first DEPTH entries; the car (0x0D) and the map objects of classes 1..3 are left out: the port keeps no such
objects in its lists).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import officerdiereal as od  # noqa: E402

DEPTH = 12


def chain(j):
    return "$T+20" + "*+14" * j


def spec(path):
    out = ["limit 120"]
    for name, kv in od.cases(path):
        k = int(kv["k"], 16)
        ids = kv["ids"].split(",")
        x, y = kv["at"].split(",")
        out += ["case " + name, "let D @%s" % kv["boss"], "tile T %s %s" % (x, y)]
        out += ["let o%d @%s" % (j, i) for j, i in enumerate(ids)]
        out += ["seed %s" % kv["seed"], "pre %s $D" % ("7450f0" if k == 0x12 else "582820"), "let n @%s" % ids[0],
                "w #%x $n 4" % od.NEWP, "func 664e30", "this g", "arg %s" % ids[0]]
        out += ["read $D+24 4", "read $D+a 1", "read $n+24 4", "read $n+a 1", "read $n+88 4", "read #%x 4" % od.NEWP]
        for j in range(len(ids)):
            out += ["read $o%d+24 4" % j, "read $o%d+a 1" % j, "read $o%d+88 4" % j]
        for j in range(DEPTH):
            out += ["read %s 4" % chain(j), "read %s*+40 4" % chain(j), "read %s*+a 1" % chain(j)]
        out.append("end")
    return "\n".join(out)


def u32(b):
    return b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24


def golden(cpath, epath):
    lines = [l.strip() for l in open(epath, encoding="utf-8", errors="replace") if l.startswith(("case ", "read "))]
    gi = 0
    out = []
    for name, kv in od.cases(cpath):
        head = lines[gi]
        assert head.startswith("case %s " % name) and "ok=true" in head, head
        seed = [t for t in head.split() if t.startswith("seed=")][0][5:]
        n = len(kv["ids"].split(","))
        m = 6 + 3 * n
        r = [od.num(l) for l in lines[gi + 1: gi + 1 + m + 3 * DEPTH]]
        gi += 1 + m + 3 * DEPTH
        new = r[5]
        s = "%s seed=%s boss=%d/%d new=%d/%d/%d" % (name, seed, od.life(r[0]), r[1][0], od.life(r[2]), r[3][0], int(r[4] == [0, 0, 0, 0]))
        for j in range(n):
            a, c, bo = r[6 + 3 * j: 9 + 3 * j]
            s += " m%d=%d/%d" % (j, od.life(a), c[0]) + ("" if j == 0 else "/%d" % int(bo == new))
        tile = []
        for j in range(DEPTH):
            if u32(r[m + 3 * j]) == 0:
                break
            if r[m + 3 * j + 2][0] >= 0x10:
                tile.append("%x" % u32(r[m + 3 * j + 1]))
        out.append(s + " tile=" + ",".join(tile))
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
    else:
        print(golden(sys.argv[2], sys.argv[3]))
