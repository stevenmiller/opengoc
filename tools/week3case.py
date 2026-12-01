# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 U: Week_end + the week processing of a save the port wrote at the end of a played week, in the emulator
(EmuMarker.java), for crates/sim/tests/run34_week3.rs (re/notes/run34_week3_handover.md).

    python -I tools/week3case.py spec [gangs] [ai=1,2,3] [state=<file>] [police] > w3.spec
    python -I tools/week3case.py args          (the jumps and probes for the command line)
    tools\emustream.ps1 -Proj 12 -Out w3.out -ScriptDir <frozen scripts> re\original \
        "re\extract\state\r34_week3_Week 25.011.bin" w3.spec Yre\notes\doors_r20.bin trig <args>
    python -I tools/week3case.py golden w3.out <out.txt>

The case: `Week_end` 0x65FA00 whole (this = game) with its UI calls jumped over (as run 34 I, docs/systems/
stubs_run34.md: `Sound_stop_all`, `Net_week_flush`, `Clock_week_reset_speed`, the window block 0x65FBE9..0x65FC21,
`HallOfFame_add`), then the steps of `WeekProcess_update` 0x7669D0 as tools/week2case.py: 0x6686C0(game),
0x4F4C60(game +0x2A0), 0x57A260(game +0x29C), `Gang_human_turn` 0x6D6860 (gang 0), `Gang_ai_turn` 0x6D6070 of the
computer gangs; "readpre" seeds between the steps; "state=" saves the emulated state after `Week_end`. After it
the "plans" lines of every gang and the seed.

Probes ("args"): "Q" at the 56 direct call sites of `Week_end` outside the jumped blocks (the seed after each step
is the probe at the next site) and at the processing functions of run 34 J's goldens (tools/week2golden.py PCS),
"nodraws" in the spec.

"golden": the Q lines (pc id seed; gang-object pcs with id 0, the call sites with id 0 and only where the seed
changed), the "readpre" seeds
("pre #9008e4 = ..") as "step <k> <seed>", the "plans" lines and "seed <hex>".
"""
import re
import sys

# CALL instructions of Week_end 0x65FA00..0x660882 (DisasmRange), without the jumped ones and the indirect calls
SITES = (
    "65fa9a 65fba4 65fc34 65fc4b 65fc54 65fcb1 65fd28 65fd2e 65fd57 65fdc7 65fe23 65fe62 65fe7c 65fed6 65feff 65ff76 "
    "65ff85 65ff94 65ffa3 65ffe2 65fffc 660003 66000e 66005b 660073 660087 66009f 6600b5 6600cd 6600d5 6600e3 6600f1 "
    "6600f8 660235 6603f3 66058e 66059a 6605b0 6605d0 6605ee 6605f9 660600 660609 660610 66061b 66067b 660709 660716 "
    "660735 660754 660773 66080a"
).split()
JUMPS = "J65fa4a:65fa4f J65fa55:65fa5a J65fa79:65fa7e J65fbe9:65fc21 J66071f:66072d".split()
PROC = [0x6DD950, 0x6D4690, 0x677DE0, 0x48F860, 0x4917D0, 0x48FF60, 0x496310, 0x6DBFE0, 0x6D6390, 0x6D87A0, 0x49C1A0, 0x49CA80]
GANG = {0x6DD950, 0x6D4690, 0x677DE0, 0x6DBFE0, 0x6D6390, 0x6DF710, 0x6D6860, 0x6D6070}


# run 35 K: the order serial global 0x79D59C read with each seed ("serial <k> <hex>" in the golden, "serial end" after
# the case)
SERIAL = "readpre #79d59c 4"
# run 35 K "police": the police lists after Week_end ("ids" lines; needs a private EmuMarker "idspre" read, see
# re/notes/run35_policeweek_handover.md)
POLICE = [(n, "g+29c*+%x" % o) for n, o in (("l118", 0x118), ("l138", 0x138), ("l158", 0x158), ("l178", 0x178), ("l198", 0x198), ("pool", 0x1B8))]


def spec(gangs, ai, state=None, police=False):
    slot = lambda i: "g+%x*" % (0x1FC + 4 * i)
    out = ["case w3", "nodraws", "readpre #9008e4 4", SERIAL, "pre 65fa00 g", "readpre #9008e4 4", SERIAL]
    if police:
        out += ["idspre %s %s" % p for p in POLICE]
    if state:
        out.append("savestate %s" % state)
    steps = [("6686c0", "g"), ("4f4c60", "g+2a0*"), ("57a260", "g+29c*")]
    steps += [("6d6860", slot(i)) for i in range(gangs) if i not in ai]
    steps += [("6d6070", slot(i)) for i in ai]
    for f, t in steps[:-1]:
        out += ["pre %s %s" % (f, t), "readpre #9008e4 4", SERIAL]
    out += ["func %s" % steps[-1][0], "this %s" % steps[-1][1]]
    for i in range(gangs):
        out.append("plans g%d %s" % (i, slot(i)))
    out += ["read #9008e4 4", "read #79d59c 4", "end"]
    return "\n".join(out)


def args():
    return " ".join(JUMPS + ["Q" + s for s in SITES] + ["Q%x" % p for p in PROC])


def golden(emu, dst):
    out, seed, k, last = [], None, 0, None
    sites = {int(s, 16) for s in SITES}
    for ln in open(emu, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "Q":
            pc = int(t[1], 16)
            if pc in sites:
                # the call sites: only where the seed changed (the loops over objects repeat a site)
                if t[4] != last:
                    out.append("Q %x 0 %s" % (pc, t[4]))
                    last = t[4]
                continue
            out.append("Q %x %x %s" % (pc, 0 if pc in GANG else int(t[3], 16), t[4]))
        elif t[0] == "pre" and t[1] == "#9008e4":
            b = [int(x) for x in t[3:7]]
            out.append("step %d %08x" % (k, b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24))
            k += 1
        elif t[0] in ("pre", "read") and t[1] == "#79d59c":
            # the serial read after a seed read: the index of that "step" ("serial end": after the case)
            out.append("serial %s %04x" % (k - 1 if t[0] == "pre" else "end", int(t[3]) | int(t[4]) << 8))
        elif t[0] == "ids":
            out.append(ln.rstrip("\n"))
        elif t[0] == "case" and "seed=" in ln:
            seed = re.search(r"seed=([0-9a-f]+)", ln).group(1)
        elif t[0] == "plans":
            out.append(ln.rstrip("\n"))
    out.append("seed %s" % seed)
    open(dst, "w", newline="\n").write("\n".join(out) + "\n")
    print(len(out), "lines")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        gangs = int(a[1]) if len(a) > 1 and a[1].isdigit() else 4
        ai, state = [1, 2, 3][: gangs - 1], None
        for x in a[1:]:
            if x.startswith("ai="):
                ai = [int(v) for v in x[3:].split(",")]
            elif x.startswith("state="):
                state = x[6:]
        print(spec(gangs, ai, state, "police" in a[1:]))
    elif a[0] == "args":
        print(args())
    elif a[0] == "golden":
        golden(a[1], a[2])
