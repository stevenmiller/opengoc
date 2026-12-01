# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 L4: AI-turn fuzz cases in the emulator (EmuMarker.java), for crates/sim/tests/run35_aifuzz.rs.

One computer gang's `Gang_ai_turn` 0x6D6070 (diplomacy, dissolve, hire, `Gang_ai_plan` 0x6D4690 and all it calls, the
week start of every lieutenant, meetings) is run from a saved emulator state with edits and a seed of the case; the
port does the same from the same save and the results are compared (probes, seed and order serial after, every
lieutenant's plans with serials and men counts).

1. Base states, one emulator run per save (one JVM each):
       python -I tools/aifuzzcase.py base <save> <state prefix> [played] > base.spec
       tools\emustream.ps1 -Proj 9 -Out base.out -ScriptDir <frozen scripts> re\original <unpacked save .bin> base.spec \
           Yre\notes\doors_r20.bin trig pc53 <python -I tools/aifuzzcase.py args [played]>
   "played": the save is a kept end-of-week file (tools/week3case.py: `Week_end` first with its UI jumps). The run
   saves "<prefix>_g<j>.st" right before `Gang_ai_turn` of each computer gang j = 1..3 and prints "seed"/"serial"
   lines there ("base g<j> seed=<hex> serial=<hex>"), and the processing's probes.
2. Cases (`run35_aifuzz::make_cases` writes `<dir>/<case>.spec` from the port's state at the same point):
       tools\emustream.ps1 -Proj 9 -Out <case>.out ... <case>.spec ... (same arguments)
3. `python -I tools/aifuzzcase.py golden <case>.out` -> the case's golden lines on stdout (Q lines "Q pc id seed",
   gang-object pcs with id 0; "plans" lines; "seed" and "serial" after; "crash <line>" when the original stopped).
"""
import re
import sys

PCS = [0x6DD950, 0x6D4690, 0x677DE0, 0x48F860, 0x4917D0, 0x48FF60, 0x496310, 0x6DBFE0, 0x6D6390, 0x6D87A0, 0x49C1A0,
       0x49CA80, 0x6D7080, 0x6D6DA0]
GANG = {0x6DD950, 0x6D4690, 0x677DE0, 0x6DBFE0, 0x6D6390, 0x6D7080, 0x6D6DA0}
SEED = "#9008e4"
SERIAL = "#79d59c"


def slot(i):
    return "g+%x*" % (0x1FC + 4 * i)


def week3():
    import importlib.util
    import os
    p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "week3case.py")
    s = importlib.util.spec_from_file_location("week3case", p)
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


def base(prefix, played, gangs=4, ai=(1, 2, 3)):
    out = ["case base", "nodraws", "readpre %s 4" % SEED, "readpre %s 4" % SERIAL]
    if played:
        out += ["pre 65fa00 g", "readpre %s 4" % SEED, "readpre %s 4" % SERIAL]
    steps = [("6686c0", "g"), ("4f4c60", "g+2a0*"), ("57a260", "g+29c*")]
    steps += [("6d6860", slot(i)) for i in range(gangs) if i not in ai]
    for f, t in steps:
        out += ["pre %s %s" % (f, t)]
    for j in ai:
        out += ["readpre %s 4" % SEED, "readpre %s 4" % SERIAL, "savestate %s_g%d.st" % (prefix, j)]
        if j != ai[-1]:
            out.append("pre 6d6070 %s" % slot(j))
    out += ["func 6d6070", "this %s" % slot(ai[-1])]
    for i in range(gangs):
        out.append("plansx g%d %s" % (i, slot(i)))
    out += ["read %s 4" % SEED, "read %s 4" % SERIAL, "end"]
    return "\n".join(out)


def args(played):
    a = ["Q%x" % p for p in PCS]
    if played:
        a = week3().JUMPS + a
    return " ".join(a)


def golden(path):
    """A case's lines: "chk <id> <+0x84>" (the edited people before the edit), "pseed" / "pserial" (after the
    edits), the Q probes of the turn, "ok", the plans lines, "seed" / "serial" after."""
    out, reads, started = [], [], False
    for ln in open(path, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "STOPPED":
            out.append("crash " + ln.strip())
            break
        if t[0] == "Q" and started:
            pc = int(t[1], 16)
            if pc in PCS:
                out.append("Q %x %x %s" % (pc, 0 if pc in GANG else int(t[3], 16), t[4]))
        elif t[0] in ("plans", "plansx"):
            # the frozen EmuMarker prints each plan's heap address after its id ("#<id>&<addr>"): dropped
            out.append(re.sub(r"&[0-9a-f]+", "", "plans " + " ".join(t[1:])))
        elif t[0] in ("read", "pre") and "=" in ln:
            v = int.from_bytes(bytes(int(x) for x in ln.split("=")[1].split()), "little")
            if t[0] == "read":
                reads.append((t[1], v))
            elif t[1] == SEED:
                out.append("pseed %x" % v)
                started = True
            elif t[1] == SERIAL:
                out.append("pserial %x" % (v & 0xFFFF))
            elif t[1].startswith("@") and t[1].endswith("+84"):
                out.append("chk %s %x" % (t[1][1:-3], v))
            elif t[1].endswith("*+18"):
                out.append("chkh %x" % v)
            elif t[1] == "$bt+4":
                out.append("chkt %x" % v)
            elif t[1] == "$hq+28":
                out.append("chkq %x" % v)
            elif t[1] == "g+1a4":
                # run 36 E3 "court": the jail count (+0xC of the list head) after the court
                out.append("chkj %x" % ((v >> 96) & 0xFFFFFFFF))
            elif t[1] == SEED + "+0":
                # run 36 E3 "surr": the seed after the set-up call
                out.append("chkr %x" % v)
        elif t[0] == "case" and "ok=" in ln:
            out.append("ok " + ("true" if "ok=true" in ln else "false"))
    for k, v in reads:
        if k.endswith("+518"):
            # run 43 J ("acase" cases): the gang's allowance after the turn
            out.append("allow %x" % (v & 0xFFFFFFFF))
            continue
        out.append("%s %x" % ("seed" if k == SEED else "serial", v & (0xFFFF if k == SERIAL else 0xFFFFFFFF)))
    return out


def multi(specs):
    """Run 36 F2: one EmuMarker spec of several case specs (each "case ... loadstate ... end"), for one JVM with the
    script argument "cleancase" (EmuMarker puts back the stack, registers and the heap above the load before each
    case, and prints "case <name> begin")."""
    return "\n".join(open(p).read().strip() for p in specs)


def split(path, out_dir):
    """Run 36 F2: the output of a "multi" run -> <out_dir>/<case>.out per case (the lines from its "case <name>
    begin" to the next one; lines before the first case go to every case, as in a run of its own)."""
    import os
    head, cur, parts = [], None, {}
    for ln in open(path, errors="replace"):
        t = ln.split()
        if len(t) == 3 and t[0] == "case" and t[2] == "begin":
            cur = t[1]
            parts[cur] = list(head)
            continue
        (parts[cur] if cur else head).append(ln)
    for name, lines in parts.items():
        with open(os.path.join(out_dir, name + ".out"), "w") as f:
            f.writelines(lines)
    print("%d cases" % len(parts))


def bases(path):
    """The seed / serial before each saved state of a base run ("base <state> <seed> <serial>")."""
    last = {}
    for ln in open(path, errors="replace"):
        t = ln.split()
        if len(t) > 2 and t[0] == "pre" and t[1] in (SEED, SERIAL):
            last[t[1]] = int.from_bytes(bytes(int(x) for x in ln.split("=")[1].split()), "little")
        elif t and t[0] == "savestate":
            print("base %s %x %x" % (t[1].split("/")[-1], last[SEED], last[SERIAL] & 0xFFFF))


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "base":
        print(base(a[1], "played" in a[2:]))
    elif a[0] == "args":
        print(args("played" in a[1:]))
    elif a[0] == "golden":
        print("\n".join(golden(a[1])))
    elif a[0] == "bases":
        bases(a[1])
    elif a[0] == "multi":
        print(multi(a[1:]))
    elif a[0] == "split":
        split(a[1], a[2])
