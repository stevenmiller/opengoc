# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for sim::actions (docs/systems/actions.md): runs original functions on fabricated objects with
EmuCall.java (oracle mode) and prints the results as Rust golden rows.

    python -I tools/actioncases.py [proj]      (proj = the read-only Ghidra copy, default 6; game files from re/original)

Functions:
  Gang_add_member 0x6D8D10   thiscall(gang 0x20100000, person 0x20000000)
  HoodBase_demand_kept 0x460870  thiscall(person, class)
Memory: person at 0x20000000 with the real vtable of its class, gang at 0x20100000 (+0xF8 index, +0x2D0 position,
+0x32C..+0x340 weapon stock), g_game 0x7C0024 -> 0x20200000 (zeros, so the map unlink 0x712810 does nothing).
Stubs: the move virtual 0x5D1E50 (1 arg), the attitudes virtual 0x6F96F0 / 0x462A50 (not compared).
"""
import subprocess
import sys

ROOT = __file__.rsplit("tools", 1)[0]
PERSON, GANG, GAME = 0x20000000, 0x20100000, 0x20200000
VT = {0x1D: 0x781878, 0x1A: 0x77EC80, 0x1F: 0x77E848}

# (type, gang index, intelligence, skills, hostility, fear, flags +0x84, old demand +0x9A, weapon +0xC4)
ADD = [
    (0x1D, 0, 200, [10, 20, 30, 40, 50, 60, 53, 52, 0, 63], 150, 40, 0x0F, 90, 1),
    (0x1D, 2, 0, [0] * 10, 10, 250, 0x40000F, 0, 9),
    (0x1D, 1, 255, [63] * 10, 200, 0, 0x0F, 400, 3),
    (0x1D, 3, 99, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 250, 3, 0x20000F, 50, 10),
    (0x1A, 1, 120, None, 90, 80, 0x0F, 30, 0),
    (0x1D, 0, 77, [55, 54, 53, 0, 0, 0, 0, 0, 0, 1], 0, 0, 0x0F, 0, 2),
]
# (type, gang index, intelligence, skills, hostility, fear, old demand, class argument)
KEPT = [
    (0x1D, 0, 200, [10, 20, 30, 40, 50, 60, 53, 52, 0, 63], 150, 40, 90, 0x1F),
    (0x1D, 1, 200, [10, 20, 30, 40, 50, 60, 53, 52, 0, 63], 150, 40, 250, 0x1F),
    (0x1D, 2, 200, [10, 20, 30, 40, 50, 60, 53, 52, 0, 63], 150, 40, 235, 0x1F),
    (0x1D, 3, 50, [5] * 10, 0, 255, 0, 0x1D),
    (0x1D, 0, 50, [5] * 10, 0, 255, 0, 0x1E),
]


def person_writes(t, gi, intel, skills, hos, fear, flags, dem, weapon=0):
    w = [(PERSON, VT[t], 4), (PERSON + 0x0A, t, 1), (PERSON + 0x18 + gi, hos, 1), (PERSON + 0x1C + gi, fear, 1),
         (PERSON + 0x80, intel, 1), (PERSON + 0x84, flags, 4), (PERSON + 0x9A, dem & 0xFFFF, 2), (PERSON + 0x54, 0, 4)]
    if skills:
        w += [(PERSON + 0xAC + i, s, 1) for i, s in enumerate(skills)]
        w.append((PERSON + 0xC4, weapon, 1))
    return w


def run(func, this, args, writes, reads, proj):
    cmd = ["powershell", "-ExecutionPolicy", "Bypass", "-File", ROOT + "tools\\ghidra.ps1", "-Proj", str(proj),
           "EmuCall.java", "%x" % func, ROOT + "re\\original",ROOT + "re\\notes\\actioncase.tsv", "@%x" % this] + args
    cmd += ["5d1e50:4:0", "6f96f0:0:0", "49b470:0:0", "462a50:0:0", "712810:0:0"]
    cmd += ["W%x:%x:%d" % (a, v, s) for a, v, s in writes]
    cmd += ["R%x:%d" % (a, s) for a, s in reads]
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    vals, ret = {}, out[-1500:]
    for line in out.splitlines():
        if line.startswith("R "):
            a, v = line[2:].split(" = ")
            vals[int(a, 16)] = int(v)
        elif "returned" in line:
            ret = line
    return vals, ret


def main():
    proj = int(sys.argv[1]) if len(sys.argv) > 1 else 6
    base = [(0x7C0024, GAME, 4)]
    print("// Gang_add_member 0x6D8D10: (case) -> (+0x9A, +0x7E, +0x9D, +0x84, +0xC4, +0x3E, +0x3F, +0x74, gang +0x32C..+0x33C)")
    for c in ADD:
        t, gi = c[0], c[1]
        w = base + person_writes(*c) + [(GANG + 0xF8, gi, 1), (GANG + 0x2D0, 0x1234, 2), (GANG + 0x2D2, 0x0567, 2),
                                         (GANG + 0x2D4, 0x30, 1), (GANG + 0x2D5, 0x30, 1)]
        reads = [(PERSON + 0x9A, 2), (PERSON + 0x7E, 2), (PERSON + 0x9D, 1), (PERSON + 0x84, 4), (PERSON + 0xC4, 1),
                 (PERSON + 0x3E, 1), (PERSON + 0x3F, 1), (PERSON + 0x74, 4)] + [(GANG + 0x32C + 4 * i, 4) for i in range(5)]
        vals, ret = run(0x6D8D10, GANG, ["i:%x" % PERSON], w, reads, proj)
        print("    (%r, [%s])," % (c, ", ".join(str(vals.get(a, "?")) for a, _ in reads)), "//", ret)
    print("// HoodBase_demand_kept 0x460870: (case) -> EAX")
    for c in KEPT:
        t, gi, intel, skills, hos, fear, dem, cls = c
        w = base + person_writes(t, gi, intel, skills, hos, fear, gi, dem)
        vals, ret = run(0x460870, PERSON, ["i:%x" % cls], w, [], proj)
        print("    (%r)," % (c,), "//", ret)


if __name__ == "__main__":
    main()
