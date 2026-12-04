# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 M3: the field-by-field weekly compare (crates/sim/tests/run35_week_fields.rs): the emulated original's
`Week_end` (and the week processing) on a shipped save, then its `Game_save` 0x65D320 written to a file
(EmuWeekSave.java "gamesave", tools/emuweeksave.ps1).

    python -I tools/weeksavecase.py spec end <out.bin>          Week_end alone, then the save
    python -I tools/weeksavecase.py spec proc <out.bin> [gangs] Week_end + the processing (as tools/week3case.py:
                                                                0x6686C0, 0x4F4C60, 0x57A260, Gang_human_turn of
                                                                gang 0, Gang_ai_turn of gangs 1..gangs-1), then the save
    python -I tools/weeksavecase.py args                        the UI jumps of Week_end (run 34 I)
    tools\emuweeksave.ps1 -Proj 20 -Out w.out -ScriptDir <frozen scripts> re\original \
        "re\extract\state\Saved Games_Week 25.011.bin" w.spec Yre\notes\doors_r20.bin trig pc53 <args>

The "gamesave" line of the output gives the seed after the save; the Rust test checks it too.
"""
import sys

JUMPS = "J65fa4a:65fa4f J65fa55:65fa5a J65fa79:65fa7e J65fbe9:65fc21 J66071f:66072d".split()


def spec(kind, out, gangs=3):
    slot = lambda i: "g+%x*" % (0x1FC + 4 * i)
    s = ["case ws_" + kind, "nodraws", "readpre #9008e4 4", "pre 65fa00 g",
         "readpre g+16d0 1", "readpre g+16d1 1", "readpre g+16d4 4", "readpre #9008e4 4"]
    if kind == "proc":
        steps = [("6686c0", "g"), ("4f4c60", "g+2a0*"), ("57a260", "g+29c*"), ("6d6860", slot(0))]
        steps += [("6d6070", slot(i)) for i in range(1, gangs)]
        for f, t in steps:
            s += ["pre %s %s" % (f, t), "readpre #9008e4 4"]
    s.append("gamesave " + out)
    return "\n".join(s)


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        print(spec(a[1], a[2], int(a[3]) if len(a) > 3 else 3))
    elif a[0] == "args":
        print(" ".join(JUMPS))
