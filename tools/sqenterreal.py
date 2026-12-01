# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for a whole Squad_enter_building 0x665A90 on the real save "Week 25.011" (run 37 D; EmuSteps.java),
test crates/sim/tests/run37_sqenter_real.rs (`sim::tick::squad_enter::enter`). Aim: the re-add by id of the sweep -
a leader (lieutenant 0x1F or gangster 0x1C) with a violent order (+0x10 = 0x14) attacks a tile with policemen, loses
a round, and his die slot promotes a squad member (Person_copy: the old member life state 3, the successor with the
same id), which the sweep looks up by id (0x664E30) and appends to the attackers again.

    python -I tools/sqenterreal.py spec crates/sim/tests/run37_sqenter/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 10 EmuSteps.java <game dir> <save .bin> <spec> Y<doors.bin> > emu.txt
    python -I tools/sqenterreal.py golden emu.txt > crates/sim/tests/run37_sqenter/golden.txt

Case line: NAME lead=<id> [from=<lt id>] sq=<id>,..|- pos=x,y,sx,sy lpos=x,y,sx,sy seed=<hex> ids=<id>,<id>,...
The leader gets a new order object (Order_ctor 0x568670 at 0x30000000, his +0x54) of type +0x10 = 0x14 with the
position +0x14 = pos and stands at lpos; each sq hood leaves the free hoods +0x1A0 of lieutenant `from` (default: the leader;
List_remove 0x4A1740), is appended to his +0x114 (List_append_unique 0x435ED0) and gets him as +0xBC. Called as the game calls it: this = game, args = the leader and his order's +0x14.
Read after the call: the life bits +0x24 and the class +0xA of the object each id of `ids` named before the call
(a promoted member's old object, life state 3 when replaced; not the successor).
"""
import sys

ORD, ITEM = 0x30000000, 0x30200000


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def place(who, pos):
    x, y, sx, sy = (int(v) for v in pos.split(","))
    return ["w %s+4 %x 2" % (who, x), "w %s+6 %x 2" % (who, y), "w %s+8 %x 1" % (who, sx), "w %s+9 %x 1" % (who, sy)]


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        x, y, sx, sy = (int(v) for v in kv["pos"].split(","))
        out += ["case " + name, "let me @%s" % kv["lead"]]
        out += place("$me", kv["lpos"])
        out += ["let o #%x" % ORD, "pre 568670 $o", "w $me+54 $o 4"]
        out += ["w $o+10 14 1", "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 %x 1" % sx, "w $o+19 %x 1" % sy]
        for i, m in enumerate(kv.get("sq", "-").split(",") if kv.get("sq", "-") != "-" else []):
            # out of the lieutenant's free hoods +0x1A0 (List_remove 0x4A1740) when he has him there, as a squad pick
            # (both list calls take a pointer to the value: the slot at ITEM + 0x10 i)
            out += ["w #%x @%s 4" % (ITEM + 0x10 * i, m), "pre 4a1740 @%s+1a0 #%x" % (kv.get("from", kv["lead"]), ITEM + 0x10 * i),
                    "pre 435ed0 $me+114 #%x" % (ITEM + 0x10 * i), "w @%s+bc $me 4" % m]
        ids = kv["ids"].split(",")
        out += ["let v%d @%s" % (k, i) for k, i in enumerate(ids)]
        out += ["seed %s" % kv["seed"], "func 665a90", "this g", "arg $me", "arg $o+14"]
        for k in range(len(ids)):
            out += ["read $v%d+24 4" % k, "read $v%d+a 1" % k]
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
    if cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
