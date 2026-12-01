# SPDX-License-Identifier: GPL-3.0-or-later
r"""Tile entity lists through the weekly turn and through ticks (run 30 piece C): EmuMarker.java specs whose
`tlist ... <label>` dumps (every tile list +0x20, head first) are compared with Rust by tests/run30_tile_lists.rs.

    python -I tools/tilelistcase.py week > week.spec     Block_tiles_week 0x557A40 on every block (1280 on
                                                        Week 25.011), seed 0x3B8, Objects_week 0x660B70,
                                                        Population_week 0x661160; a dump after each step
    python -I tools/tilelistcase.py week2 > week2.spec   (run 31 E) Block_tiles_week + Objects_week as "week" (dumps
                                                        b2, o2), then each from seed 0x3B8: the mayor weekly 0x4C32F0
                                                        (my), the police weekly 0x56D5E0 (pl), per gang vt +0x54
                                                        0x6D9F00 + Gang_week_update 0x6CFB30 (gw), Week_end step 21
                                                        without Junction_week (lw); needs the jumps WEEK2_JUMPS
    python -I tools/tilelistcase.py ticks <n> > t.spec   <n> whole Game_tick 0x663EF0 runs, a dump after each
    python -I tools/tilelistcase.py cleanticks <n> > c.spec   Block_tiles_week on every block (the street cleanup),
                                                        then <n> Game_tick runs; dumps "ct0" (after the cleanup), "ct1"..
    tools\ghidra.ps1 -Proj 14 EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin trig
    (week2: add the jumps J65fa24:6600fd J6601fb:660277 J6603e2:660873 = WEEK2_JUMPS to that command line)
    python -I tools/tilelistcase.py golden <emulator output ...> > crates/sim/tests/run30_tile_lists/golden.txt
    python -I tools/tilelistcase.py birds <emulator output of "ticks n"> > crates/sim/tests/run68h_bird_lists/golden.txt
                                                        (run 68 h: the lists holding birds, in full)

Run 32 B: EmuMarker loads the real sprite tables (people +0x858, vehicles +0x940) and runs the static constructors
(the router's bit grids), so the tick specs no longer write the fake people animation table of tools/markercase.py
(anim_table() stays for tools/tickdrawcase.py); the Rust test uses the real PeopleSprites.dat / vehicle tables.

`golden` keeps the people (type >= 0x10) and the trucks / cars / trams (0x0C..0x0E) of every dump; the first dump of
each output file lists every non-empty tile, each later one only the tiles that changed ("tl x y" alone = empty now).
The emulator output may be UTF-16 (PowerShell redirection) or UTF-8.
"""
import struct
import sys

ANIM = 0x30400000
STEP = 4
BLOCKS = 40 * 32  # Week 25.011
ALL = "tlist 0 0 999 999"


def anim_table():
    dirs, steps_at = ANIM + 0x1000, ANIM + 0x2000
    return ["fill #%x %s" % (ANIM, ("00000000" "08000000" + struct.pack("<I", dirs).hex()) * 256),
            "fill #%x %s" % (dirs, ("00000000" "06000000" "00000000" + struct.pack("<I", steps_at).hex()) * 8),
            "fill #%x %s" % (steps_at, ("%02x" % STEP) * 6 + "0000"), "w g+858 #%x 4" % ANIM]


def week():
    out = ["case wk", "seed 3b8"]
    out += ["pre 557a40 g*+%x*" % (4 * i) for i in range(BLOCKS)]
    out += [ALL + " bt", "seed 3b8", "pre 660b70 g", ALL + " ow", "func 661160", "this g", "end", ALL + " pw"]
    return "\n".join(out)


# Week_end 0x65FA00 run as step 21 alone: after the prologue (ESI = game) jump to step 21 (0x6600FD, the vt +0x50
# walk of lists +0xE4 / +0x104), skip Junction_week (list +0xC4, 0x6601FB..0x660277: its draws are left out on both
# sides), and after the walk of lists +0x27C / +0x64 / +0x124 jump to the epilogue (0x660873). Only Week_end passes
# these addresses, so the jumps do not touch the other calls of the run.
WEEK2_JUMPS = "J65fa24:6600fd J6601fb:660277 J6603e2:660873"


