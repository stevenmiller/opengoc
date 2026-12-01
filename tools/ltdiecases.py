# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the die slots of the lieutenant 0x496FF0 and the staff (accountant 0x4C0150, lawyer 0x75EF50)
on the real save "Week 25.011" (crates/sim/tests/lt_die_golden.rs). As tools/diecases.py, hoods are appended to the
lieutenant's squad +0x114 (List_append_unique 0x435ED0) with him as leader +0xBC; "dead" members get life state 1.

    python -I tools/ltdiecases.py gen > crates/sim/tests/lt_die_cases/cases.txt
    python -I tools/ltdiecases.py spec crates/sim/tests/lt_die_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 14 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/ltdiecases.py golden emu.txt > crates/sim/tests/lt_die_cases/golden.txt

Case line: NAME kind=lt|acc|law me=<id> squad=<id,...|-> dead=<indexes|-> weapon=<hex> stock=<hex> car=<0|1> seed=<hex>
  weapon / stock: the lieutenant's weapon +0xC4 and the value written to his stock of it and to the gang's
  car=1: the car 0x1E3A (lawyer 0x12EB's +0xEC) given to an accountant (+0xAC; 0x12EB's +0xEC cleared)
"""
import random
import sys

ITEM = 0x30001000
CAR_OWNER = 0x12EB
# stock offsets of a weapon: lieutenant +0x184.., gang +0x32C..
LT_STOCK = {1: 0x190, 2: 0x18C, 3: 0x194, 9: 0x188, 10: 0x184}
GANG_STOCK = {1: 0x338, 2: 0x334, 3: 0x33C, 9: 0x330, 10: 0x32C}
CASES = [
    ("lt", 0x19D1, [], [], 0, 0, 0),
    ("lt", 0x19D1, [0x16CE, 0x14D2], [], 2, 1, 0),
    ("lt", 0x19D1, [0x16CE, 0x14D2], [0], 1, 0, 0),
    ("lt", 0x19D1, [0x16CE, 0x14D2], [0, 1], 9, 3, 0),
    ("lt", 0x19D1, [0x1316, 0x15E6], [], 3, 2, 0),
    ("lt", 0x19D1, [0x1A7C], [], 10, 0, 0),
    ("law", 0x12EB, [], [], 0, 0, 0),
    ("acc", 0x1303, [], [], 0, 0, 0),
    ("acc", 0x1303, [], [], 0, 0, 1),
]


def gen():
    rng = random.Random(0x496FF0)
    out = []
    for k, (kind, me, squad, dead, wp, stock, car) in enumerate(CASES):
        out.append("ld_%d kind=%s me=%x squad=%s dead=%s weapon=%x stock=%x car=%d seed=%x" % (
            k, kind, me, ",".join("%x" % s for s in squad) or "-", ",".join(map(str, dead)) or "-", wp, stock, car,
            rng.randrange(1 << 31)))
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
        kind = kv["kind"]
        out += ["case " + name, "let me @%s" % kv["me"]]
        if kind == "lt":
            squad = [] if kv["squad"] == "-" else kv["squad"].split(",")
            dead = [] if kv["dead"] == "-" else [int(x) for x in kv["dead"].split(",")]
            for i, s in enumerate(squad):
                out += ["w #%x @%s 4" % (ITEM, s), "pre 435ed0 $me+114 #%x" % ITEM, "w @%s+bc $me 4" % s]
                if i in dead:
                    out.append("w @%s+27 8 1" % s)
            wp, st = int(kv["weapon"], 16), int(kv["stock"], 16)
            out.append("w $me+c4 %x 1" % wp)
            if wp in LT_STOCK:
                out += ["w $me+%x %x 4" % (LT_STOCK[wp], st), "w $me+74*+%x %x 4" % (GANG_STOCK[wp], st)]
            out += ["seed %s" % kv["seed"], "func 496ff0", "this $me"]
            out += ["read $me+24 4", "read $me+154 4", "read $me+114 16", "read $me+1a0 16", "read $me+1c0 16",
                    "read $me+c4 1", "read $me+184 20", "read $me+74*+32c 20", "read #7c0038*+428 4", "read g+16f4 4",
                    "read g+4 16", "read g+8*+0*+0 16", "read g+8*+0*+24 4", "read g+8*+0*+40 4", "read g+8*+0*+4 8",
                    "goals body g+8*+0*+54*+54 4"]
            for s in squad:
                for off, n in ((0, 16), (0x24, 4), (0xbc, 4), (0x154, 4)):
                    out.append("read @%s+%x %d" % (s, off, n))
                for off, n in ((0, 16), (0x24, 4), (0xbc, 4), (0x154, 4), (0x114, 16)):
                    out.append("read @%s+bc*+%x %d" % (s, off, n))
        else:
            field = "ec" if kind == "law" else "ac"
            if kv["car"] == "1":
                out += ["let car @%x+ec*" % CAR_OWNER, "w @%x+ec 0 4" % CAR_OWNER, "w $me+ac $car 4"]
            out += ["readpre $me+%s 4" % field, "readpre $me+74*+19c 16", "readpre $me+fc 4"]
            out += ["seed %s" % kv["seed"], "func %s" % ("75ef50" if kind == "law" else "4c0150"), "this $me"]
            out += ["read $me+24 4", "read $me+%s 4" % field, "read $me+a4 4", "read $me+74*+19c 16", "read $me+fc 4",
                    "read $me+f0 4", "goals me $me+54*+54 4"]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "error ", "goals ", "goal ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
