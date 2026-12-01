# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for a detective (Detective_die 0x7450F0) / FBI leader (Leader_die 0x582820) death on the real save
"Week 25.011" (run 38 D; EmuSteps.java), test crates/sim/tests/run38_officer_die_real.rs
(`sim::tick::officer_die::die`).

    python -I tools/officerdiereal.py spec crates/sim/tests/run38_officer_die/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 7 EmuSteps.java <game dir> <save .bin> <spec> Y<doors.bin> fast > emu.txt
    python -I tools/officerdiereal.py golden crates/sim/tests/run38_officer_die/cases.txt emu.txt > crates/sim/tests/run38_officer_die/golden.txt

Case line: NAME boss=<id> k=12|14 sq=<id>,..|- seed=<hex> ids=<id>,..  (k = class of the boss: 0x12 detective, 0x14 FBI
leader). The listed `sq` agents are appended to the leader's squad +0x94 (List_append_unique 0x45CF70, a pointer to the
value) with +0x88 = leader; a detective's squad is the one in the save. Then the seed is set and the die slot called
as `pre` (draws not counted: the seed after tells), and the successor looked up by id (0x664E30 on the first id).
Golden line: NAME seed=<hex> boss=<life>/<class> new=<life>/<class>/<boss is 0> m<i>=<life>/<class>/<boss is new>
(i = 0: the retired old object of the first member, boss not given).
"""
import sys

ITEM, NEWP = 0x30200000, 0x30300000


def cases(path):
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        p = line.split()
        yield p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 120"]
    for name, kv in cases(path):
        k = int(kv["k"], 16)
        ids = kv["ids"].split(",")
        out += ["case " + name, "let D @%s" % kv["boss"]]
        if kv["sq"] != "-":
            for i, m in enumerate(kv["sq"].split(",")):
                out += ["w #%x @%s 4" % (ITEM + 0x10 * i, m), "pre 45cf70 $D+94 #%x" % (ITEM + 0x10 * i), "w @%s+88 $D 4" % m]
        out += ["let o%d @%s" % (j, i) for j, i in enumerate(ids)]
        out += ["seed %s" % kv["seed"], "pre %s $D" % ("7450f0" if k == 0x12 else "582820"), "let n @%s" % ids[0],
                "w #%x $n 4" % NEWP, "func 664e30", "this g", "arg %s" % ids[0]]
        out += ["read $D+24 4", "read $D+a 1", "read $n+24 4", "read $n+a 1", "read $n+88 4", "read #%x 4" % NEWP]
        for j in range(len(ids)):
            out += ["read $o%d+24 4" % j, "read $o%d+a 1" % j, "read $o%d+88 4" % j]
        out.append("end")
    return "\n".join(out)


def num(line):
    b = [int(x) for x in line.rsplit(" = ", 1)[1].split()]
    return b


def life(b):
    return (b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24) >> 27 & 7


def golden(cpath, epath):
    lines = [l.strip() for l in open(epath, encoding="utf-8", errors="replace") if l.startswith(("case ", "read "))]
    gi = 0
    out = []
    for name, kv in cases(cpath):
        head = lines[gi]
        assert head.startswith("case %s " % name) and "ok=true" in head, head
        seed = [t for t in head.split() if t.startswith("seed=")][0][5:]
        n = len(kv["ids"].split(","))
        r = [num(l) for l in lines[gi + 1: gi + 1 + 6 + 3 * n]]
        gi += 1 + 6 + 3 * n
        new = r[5]
        s = "%s seed=%s boss=%d/%d new=%d/%d/%d" % (name, seed, life(r[0]), r[1][0], life(r[2]), r[3][0], int(r[4] == [0, 0, 0, 0]))
        for j in range(n):
            a, c, bo = r[6 + 3 * j: 9 + 3 * j]
            s += " m%d=%d/%d" % (j, life(a), c[0]) + ("" if j == 0 else "/%d" % int(bo == new))
        out.append(s)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
    else:
        print(golden(sys.argv[2], sys.argv[3]))
