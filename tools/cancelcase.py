# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for Gangster_cancel_order 0x4DBF10 (the person popup's Cancel Order) on the real save
"Week 25.011" (crates/sim/tests/run71a_cancel_golden.rs; a copy of tools/waitcase.py with a queued order).

    python -I tools/cancelcase.py gen > crates/sim/tests/run71a_cancel/cases.txt
    python -I tools/cancelcase.py spec crates/sim/tests/run71a_cancel/cases.txt > <spec>
    tools\ghidra.ps1 -Proj <n> EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/cancelcase.py golden emu.txt > crates/sim/tests/run71a_cancel/golden.txt

Case line: NAME me=<id> seed=<hex> [ty=<hex> flags=<hex>] [q=<ty>:<flags>] [goal=<6|10>:<phase> car=<id>]
  [f84=<hex>] [life=<n>] [squad=<id,...>]
As waitcase.py; q: one queued order (Order_ctor at 0x30003000, place (81, 81, 0x30, 0x30)) as the only entry of his
queue +0x88 (the people used have empty queues). Golden: the "case" line, the order id and message id counters, the
queue count, the new current order's type / flags / place and goals (only when he has one after the call).
"""
import random
import sys

ORDER = 0x30000000
ITEM = 0x30001000
GOAL = 0x30002000
TAIL = 0x30002100
LIST = 0x30002200
QORD = 0x30003000
GOAL_VT = 0x77FC0C
# the goal list vtable (0x562EB0 writes it back; deleting dtor thunk 0x56BB20): the order delete frees the tail's list
LIST_VT = 0x77FC10


def gen():
    rng = random.Random(0x4DBF10)
    L = []

    def add(name, me, rest):
        L.append(("%s me=%s seed=%x %s" % (name, me, rng.randrange(1 << 31), rest)).strip())

    add("e0", "1316", "")
    add("e1", "1316", "ty=10 flags=22")
    add("e2", "1316", "ty=7 flags=422 f84=200180")
    add("e3", "1316", "ty=7 flags=422 life=1")
    add("n1", "1316", "ty=7 flags=400")
    add("n2", "1316", "ty=7 flags=422")
    add("n3", "1316", "ty=7 flags=4a2")
    add("n4", "1316", "ty=7 flags=422 f84=20010f")
    add("n5", "1316", "ty=1 flags=820")
    add("q1", "1316", "ty=7 flags=422 q=2:22")
    add("q2", "1316", "ty=7 flags=0 q=7:a2")
    add("q3", "1316", "ty=7 flags=422 q=7:22 f84=20010f")
    add("q4", "1316", "ty=0 flags=0 q=1:820")
    add("c0", "1316", "ty=0 flags=0 goal=10:2 car=829")
    add("c1", "1316", "ty=0 flags=0 goal=10:1 car=829")
    add("c2", "1316", "ty=0 flags=0 goal=6:2 car=82d")
    add("c3", "1316", "ty=0 flags=0 goal=6:1 car=82d")
    add("c4", "1316", "ty=7 flags=422 goal=10:2 car=835 q=2:22")
    add("c5", "1316", "ty=7 flags=422 goal=6:3 car=821 q=1:22")
    add("c6", "19d1", "ty=7 flags=422 goal=10:3 car=821 squad=16ce,14d2")
    add("c7", "1864", "ty=0 flags=0 goal=10:2 car=82d")
    add("l0", "1864", "ty=1b flags=822")
    add("l1", "12b2", "ty=15 flags=c26")
    add("s1", "19d1", "ty=9 flags=822 squad=16ce,14d2")
    add("s2", "12b3", "ty=f flags=22 squad=1a7c q=7:22")
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def keeps_car(kv):
    """Gangster_cancel_order keeps a car goal (head kind 6, or kind 10 not in phase 1)."""
    if "goal" not in kv:
        return False
    kind, phase = kv["goal"].split(":")
    return kind == "6" or phase != "1"


def early(kv):
    return "ty" not in kv or kv["ty"] == "10" or int(kv.get("f84", "0"), 16) & 0x80 or "life" in kv


def order_after(kv):
    """He has a current order after the call."""
    return "ty" in kv and (early(kv) or "q" in kv or keeps_car(kv))


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        out += ["case " + name, "let me @%s" % kv["me"]]
        squad = kv["squad"].split(",") if "squad" in kv else []
        for s in squad:
            out += ["w #%x @%s 4" % (ITEM, s), "pre 435ed0 $me+114 #%x" % ITEM]
        if "ty" in kv:
            out += ["let o #%x" % ORDER, "pre 568670 $o", "w $o+10 %s 1" % kv["ty"], "w $o+c %s 2" % kv["flags"],
                    "w $o+14 50 2", "w $o+16 50 2", "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4"]
        else:
            out.append("w $me+54 0 4")
        if "q" in kv:
            qt, qf = kv["q"].split(":")
            out += ["let q #%x" % QORD, "pre 568670 $q", "w $q+10 %s 1" % qt, "w $q+c %s 2" % qf,
                    "w $q+14 51 2", "w $q+16 51 2", "w $q+18 30 1", "w $q+19 30 1",
                    "w $me+88+4 $q 4", "w $me+88+8 $q 4", "w $me+88+c 1 4"]
        if "goal" in kv:
            kind, phase = kv["goal"].split(":")
            out += ["let car @%s" % kv["car"], "fill #%x %s" % (GOAL, "00" * 0x28), "w #%x %x 4" % (GOAL, GOAL_VT),
                    "w #%x 0a 1" % (GOAL + 5), "w #%x $car 4" % (GOAL + 8), "w #%x %s 1" % (GOAL + 0xC, phase)]
            if kind == "10":
                out += ["w $o+58 1 2", "w $o+5c #%x 4" % GOAL, "w $o+60 #%x 4" % GOAL]
            else:
                out += ["fill #%x %s" % (TAIL, "00" * 0x28), "w #%x %x 4" % (TAIL, GOAL_VT), "w #%x 06 1" % (TAIL + 5),
                        "w #%x #%x 4" % (TAIL + 0xC, LIST), "fill #%x %s" % (LIST, "00" * 0x10), "w #%x %x 4" % (LIST, LIST_VT),
                        "w #%x 1 2" % (LIST + 4), "w #%x #%x 4" % (LIST + 8, GOAL), "w #%x #%x 4" % (LIST + 0xC, GOAL),
                        "w $o+58 1 2", "w $o+5c #%x 4" % TAIL, "w $o+60 #%x 4" % TAIL]
        if "f84" in kv:
            out.append("w $me+84 %s 4" % kv["f84"])
        if "life" in kv:
            out.append("w $me+27 %x 1" % (int(kv["life"]) << 3))
        out += ["readpre #79d59c 2", "readpre #79b64c 4", "seed %s" % kv["seed"], "func 4dbf10", "this $me"]
        reads = ["#79d59c 2", "#79b64c 4", "$me+88+c 4", "$me+54 4"]
        if order_after(kv):
            reads += ["$me+54*+10 1", "$me+54*+c 2", "$me+54*+14 6"]
        for r in reads:
            out.append("read " + r)
        if order_after(kv):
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
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
