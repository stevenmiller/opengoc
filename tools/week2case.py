# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 C / J: the week processing of a loaded save in the emulator (EmuMarker.java spec), for
crates/sim/tests/run34_week2.rs (re/notes/run34_week2_handover.md, re/notes/run34_aiturn_handover.md).

    python -I tools/week2case.py <gangs> [gwu] [takings=p0,r0,p1,r1,...] [ai=1,2] [state=<file>] > w.spec
    tools\emustream.ps1 -Proj 12 -Out w.out re\original "re\extract\state\Saved Games_sadasd.01.bin" w.spec Yre\notes\doors_r20.bin trig

One case: optionally the gangs' week counters +0x838 / +0x83C written and `Gang_week_update` 0x6CFB30 of every gang
slot (0..gangs-1), then the steps of `WeekProcess_update` 0x7669D0: 0x6686C0(game), 0x4F4C60(game +0x2A0),
0x57A260(game +0x29C), `Gang_human_turn` 0x6D6860 for the human gangs, `Gang_ai_turn` 0x6D6070 for the computer
gangs ("ai="), the last as the case's call. "readpre" prints the seed after each step; "state=" saves the emulated
state after the human turns (EmuMarker "savestate"; a later spec can "loadstate" it after "case"). After it: the
intel records (+0x5A4 + 0x94 g, dword +0), the counters +0x834..+0x83C, the plans of every lieutenant ("plans" lines:
walk start +0x250, group counts, plans +0x200 / +0x258 with plan ids).

Run 34 J goldens (tests/run34_week2/*.txt, `python -I tools/week2golden.py golden w.out out.txt`) use the probes
    Q6d4690 Q677de0 Q48f860 Q4917d0 Q48ff60 Q496310 Q6dbfe0 Q6d6390 Q6dd950 Q6df710 Q6d87a0 Q49c1a0 Q49ca80
    O6e78a0 G6753b0
("O": the job order lists at JobOrders_sort, "G": the block-order grids at GangPlan_block_orders; the Rust side
prints the same as draw_probe notes in `run34_week2::print_processing`).
"""
import sys


def spec(gangs, ai, gwu=False, takings=None, name="w2", state=None):
    out = ["case %s" % name]
    slot = lambda i: "g+%x*" % (0x1FC + 4 * i)
    if takings:
        for i in range(gangs):
            out.append("w %s+838 %x 4" % (slot(i), takings[2 * i] & 0xFFFFFFFF))
            out.append("w %s+83c %x 4" % (slot(i), takings[2 * i + 1] & 0xFFFFFFFF))
    out.append("readpre #9008e4 4")
    if gwu:
        for i in range(gangs):
            out += ["pre 6cfb30 %s" % slot(i), "readpre #9008e4 4"]
    steps = [("6686c0", "g"), ("4f4c60", "g+2a0*"), ("57a260", "g+29c*")]
    steps += [("6d6860", slot(i)) for i in range(gangs) if i not in ai]
    human = len(steps)
    steps += [("6d6070", slot(i)) for i in ai]
    for k, (f, t) in enumerate(steps[:-1]):
        out += ["pre %s %s" % (f, t), "readpre #9008e4 4"]
        if state and k == human - 1:
            out.append("savestate %s" % state)
    out += ["func %s" % steps[-1][0], "this %s" % steps[-1][1]]
    for i in range(gangs):
        for g in range(4):
            out.append("read %s+%x 4" % (slot(i), 0x5A4 + 0x94 * g))
        out.append("read %s+834 12" % slot(i))
        out.append("plans g%d %s" % (i, slot(i)))
    out.append("read #9008e4 4")
    out.append("end")
    return "\n".join(out)


if __name__ == "__main__":
    a = sys.argv[1:]
    gangs = int(a[0])
    ai = [1, 2, 3][: gangs - 1]
    takings = None
    state = None
    for x in a[1:]:
        if x.startswith("ai="):
            ai = [int(v) for v in x[3:].split(",")]
        elif x.startswith("takings="):
            takings = [int(v) for v in x[8:].split(",")]
        elif x.startswith("state="):
            state = x[6:]
    print(spec(gangs, ai, "gwu" in a[1:], takings, "w2" + ("g" if "gwu" in a[1:] else "") + ("t" if takings else ""), state))
