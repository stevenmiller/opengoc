# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for `Gangster_walk_squad` 0x4C56E0(n) and its face call 0x5D7E30 on the real save "Week 25.011"
(crates/sim/tests/run24_squadface_golden.rs; EmuSteps.java loads the save once and puts the memory back before
every case). Run 24 piece J.

    python -I tools/squadfacecase.py gen > crates/sim/tests/run24_squadface/cases.txt
    python -I tools/squadfacecase.py spec crates/sim/tests/run24_squadface/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 13 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Y re\notes\doors_r20.bin > emu.txt
    python -I tools/squadfacecase.py golden emu.txt > crates/sim/tests/run24_squadface/golden.txt

Case lines (ids hex):
  fNAME me=<person> to=<dx>,<dy> dirs=<8|16>  0x5D7E30 (this = the person, argument = his tile + (dx, dy) at
                                               0x30000000). Reads +0x0E / +0x10.
  wNAME me=<gangster> seed=<hex> n=<int> ty=<hex> flags=<hex> place=<x>,<y> [squad=<id,...>]
      a new current order (ctor 0x568670 at 0x30001000, place (x, y, 0x30, 0x30)), the squad appended to his list
      +0x114 (List_append_unique 0x435ED0), then 0x4C56E0(n). Reads: the draws (seed), his and the squad's facing
      bytes and goal lists. dirs: every animation of the fake table (game +0x858, `spec <cases> fake` only) has that
      many directions (6 frames each); since run 34 E the real people animation table is used and `dirs` is ignored.
  dNAME me=<gangster> seed=<hex> flags=<hex>   a new current order of type 0 (goto) with that flag word (bit 0:
      done), then Order_goto_step 0x4CB870. Reads: his order type / flags and goals, the draws.
The first case also reads the goal-kind jump table of Civilian_behave (0x5D6A64, 14 dwords).
"""
import random
import struct
import sys

POS = 0x30000000
ORDER = 0x30001000
ITEM = 0x30002000
ANIM = 0x30010000


def gen():
    rng = random.Random(0x4C56E0)
    L = []
    # face: all nine sign pairs around the hood's tile, 8- and 16-direction animations
    k = 0
    # (run 34 E: real people animation table: animation 0 has 8 directions, animation 0x3a 16; `anim=` is written to +0x59)
    for anim in (" dirs=8 anim=0", " dirs=16 anim=3a"):
        for dx in (-3, 0, 2):
            for dy in (-1, 0, 4):
                L.append("f%d me=16ce to=%+d,%+d%s" % (k, dx, dy, anim))
                k += 1
    k = 0
    for me, squad in (("19d1", "16ce,14d2"), ("1316", "15e6"), ("12b3", "1a7c")):
        for n in (-1, 0, 1, 2, 10):
            ty, flags = rng.choice([("6", "20"), ("8", "820"), ("13", "20"), ("19", "24")])
            px, py = rng.randrange(20, 110), rng.randrange(20, 110)
            L.append("w%d me=%s seed=%x n=%d ty=%s flags=%s place=%d,%d squad=%s dirs=%d"
                     % (k, me, rng.randrange(1 << 31), n, ty, flags, px, py, squad, 16 if k % 3 == 1 else 8))
            k += 1
    # goto done branches (Order_goto_step 0x4CB870 with flag bit 0, order type 0)
    k = 0
    for me in ("1316", "19d1"):
        for flags in ("101", "21", "81", "a1", "80a1", "1", "8001", "8021"):
            L.append("d%d me=%s seed=%x flags=%s" % (k, me, rng.randrange(1 << 31), flags))
            k += 1
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path, fake=False):
    out = ["limit 120"]
    first = True
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let me @%s" % kv["me"]]
        # the emulator loads no sprite tables: a fake animation table at game +0x858 (as tools/meleecases.py),
        # all 256 animations with `dirs` directions of 6 frames
        # (run 34 E: by default the real table EmuSteps loads is used and `dirs` is ignored; `fake` gives the old one)
        dirs = int(kv.get("dirs", "8"))
        if fake:
            out += ["fill #%x %s" % (ANIM, ("00000000" + struct.pack("<I", dirs).hex() + struct.pack("<I", ANIM + 0x1000).hex()) * 256),
                    "fill #%x %s" % (ANIM + 0x1000, ("00000000" + "06" + "00" * 11) * 16), "w g+858 #%x 4" % ANIM]
        if name.startswith("f"):
            dx, dy = (int(v) for v in kv["to"].split(","))
            # the target relative to his tile: x / y words read back from him and offset in the Rust test the same way
            out += ["readpre $me+4 4", "readpre $me+59 1"]
            if "anim" in kv:
                out.append("w $me+59 %s 1" % kv["anim"])
            # his x / y words + (dx, dy) as one dword (x stays in 0..0xFFFF)
            d = dx + dy * 0x10000
            out += ["let t #%x" % POS, "w $t $me+4*%s%x 4" % ("+" if d >= 0 else "-", abs(d))]
            out += ["func 5d7e30", "this $me", "arg $t"]
            out += ["read $me+e 1", "read $me+10 1"]
            if first:
                out.append("read #5d6a64 56")
                first = False
            out.append("end")
            continue
        if name.startswith("d"):
            out += ["let o #%x" % ORDER, "pre 568670 $o", "w $o+10 0 1", "w $o+c %s 2" % kv["flags"],
                    "w $o+14 50 2", "w $o+16 50 2", "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4",
                    "seed %s" % kv["seed"], "func 4cb870", "this $me",
                    "read $me+54*+10 1", "read $me+54*+c 2", "goals me $me+54*+54 8", "end"]
            continue
        squad = kv["squad"].split(",") if "squad" in kv else []
        for i, s in enumerate(squad):
            out += ["w #%x @%s 4" % (ITEM + 0x10 * i, s), "pre 435ed0 $me+114 #%x" % (ITEM + 0x10 * i)]
        px, py = (int(v) for v in kv["place"].split(","))
        out += ["let o #%x" % ORDER, "pre 568670 $o", "w $o+10 %s 1" % kv["ty"], "w $o+c %s 2" % kv["flags"],
                "w $o+14 %x 2" % px, "w $o+16 %x 2" % py, "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4"]
        n = int(kv["n"])
        out += ["seed %s" % kv["seed"], "func 4c56e0", "this $me", "arg %x" % (n & 0xFFFFFFFF)]
        out += ["read $me+e 1", "read $me+10 1"]
        for s in squad:
            out += ["read @%s+e 1" % s, "read @%s+10 1" % s]
        out.append("goals me $me+54*+54 8")
        for s in squad:
            out.append("goals %s @%s+54*+54 8" % (s, s))
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "spec":
        print(spec(sys.argv[2], "fake" in sys.argv[3:]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
