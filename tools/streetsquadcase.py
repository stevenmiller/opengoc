# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the street-order squad forming 0x6DA6D0 (group, template) and its caller 0x6DA370 (selection,
template) on the real save "Week 25.011" (crates/sim/tests/run24_streetsquad_golden.rs, `sim::street_order`). Run 24
piece S.

    python -I tools/streetsquadcase.py spec crates/sim/tests/run24_streetsquad/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 16 EmuSquad.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin > emu.txt
    python -I tools/streetsquadcase.py golden emu.txt > crates/sim/tests/run24_streetsquad/golden.txt

Case line: NAME seed=<hex> then steps separated by " ; ", the last one is the measured call, the others are set-up
calls ("pre", draws not counted, the seed runs on). Step: <a|s> ids=<id,...> ty=<hex> fl=<hex> [place=<x>,<y>]
[target=<id>]: a = 0x6DA6D0 with the group list, s = 0x6DA370 with the selection list; this = the player's gang
(game +0x210); the template is a new order (Order_ctor 0x568670) with type ty, flags |= fl, place (x, y, 0x30,
0x30), target +0x1C; passed as its head (object + 4, as `Order_copy` reads it). Reads: the counters 0x79D59C (order ids) and 0x79D000 (marker serials) and the whole gang
("tree", EmuSquad.java). Run 29 H gave every case a fake animation table; since run 32 B EmuSquad loads the real one.
"""
import sys

LIST = 0x30000000
CELL = 0x30000800
ORDER = 0x30001000


def parse(line):
    name, rest = line.split(None, 1)
    seed = None
    if rest.startswith("seed="):
        seed, rest = rest.split(None, 1)
        seed = seed.split("=")[1]
    steps = [s.strip() for s in rest.split(";")]
    out = []
    for s in steps:
        p = s.split()
        out.append((p[0], dict(a.split("=", 1) for a in p[1:])))
    return name, seed, out


def spec(path):
    out = ["limit 300"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, seed, steps = parse(line)
        # run 32 B: EmuSquad loads the real sprite tables (the fake animation table of run 29 H is gone)
        out += ["case " + name] + ["let gang g+210*", "readpre #79d59c 4", "readpre #79d000 4"]
        if seed:
            out.append("seed " + seed)
        for k, (f, kv) in enumerate(steps):
            lst, o = LIST + 0x40 * k, ORDER + 0x100 * k
            out.append("fill #%x %s" % (lst, "00" * 0x20))
            for i, h in enumerate(kv["ids"].split(",")):
                c = CELL + 0x10 * (k * 16 + i)
                out += ["w #%x @%s 4" % (c, h), "pre 435ed0 #%x #%x" % (lst, c)]
            out += ["pre 568670 #%x" % o, "w #%x %s 1" % (o + 0x10, kv["ty"]),
                    "w #%x #%x+c*+%s 2" % (o + 0xC, o, kv["fl"])]
            if "place" in kv:
                x, y = (int(v) for v in kv["place"].split(","))
                out += ["w #%x %x 2" % (o + 0x14, x), "w #%x %x 2" % (o + 0x16, y), "w #%x 30 1" % (o + 0x18), "w #%x 30 1" % (o + 0x19)]
            if "target" in kv:
                out.append("w #%x @%s 4" % (o + 0x1C, kv["target"]))
            fn = "6da6d0" if f == "a" else "6da370"
            if k + 1 < len(steps):
                out.append("pre %s $gang #%x #%x" % (fn, lst, o + 4))
            else:
                out += ["func " + fn, "this $gang", "arg #%x" % lst, "arg #%x" % (o + 4)]
        out += ["read #79d59c 4", "read #79d000 4", "tree g $gang", "end"]
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "p ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
