# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for Game_object_by_id 0x664E30 with two objects sharing one id (run 36 H): a replaced person and his
successor carry the same id +0x40 and the lookup returns the first one of its list walk. That is how the squad-enter
sweep (`tick::squad_enter`, `fix_refs::lookup_self`) re-adds a replaced squad member. EmuSteps.java on the real save
"Week 25.011", test crates/sim/tests/run36_by_id.rs (`World::lookup_live` after `refresh_index`).

    python -I tools/byidcases.py gen > crates/sim/tests/run36_by_id/cases.txt
    python -I tools/byidcases.py spec crates/sim/tests/run36_by_id/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 16 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/byidcases.py golden emu.txt > crates/sim/tests/run36_by_id/golden.txt

Case line: NAME a=<id> b=<id>: b's id +0x40 becomes a's id; a's x +4 = 1, b's x = 2 (markers); the lookup of a's id
returns the object whose x is read ("read $eax+4 = 1 0" = a, "2 0" = b). The life bits are not touched (the lookup
tests only the age bits of list +0x24 objects; the squad-enter sweep tests the life state of what it finds).
"""
import random
import sys

# people of several lists (Week 25.011): gang hoods 0x1D, gangsters 0x1C, lieutenant 0x1F, for hire (mixed list),
# detective 0x12 (police squad list), policeman 0x11, FBI agents 0x13
IDS = [0x12B6, 0x12BA, 0x12B3, 0x1316, 0x19D1, 0x1D50, 0x1E4A, 0x1C46, 0x10B5, 0x10B6, 0x1246, 0x1247]


def gen():
    rng = random.Random(0x664E30)
    pairs = [(a, b) for a in IDS for b in IDS if a != b]
    rng.shuffle(pairs)
    out = []
    for k, (a, b) in enumerate(pairs[:48]):
        out.append("id_%d a=%x b=%x" % (k, a, b))
    return "\n".join(out)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let a @%s" % kv["a"], "let b @%s" % kv["b"], "w $a+4 1 2", "w $b+4 2 2",
                "w $b+40 %s 4" % kv["a"]]
        out += ["func 664e30", "this g", "arg #%s" % kv["a"], "read $eax+4 2", "end"]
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
