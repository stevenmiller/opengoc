# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 N5: the City Plan's gang-building marks (CityPlanView_draw 0x4EE5B0 at 0x4EF500; game plan.rs
`gang_mark`) from the original's own memory after its loader (EmuMarker.java loads the save; no draw is run, the
rule's inputs are read from every block's centre tile object, block slot +0x30, and the golden applies the draw's
rule to them).

    python -I tools/planmarkcase.py spec > c.spec
    tools\emustream.ps1 -Proj 14 -Out c.out -ScriptDir <frozen scripts> re\original "re\extract\state\Saved Games_<save>.bin" c.spec
    python -I tools/planmarkcase.py golden c.out > crates/game/tests/plan_marks/<save>.txt

The rule (0x4EF500..0x4EF643): centre tile vt +0x20 == 2 (vtable 0x781600, the kind-2 class; every other vtable
prints its own kind through slot +0x20 being a different class), vt +0x90(player gang +0xF8) = bit of +0x28,
controller = vt +0xA8 = +0x2C; class (+0xA) 0x1C -> its +0x74; class 0x1E -> frame = game +0x214[gang +0xF8] + 0xD
when tile +0x54 == 10 else + 0x11. Golden lines: "dims <bw> <bh>", "me <player gang +0xF8>", then "mark <block> <frame>"
for each marked block and "kind2 <count>" (centre tiles of the kind-2 class).
"""
import re
import sys

KIND2_VT = 0x781600


def spec(bw=40, bh=32):
    out = ["case marks", "func 666ab0", "this g", "arg 0", "read g+2c8 4", "read g+2cc 4", "read g+210*+f8 1",
           "read g+214 4"]
    for by in range(bh):
        for bx in range(bw):
            b = by * bw + bx
            out.append("tile t%d %d %d" % (b, bx * 5 + 2, by * 5 + 2))
            # "read <expr> <n>" prints the n bytes AT expr (decimal): "$t" = the tile's vtable, "$t+2c" its controller
            for e, n in (("", 4), ("+28", 1), ("+54", 1), ("+2c", 4), ("+2c*+a", 1), ("+2c*+f8", 1),
                         ("+2c*+74", 4), ("+2c*+74*+a", 1), ("+2c*+74*+f8", 1)):
                out.append("read $t%d%s %d" % (b, e, n))
    out.append("end")
    return "\n".join(out) + "\n"


def val(bs):
    return sum(int(x) << (8 * i) for i, x in enumerate(bs))


def golden(path):
    r = {}
    for line in open(path, encoding="ascii", errors="replace"):
        m = re.match(r"read (\S+) = ((?:\d+ ?)+)$", line.strip())
        if m:
            r[m.group(1)] = val(m.group(2).split())
    bw, bh, me, cols = r["g+2c8"], r["g+2cc"], r["g+210*+f8"], r["g+214"].to_bytes(4, "little")
    out = ["dims %d %d" % (bw, bh), "me %d" % me]
    k2 = 0
    for b in range(bw * bh):
        g = lambda e: r["$t%d%s" % (b, e)]
        if g("") != KIND2_VT:
            continue
        k2 += 1
        if me >= 4 or not (g("+28") >> me) & 1 or g("+2c") == 0:
            continue
        cls, idx = g("+2c*+a"), g("+2c*+f8")
        if cls == 0x1C:
            if g("+2c*+74") == 0:
                continue
            cls, idx = g("+2c*+74*+a"), g("+2c*+74*+f8")
        if cls != 0x1E:
            continue
        out.append("mark %d %d" % (b, cols[idx] + (0xD if g("+54") == 10 else 0x11)))
    out.append("kind2 %d" % k2)
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        sys.stdout.write(spec())
    else:
        sys.stdout.write(golden(sys.argv[2]))
