# SPDX-License-Identifier: GPL-3.0-or-later
r"""Spec generator for the week-boundary chain (docs/tick-compare.md, docs/week-diff-triage.md "Week-boundary
chain"): repeats the weekly turn -- Week_end 0x65FA00, the processing (0x6686C0, 0x4F4C60 0x57A260) and the gang
turns (0x6D6860 for gang 0, 0x6D6070 for the others) -- N times in one emulator session and writes the original's
own save (`Game_save` 0x65D320, EmuWeekSave.java "gamesave") after every week.

    python -I tools/week_chain_spec.py --out <work> --weeks 4 [--ticks 0] [--gangs 4] [--kind proc|end] > chain.spec

`--ticks k`: the full player loop -- k calls of Game_tick 0x663EF0 before each week's turn (24,000 = one game week
at speed 1; the emulator runs about 15 ticks/s). `--kind end` writes only Week_end (no processing, no gang turns).

The spec is the "pre" form of EmuWeekSave.java: the calls happen on the loaded game, the state carries over from
week to week, and only the saves are written; add the Week_end UI jumps (`python tools/weeksavecase.py args`) to the
headless command line as tools/run_week_oracle.ps1 does, and "trig" (and "grids" for the tick form). Paths inside
the spec are absolute and the outputs are the original's state, so keep them outside the repository.
"""
import argparse

JUMPS_NOTE = "add: " + " ".join([])  # the jumps come from tools/weeksavecase.py args


def spec(out, weeks, ticks, gangs, kind):
    out = out.rstrip("/")
    lines = ["case chain", "nodraws", "readpre #9008e4 4"]
    for w in range(1, weeks + 1):
        lines += ["pre 663ef0 g"] * ticks
        if ticks:
            lines += ["readpre #9008e4 4"]
        lines += ["pre 65fa00 g", "readpre g+16d0 1", "readpre g+16d1 1"]
        if kind == "proc":
            lines += ["readpre #9008e4 4", "pre 6686c0 g", "pre 4f4c60 g+2a0*", "pre 57a260 g+29c*",
                      "pre 6d6860 g+1fc*"]
            lines += ["pre 6d6070 g+%x*" % (0x1FC + 4 * i) for i in range(1, gangs)]
        lines += ["readpre #9008e4 4", "gamesave %s/w%d.bin" % (out, w)]
        if ticks and w < weeks:
            # the week-end box closes (`WeekEndDialog_update` 0x43DE20): the new week starts at the current game time
            # (+0x944) and the end-of-week flag +0x16E8 is cleared, so the next k ticks reach the next flag
            lines += ["w g+944 g+16dc* 4", "w g+16e8 0 1"]
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", required=True, help="the directory the checkpoints are written to (outside the repo)")
    ap.add_argument("--weeks", type=int, default=4)
    ap.add_argument("--ticks", type=int, default=0, help="Game_tick calls before each week (24,000 = one game week)")
    ap.add_argument("--gangs", type=int, default=4)
    ap.add_argument("--kind", choices=["proc", "end"], default="proc")
    a = ap.parse_args(argv)
    print(spec(a.out, a.weeks, a.ticks, a.gangs, a.kind), end="")


if __name__ == "__main__":
    main()
