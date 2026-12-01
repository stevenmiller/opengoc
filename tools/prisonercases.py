# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the Prisoners report's Kill (`Captive_kill` 0x4A7D90) and Assault (`Captive_assault`
0x4A7D00(fists, intelligence)) on a fresh captive record (ctor 0x4A69F0) on the real save "Week 25.011"
(crates/sim/tests/prisoner_golden.rs, run 35 N).

    python -I tools/prisonercases.py gen > crates/sim/tests/prisoner_cases/cases.txt
    python -I tools/prisonercases.py spec crates/sim/tests/prisoner_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 13 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/prisonercases.py golden emu.txt > crates/sim/tests/prisoner_cases/golden.txt

Case line: NAME kind=kill|assault victim=<id> g=<captor byte> f4c=<record +0x4C> [fists=<n> intel=<n>] lt=<id>
The record is built at 0x30000000 (+0x4 victim, +0x54 g, +0x4C f4c written after the ctor). Reads: the record's
+0x4C / +0x08 / +0x55 / +0x58, the victim's loyalty +0x9C, +0x24, +0x74, hostility +0x18; the victim's gang
(read before the call): accountant / lawyer slots, the counts of +0x13C, +0x15C, +0xFC, +0x11C, +0x1BC, the first
pool hood's and the first lieutenant's hostility +0x18; lieutenant `lt`: the counts of +0x114, +0x1A0, +0x1E0,
+0x1C0 and his hostility.
"""
import sys

OBJ = 0x30000000

# (victim, captor g, lieutenant to read): gang 1 (slot 1) victims for captor 0, gang 0 victims for captor 1 / 3
VICTIMS = [
    ("lawyer1", 0x14D4, 0, 0x19D1),
    ("acct0", 0x156D, 1, 0x1864),
    ("pool1_first", 0x16CE, 0, 0x19D1),
    ("pool1_last", 0x1465, 0, 0x19D1),
    ("lt1_first", 0x19D1, 0, 0x19D1),
    ("lt1_third", 0x1784, 0, 0x1784),
    ("sq1_first", 0x13A2, 0, 0x19D1),
    ("sq1_third", 0x1788, 0, 0x1784),
    ("runner1", 0x12B3, 0, 0x19D1),
    ("poolb0", 0x1967, 3, 0x1864),
    ("sqb0_fourth", 0x14FC, 1, 0x1337),
    ("sq0_first", 0x13B8, 2, 0x1864),
]

# (fists, intel, f4c): talk / kill / rounding cases
ASSAULTS = [(0, 0, 0), (50, 30, 0), (90, 10, 0), (10, 200, 5), (255, 0, 0), (60, 100, 4), (0, 33, 0), (0, 1, 7), (40, 160, 0xF)]


def gen():
    out = []
    for name, v, g, lt in VICTIMS:
        out.append("kill_%s kind=kill victim=%x g=%d f4c=0 lt=%x" % (name, v, g, lt))
    k = 0
    for name, v, g, lt in VICTIMS:
        for fists, intel, f4c in ASSAULTS[k % 3::3] if name not in ("lt1_first", "sq1_first") else ASSAULTS:
            out.append("as_%s_%d kind=assault victim=%x g=%d f4c=%d fists=%d intel=%d lt=%x" % (name, k, v, g, f4c, fists, intel, lt))
            k += 1
    return "\n".join(out)


def parse(line):
    t = line.split()
    return t[0], dict(x.split("=", 1) for x in t[1:])


READS = [("$o+4c", 4), ("$o+8", 4), ("$o+55", 1), ("$o+58", 4), ("$v+9c", 1), ("$v+24", 4), ("$v+74", 4),
         ("$v+18", 4), ("$G+488", 4), ("$G+48c", 4), ("$G+148", 4), ("$G+168", 4), ("$G+108", 4), ("$G+128", 4),
         ("$G+1c8", 4), ("$G+13c**+18", 4), ("$G+fc**+18", 4), ("$L+120", 4), ("$L+1ac", 4), ("$L+1ec", 4),
         ("$L+1cc", 4), ("$L+18", 4)]


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let o #%x" % OBJ, "let v @%s" % kv["victim"], "let G $v+74*", "let L @%s" % kv["lt"],
                "pre 4a69f0 $o", "w $o+4 $v 4", "w $o+54 %x 1" % int(kv["g"]), "w $o+4c %x 4" % int(kv["f4c"])]
        if kv["kind"] == "kill":
            out += ["func 4a7d90", "this $o"]
        else:
            out += ["func 4a7d00", "this $o", "arg %x" % int(kv["fists"]), "arg %x" % int(kv["intel"])]
        out += ["read %s %d" % r for r in READS]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ")):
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
