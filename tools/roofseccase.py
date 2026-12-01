# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 N6: the Rooftop View's Security overlay per tile (`RooftopView_draw` 0x756FE0 at 0x7579EF: a tile of kind
1..10 known to the player's gang (vt +0x90(game +0x210 -> +0xF8)) gets table[vt +0xE4 >> 1]), against the original's
own vt +0xE4 on a loaded save (EmuMarker.java). Golden for crates/game/tests/roof_security (game rooftop.rs PerTile).

    python -I tools/roofseccase.py scan > s1.spec            every tile: vtable and +0x28 (one case, reads only)
    tools\emustream.ps1 -Proj 14 -Out s1.out ... "re\extract\state\Saved Games_<save>.bin" s1.spec
    python -I tools/roofseccase.py calls s1.out <vt>=<fn>,... > s2.spec   one case per known building tile: vt +0xE4
    tools\emustream.ps1 -Proj 14 -Out s2.out ... s2.spec
    python -I tools/roofseccase.py golden s2.out > <save>.txt     lines "<x> <y> <vt +0xE4>"

The vtable -> slot +0xE4 map comes from tools\ghidra.ps1 VtSlot.java e4 <vtables> (the thunk's target).
"""
import re
import sys


def scan(bw=40, bh=32):
    out = ["case scan", "func 666ab0", "this g", "arg 0", "read g+210*+f8 1"]
    for y in range(bh * 5):
        for x in range(bw * 5):
            out += ["tile t%d_%d %d %d" % (x, y, x, y), "read $t%d_%d 4" % (x, y), "read $t%d_%d+28 1" % (x, y)]
    out.append("end")
    return "\n".join(out) + "\n"


def reads(path):
    vals = []
    for line in open(path, encoding="ascii", errors="replace"):
        m = re.match(r"read (\S+) = ((?:\d+ ?)+)$", line.strip())
        if m:
            vals.append((m.group(1), sum(int(v) << (8 * i) for i, v in enumerate(m.group(2).split()))))
    return vals


IDENT = "".join("%02x" % i for i in range(16))


def calls(path, fmap, bw=40, bh=32):
    vals = reads(path)
    me = vals[0][1]
    fns = dict((int(a, 16), int(b, 16)) for a, b in (kv.split("=") for kv in fmap.split(",")))
    out = []
    k = 1
    for y in range(bh * 5):
        for x in range(bw * 5):
            vt, f28 = vals[k][1], vals[k + 1][1]
            k += 2
            if vt in fns and me < 4 and (f28 >> me) & 1:
                # "$eax" is read as an address: an identity table at 0x20000000 turns it into the value
                out += ["case s_%d_%d" % (x, y), "tile t %d %d" % (x, y), "fill #20000000 " + IDENT, "func %x" % fns[vt],
                        "this $t", "read $eax+20000000 1", "end"]
    return "\n".join(out) + "\n"


def golden(path):
    out, name = [], None
    for line in open(path, encoding="ascii", errors="replace"):
        line = line.strip()
        m = re.match(r"case s_(\d+)_(\d+) ok=", line)
        if m:
            name = m.groups()
            continue
        m = re.match(r"read \$eax\+20000000 = (\d+)", line)
        if m and name:
            out.append("%s %s %s" % (name[0], name[1], m.group(1)))
            name = None
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    if sys.argv[1] == "scan":
        sys.stdout.write(scan())
    elif sys.argv[1] == "calls":
        sys.stdout.write(calls(sys.argv[2], sys.argv[3]))
    else:
        sys.stdout.write(golden(sys.argv[2]))
