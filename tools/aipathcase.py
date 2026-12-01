# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 U2: the week processing of an edited save in the emulator (EmuMarker.java), for
crates/sim/tests/run34_aipaths.rs (re/notes/run34_serials_handover.md).

    python -I tools/aipathcase.py spec > c.spec            (tools/week2case.py 4: human turn, AI gangs 1..3)
    python -I tools/aipathcase.py args                     (the probes for the command line)
    tools\emustream.ps1 -Proj 12 -Out c.out -ScriptDir <frozen scripts> re\original \
        "re\extract\state\r34_aipath_<case>.bin" c.spec Yre\notes\doors_r20.bin trig <args>
    python -I tools/aipathcase.py golden c.out crates/sim/tests/run34_aipaths/<case>.txt

Golden: "step0 <seed>" (the loader's seed, the first "readpre"), every "Q" probe of the whole processing (the human
turn included; the gang-object pcs with id 0), the "plans" lines and "seed <hex>" (after the last call). When the
emulated original stops on an error (the "sack" case: a whole-week plan's leader pick 0x49B540 finds nobody and
0x48FF60 calls Gangster_from_hood / vtable +8 on NULL), the golden ends with "crash <emulator line>" after the probes
before it.
"""
import importlib.util
import os
import re
import sys

PCS = [0x6D6860, 0x6DD950, 0x6D4690, 0x677DE0, 0x48F860, 0x4917D0, 0x48FF60, 0x496310, 0x6DBFE0, 0x6D6390, 0x6D87A0,
       0x49C1A0, 0x49CA80]
GANG = {0x6D6860, 0x6DD950, 0x6D4690, 0x677DE0, 0x6DBFE0, 0x6D6390}


def spec():
    p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "week2case.py")
    s = importlib.util.spec_from_file_location("week2case", p)
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m.spec(4, [1, 2, 3], name="aipath")


def golden(emu, dst):
    out, seed, step0 = [], None, None
    for ln in open(emu, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "STOPPED":
            out = ["step0 %s" % step0] + out + ["crash " + ln.strip()]
            open(dst, "w", newline="\n").write("\n".join(out) + "\n")
            print(len(out), "lines (crash)")
            return
        if t[0] == "pre" and t[1] == "#9008e4" and step0 is None:
            step0 = "%x" % int.from_bytes(bytes(int(v) for v in t[3:7]), "little")
        elif t[0] == "Q":
            pc = int(t[1], 16)
            if pc in PCS:
                out.append("Q %x %x %s" % (pc, 0 if pc in GANG else int(t[3], 16), t[4]))
        elif t[0] == "case" and "seed=" in ln:
            seed = re.search(r"seed=([0-9a-f]+)", ln).group(1)
        elif t[0] == "plans":
            out.append(ln.rstrip("\n"))
    out = ["step0 %s" % step0] + out + ["seed %s" % seed]
    open(dst, "w", newline="\n").write("\n".join(out) + "\n")
    print(len(out), "lines")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        print(spec())
    elif a[0] == "args":
        print(" ".join("Q%x" % pc for pc in PCS))
    elif a[0] == "golden":
        golden(a[1], a[2])
