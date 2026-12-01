# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for `Gangster_die` 0x4C7700 with a fabricated squad, on the real save "Week 25.011"
(crates/sim/tests/gangster_die_golden.rs). The save's gangsters have no squads, so hoods are appended to his list
+0x114 (List_append_unique 0x435ED0, as tools/drivecases.py) and get him as leader +0xBC.

    python -I tools/diecases.py gen > crates/sim/tests/gangster_die_cases/cases.txt
    python -I tools/diecases.py spec crates/sim/tests/gangster_die_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 12 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/diecases.py golden emu.txt > crates/sim/tests/gangster_die_cases/golden.txt

Case line: NAME me=<id> squad=<id,...|-> dead=<index list of members with life state 1 (+0x27 = 8)|-> seed=<hex>
Reads: his +0x154, list +0x114 (0x10 bytes), lieutenant +0xC0; per member (by id lookup): the first 0x10 bytes, +0x24,
+0xBC, +0x154, +0x54, list +0x114 (0x10 bytes); the lieutenant's lists +0x1A0 / +0x1C0 (0x10 bytes each).
"""
import random
import sys

ITEM = 0x30001000
CASES = [
    (0x19D1, [0x16CE, 0x14D2], []),
    (0x12B3, [0x1A7C], []),
    (0x1316, [0x15E6, 0x16CE], []),
    (0x19D1, [0x16CE, 0x14D2], [0]),
    (0x1316, [0x15E6], [0]),
    (0x12B3, [], []),
    (0x1316, [0x1A7C, 0x14D2, 0x15E6], [0, 1]),
]


def gen():
    rng = random.Random(0x4C7700)
    out = []
    for k, (me, squad, dead) in enumerate(CASES):
        out.append("die_%d me=%x squad=%s dead=%s seed=%x" % (
            k, me, ",".join("%x" % s for s in squad) or "-", ",".join(map(str, dead)) or "-", rng.randrange(1 << 31)))
    return "\n".join(out)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let me @%s" % kv["me"]]
        squad = [] if kv["squad"] == "-" else kv["squad"].split(",")
        dead = [] if kv["dead"] == "-" else [int(x) for x in kv["dead"].split(",")]
        for i, s in enumerate(squad):
            out += ["w #%x @%s 4" % (ITEM, s), "readpre #%x 4" % ITEM, "pre 435ed0 $me+114 #%x" % ITEM,
                    "w @%s+bc $me 4" % s, "readpre @%s+24 4" % s, "readpre @%s+0 16" % s]
            if i in dead:
                out.append("w @%s+27 8 1" % s)
        if "w48" in kv:
            # run 36 F (copy cases): the members' pending sender +0x48 (an object) and civilian flag word +0x64
            for s in squad:
                out += ["w @%s+48 @%s 4" % (s, kv["w48"]), "readpre @%s+48 4" % s, "readpre @%s+64 4" % s]
        if "f64" in kv:
            for s in squad:
                out += ["w @%s+64 %s 4" % (s, kv["f64"]), "readpre @%s+64 4" % s]
        out += ["readpre $me+114 16", "readpre $me+c0 4", "readpre $me+154 4"]
        out += ["seed %s" % kv["seed"], "func 4c7700", "this $me"]
        out += ["read $me+154 4", "read $me+114 16", "read $me+c0 4", "read $me+150 1"]
        for s in squad:
            for off, n in ((0, 16), (0x24, 4), (0xbc, 4), (0x154, 4), (0x54, 4), (0x114, 16), (0x150, 1), (0x48, 4), (0x64, 4)):
                out.append("read @%s+%x %d" % (s, off, n))
            # the leader through his +0xBC (a promoted successor is a new 0x1C object at a new address)
            for off, n in ((0, 16), (0x24, 4), (0xbc, 4), (0x154, 4), (0x114, 16), (0x150, 1), (0x48, 4), (0x64, 4)):
                out.append("read @%s+bc*+%x %d" % (s, off, n))
        out += ["read $me+c0*+1a0 16", "read $me+c0*+1c0 16"]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "gencopy":
        # run 36 F: successor copies with a pending sender +0x48 and civilian flag words +0x64
        rng = random.Random(0x5DC5C0)
        out = []
        for k, (me, squad, dead) in enumerate([(0x12B3, [0x1A7C, 0x14D2], [0]), (0x1316, [0x15E6, 0x16CE], [0]),
                                               (0x19D1, [0x16CE, 0x14D2, 0x1659], [0, 1]), (0x1316, [0x1A7C], [0])]):
            for f64 in ("0", "ffffffff", "1e001", "12345", "80018"):
                out.append("dc_%d me=%x squad=%s dead=%s seed=%x w48=%x f64=%s" % (
                    len(out), me, ",".join("%x" % s for s in squad), ",".join(map(str, dead)), rng.randrange(1 << 31),
                    0x12AE, f64))
        print("\n".join(out))
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