def week2():
    out = ["case wk2", "seed 3b8"]
    out += ["pre 557a40 g*+%x*" % (4 * i) for i in range(BLOCKS)]
    out += [ALL + " b2", "seed 3b8", "pre 660b70 g", ALL + " o2"]
    # mayor g+0x2A4 and police g+0x29C: Week_end calls vt +0x50 of their part at +0x48 (ECX = object + 0x48)
    out += ["seed 3b8", "pre 4c32f0 g+2a4*+48", ALL + " my"]
    out += ["seed 3b8", "pre 56d5e0 g+29c*+48", ALL + " pl"]
    out.append("seed 3b8")
    for k in range(4):
        out += ["pre 6d9f00 g+%x*" % (0x1FC + 4 * k), "pre 6cfb30 g+%x*" % (0x1FC + 4 * k)]
    out += [ALL + " gw", "seed 3b8", "pre 65fa00 g", ALL + " lw"]
    return "\n".join(out)


def ticks(n):
    out = ["case tk"]  # run 32 B: EmuMarker loads the real sprite tables
    for k in range(1, n + 1):
        out += ["pre 663ef0 g", "%s t%d" % (ALL, k)]
    return "\n".join(out)


def cleanticks(n):
    out = ["case ct"]  # run 32 B: EmuMarker loads the real sprite tables
    out += ["pre 557a40 g*+%x*" % (4 * i) for i in range(BLOCKS)]
    out.append(ALL + " ct0")
    for k in range(1, n + 1):
        out += ["pre 663ef0 g", "%s ct%d" % (ALL, k)]
    return "\n".join(out)


def keep(entry):
    k = int(entry.split(":")[0], 16)
    return k >= 0x10 or 0x0C <= k <= 0x0E


def read_text(path):
    raw = open(path, "rb").read()
    if raw[:2] == bytes([0xFF, 0xFE]) or (len(raw) > 1 and raw[1] == 0):
        return raw.decode("utf-16-le", "replace")
    return raw.decode("utf-8", "replace")


def golden(paths):
    out = ["# Emulator (EmuMarker.java tlist, tools/tilelistcase.py, run 30 C): tile lists of Week 25.011 through the week",
           "# steps and through Game_tick runs; people and vehicles only, deltas per dump. tests/run30_tile_lists.rs."]
    for path in paths:
        prev, cur, label = {}, {}, None

        def flush():
            for t in sorted(set(prev) | set(cur), key=lambda t: (t[1], t[0])):
                if prev.get(t) != cur.get(t):
                    out.append(" ".join(["tl", str(t[0]), str(t[1])] + cur.get(t, [])))

        text = read_text(path)
        raw = "EmuMarker.java> " in text  # the headless log, or (run 32 B) the ghidra.ps1 output without the prefix
        for line in text.splitlines():
            if raw:
                if "EmuMarker.java> " not in line:
                    continue
                line = line.split("EmuMarker.java> ", 1)[1]
            line = line.replace("(GhidraScript)", "").strip().lstrip("﻿")
            p = line.split()
            if p and p[0] == "tlist":
                if label is not None:
                    flush()
                    prev = cur
                cur, label = {}, p[1]
                out.append(line)
            elif p and p[0] == "tl" and label is not None:
                v = [e for e in p[3:] if keep(e)]
                if v:
                    cur[(int(p[1]), int(p[2]))] = v
            elif p and p[0] == "case":
                out.append("# " + line)
        if label is not None:
            flush()
    return "\n".join(out)


def birds(paths):
    """Run 68 h: of each dump, every tile list holding a bird (type 6: a flock's leader or follower), in full: the
    birds, people and vehicles (crates/sim/tests/run68h_bird_lists.rs)."""
    out = ["# Emulator (EmuMarker.java tlist, tools/tilelistcase.py birds, run 68 h): tile lists of Week 25.011 through",
           "# Game_tick runs; every list holding a bird (type 6), birds, people and vehicles, head first."]
    for path in paths:
        text = read_text(path)
        raw = "EmuMarker.java> " in text
        for line in text.splitlines():
            if raw:
                if "EmuMarker.java> " not in line:
                    continue
                line = line.split("EmuMarker.java> ", 1)[1]
            line = line.replace("(GhidraScript)", "").strip().lstrip("﻿")
            p = line.split()
            if p and p[0] == "tlist":
                out.append(line)
            elif p and p[0] == "tl" and any(e.startswith("6:") for e in p[3:]):
                out.append(" ".join(p[:3] + [e for e in p[3:] if keep(e) or e.startswith("6:")]))
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "birds":
        print(birds(sys.argv[2:]))
        sys.exit(0)
    if sys.argv[1] == "week":
        print(week())
    elif sys.argv[1] == "week2":
        print(week2())
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2:]))
    elif sys.argv[1] == "cleanticks":
        print(cleanticks(int(sys.argv[2])))
    elif sys.argv[1] == "ticks":
        print(ticks(int(sys.argv[2])))
