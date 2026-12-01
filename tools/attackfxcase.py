# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the act of bomb / smash up / torch (Order_bomb_step 0x4D2950, Order_smash_step 0x4D3290,
Order_torch_step 0x4D3AB0): the outside form's phase 2 and the inside form's phase 3 with the timer run down, on the
real save "Week 25.011" (crates/sim/tests/run23_attackfx_golden.rs). Checks Person_set_attitude_hit 0x6DF6E0 on the
controller (0x1C: its gang +0x74; 0x1E: the controller itself), the police tip, the land value and the draws.

    python -I tools/attackfxcase.py gen > crates/sim/tests/run23_attackfx/cases.txt
    python -I tools/attackfxcase.py spec crates/sim/tests/run23_attackfx/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 10 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/attackfxcase.py golden emu.txt > crates/sim/tests/run23_attackfx/golden.txt

Case line: NAME ty=<19|1b|1c> form=<out|in> me=<id> gang=<id> seed=<hex> pos=x,y ctrl=<id> [setctrl=1] [boss=<id>]
  hctrl=<n> [skill=<n>]
(ids hex). The gangster gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54: type ty,
out: flag word 0x800 (phase 2), in: 0xC04 (phase 3, inside), timer 0, place (x, y, 0x30, 0x30). setctrl: ctrl is
written to the tile's +0x2C; hctrl: its hostility to our gang; skill: explosives +0xB1 (bomb) / arson +0xAC (torch).
"""
import random
import sys

ORDER = 0x30000000
GANGS = [0x12AE, 0x12AF, 0x12B0]


def gen():
    rng = random.Random(0x4D3290)
    L = []
    k = 0
    for ty in ("19", "1b", "1c"):
        for form in ("out", "in"):
            for me, gang in ((0x19D1, 0x12AF), (0x1316, 0x12AE)):
                for ctrl in ("107", "1419 setctrl=1 boss=12ae", "12b0 setctrl=1"):
                    h = rng.choice([0, 20, 100, 0x69, 0x6A, 0xF0, 250])
                    L.append("a%d ty=%s form=%s me=%x gang=%x seed=%x pos=88,81 ctrl=%s hctrl=%d skill=%d" % (
                        k, ty, form, me, gang, rng.randrange(1 << 31), ctrl, h, rng.choice([0, 50, 200])))
                    k += 1
    return "\n".join(L)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def block_expr(x, y, bw=40):
    return "g*+%x*" % (4 * ((y // 5) * bw + x // 5))


def spec(path, bw=40):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        x, y = (int(v) for v in kv["pos"].split(","))
        gi = GANGS.index(int(kv["gang"], 16))
        flags = 0x800 if kv["form"] == "out" else 0xC04
        out += ["case " + name, "let me @%s" % kv["me"], "let o #%x" % ORDER, "pre 568670 $o",
                "w $o+10 %s 1" % kv["ty"], "w $o+c %x 2" % flags, "w $o+8 0 2", "w $o+14 %x 2" % x, "w $o+16 %x 2" % y,
                "w $o+18 30 1", "w $o+19 30 1", "w $me+54 $o 4", "tile t %d %d" % (x, y), "let ctrl @%s" % kv["ctrl"],
                "w $ctrl+%x %x 1" % (0x18 + gi, int(kv["hctrl"]))]
        reads = ["$o+c 2", "$ctrl+18 4", "#79b64c 4", "#79d59c 2"]
        if kv.get("setctrl") == "1":
            out.append("w $t+2c $ctrl 4")
        if "boss" in kv:
            out.append("let boss @%s" % kv["boss"])
            reads.append("$boss+18 4")
        if "skill" in kv:
            out.append("w $me+%x %x 1" % (0xB1 if kv["ty"] == "19" else 0xAC, int(kv["skill"])))
        out += ["let bo %s" % block_expr(x, y, bw)]
        reads.append("$bo+68 1")
        out += ["readpre #79b64c 4", "readpre #79d59c 2", "seed %s" % kv["seed"], "func %s" % {"19": "4d2950", "1b": "4d3290", "1c": "4d3ab0"}[kv["ty"]], "this $me"]
        for r in reads:
            out.append("read " + r)
        out.append("goals me $me+54*+54 8")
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
