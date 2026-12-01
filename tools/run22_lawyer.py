# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the lawyer's orders (run 22 piece F, crates/sim/tests/run22_lawyer.rs) on the real save
"Week 25.011": bribe officials 0x75F940, employ police 0x75FFF0, the policeman search 0x7607C0, Detective_bribe
0x74A090 and run for office / drop out (Hood1B_tick 0x75E0E0 with order 0x28 / 0x2B).

    python -I tools/run22_lawyer.py gen > crates/sim/tests/run22_lawyer/cases.txt
    python -I tools/run22_lawyer.py spec crates/sim/tests/run22_lawyer/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 9 EmuSteps.java "<game dir>" "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/run22_lawyer.py golden emu.txt > crates/sim/tests/run22_lawyer/golden.txt

Case line: NAME op=<29|26|28|2b|search|detbribe> me=<lawyer id> gang=<id> seed=<hex> [phase= flags= timer= pos=x,y
tgt=<id> intel=I hf=<id>:<hostility>:<fear>,... ev=<field>:<id> (police event 0 field = that person) grid=1 (the
order's area = the gang's territory +0x54C) mepos=x,y paid=<id>:<bits +0x90> det=<id> slots=<ids or ->]. The lawyer
gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54 with type op, flag word
(phase << 10) | flags, timer +8, place (x, y, 0x30, 0x30) and target +0x1C. Gang objects: 12AE 12AF 12B0 12B1
(index 0..3).
"""
import random
import sys

ORDER = 0x30000000
SPOT = 0x30001000
MEET = 0x30002000
GPTR = 0x30003000
GANGS = [0x12AE, 0x12AF, 0x12B0, 0x12B1]
LAWYERS = [(0x13AD, 0x12B0), (0x12EB, 0x12AE), (0x14D4, 0x12AF)]
# officials: (id, home)
JUDGE, ATTORNEY, MAYOR, CHIEF, DET, COP = 0x109B, 0x10A7, 0x10A6, 0x10B4, 0x10B5, 0x10B6
HOMES = {JUDGE: (111, 107), ATTORNEY: (111, 107), MAYOR: (111, 107), CHIEF: (126, 107), DET: (126, 107), COP: (126, 107)}


def gen():
    rng = random.Random(0x75F940)
    out = []
    k = 0

    def add(op, me, gang, **kv):
        nonlocal k
        parts = ["l22_%d" % k, "op=%s" % op, "me=%x" % me, "gang=%x" % gang, "seed=%x" % rng.randrange(1 << 31)]
        for a, b in kv.items():
            parts.append("%s=%s" % (a, b))
        out.append(" ".join(parts))
        k += 1

    for me, gang in LAWYERS:
        intel = rng.randrange(60, 200)
        # bribe officials, phase 0: each kind of target, an unbribable one (another lawyer)
        for t in (JUDGE, ATTORNEY, MAYOR, CHIEF, DET, COP, 0x14D4 if me != 0x14D4 else 0x13AD):
            add("29", me, gang, phase=0, flags=0x20, timer=0, pos="0,0", tgt="%x" % t, intel=intel)
        # phase 1 at the home tile: accepted (hostility low) and refused (hostility high, fear low)
        for t in (JUDGE, ATTORNEY, MAYOR, CHIEF, DET, COP):
            hx, hy = HOMES[t]
            h = rng.randrange(0, 0x60)
            add("29", me, gang, phase=1, flags=0x20, timer=0, pos="%d,%d" % (hx, hy), tgt="%x" % t, intel=intel,
                hf="%x:%d:%d" % (t, h, rng.randrange(0, 256)))
            add("29", me, gang, phase=1, flags=0x20, timer=0, pos="%d,%d" % (hx, hy), tgt="%x" % t, intel=intel,
                hf="%x:%d:%d" % (t, rng.randrange(0xF0, 0x100), rng.randrange(0, 0x10)))
        # accepted with an event: detective investigating event 0, judge / attorney of event 0
        for t, f in ((DET, "2c"), (JUDGE, "30"), (ATTORNEY, "34")):
            hx, hy = HOMES[t]
            add("29", me, gang, phase=1, flags=0x20, timer=0, pos="%d,%d" % (hx, hy), tgt="%x" % t, intel=intel,
                hf="%x:%d:%d" % (t, rng.randrange(0, 0x40), rng.randrange(0, 256)), ev="%s:%x" % (f, t))
        # phase 1 not at a building, phase 2 timer running / over, done
        add("29", me, gang, phase=1, flags=0x20, timer=0, pos="127,146", tgt="%x" % JUDGE, intel=intel)
        add("29", me, gang, phase=2, flags=0x20, timer=rng.randrange(1, 3000), pos="111,107", tgt="%x" % JUDGE, intel=intel)
        add("29", me, gang, phase=2, flags=0x20, timer=0, pos="111,107", tgt="%x" % JUDGE, intel=intel)
        add("29", me, gang, phase=1, flags=0x21, timer=0, pos="111,107", tgt="%x" % JUDGE, intel=intel)
        # employ police: phase 0 in the gang's territory; phase 1 with the detective 10B5 (members 10B6 11D0 11B5),
        # once with the detective and a member already on the payroll
        for _ in range(2):
            add("26", me, gang, phase=0, flags=0x20, timer=0, pos="0,0", tgt="0", intel=intel, grid=1)
        add("26", me, gang, phase=1, flags=0x20, timer=0, pos="71,97", tgt="%x" % DET, intel=intel)
        gi = GANGS.index(gang)
        add("26", me, gang, phase=1, flags=0x20, timer=0, pos="71,97", tgt="%x" % DET, intel=intel,
            paid="%x:%x,%x:%x" % (DET, 1 << gi, 0x11D0, 1 << gi))
        # Detective_bribe on 10B5 / 1195 (accepted, refused by hostility - fear)
        for det in (DET, 0x1195):
            add("detbribe", me, gang, det="%x" % det, intel=intel, hf="%x:%d:%d" % (det, 0x40, 0x30))
            add("detbribe", me, gang, det="%x" % det, intel=intel, hf="%x:%d:%d" % (det, 0xFF, 0))
        # the policeman search from places around squads
        for (x, y) in ((86, 67), (84, 66), (88, 70), (93, 73), (90, 76), (86, 92), (97, 86), (100, 72), (127, 147)):
            add("search", me, gang, mepos="%d,%d" % (x, y), intel=intel)
        # run for office / drop out: the election as saved (week 6, two civilians), with gang 12AE entered, with
        # this gang entered
        for op in ("28", "2b"):
            add(op, me, gang, slots="-")
            add(op, me, gang, slots="12ae" if gang != 0x12AE else "12af")
            add(op, me, gang, slots="12af,%x" % gang if gang != 0x12AF else "12ae,%x" % gang)
    # the search next to policemen / detectives standing on street tiles (second batch, own names)
    rng2 = random.Random(0x7607C0)
    for i, (x, y) in enumerate(((68, 97), (70, 95), (103, 92), (100, 92), (112, 59), (108, 107), (122, 105),
                                (160, 86), (157, 92), (162, 80))):
        me, gang = LAWYERS[i % 3]
        out.append("l22s_%d op=search me=%x gang=%x seed=%x mepos=%d,%d" % (i, me, gang, rng2.randrange(1 << 31), x, y))
    # Hood1B_tick with a walk head goal (Path_plan from mepos to dest) during employ police: the search, the meeting
    # spot, Detective_bribe on 113E (at 70,97), the lawyer's watch and walk (accepted / refused)
    for i, (h, f) in enumerate(((0x40, 0x30), (0xFF, 0), (0x30, 0x30))):
        me, gang = LAWYERS[i % 3]
        out.append("l22w_%d op=walk me=%x gang=%x seed=%x mepos=68,97 dest=64,97 intel=150 hf=113e:%d:%d det=113e" % (
            i, me, gang, rng2.randrange(1 << 31), h, f))
    return "\n".join(out)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


PERSON_READS = ["+18 4", "+1c 4", "+90 1"]


def spec(path):
    out = ["limit 600"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        me = int(kv["me"], 16)
        gang = int(kv["gang"], 16)
        op = kv["op"]
        out += ["case " + name, "let me @%x" % me, "let gang @%x" % gang, "let o #%x" % ORDER, "let p @10b4",
                "let e0 $p+b0**"]
        for i, g in enumerate(GANGS):
            out.append("w #%x @%x 4" % (GPTR + 4 * i, g))
        people = set()
        if "intel" in kv:
            out.append("w $me+80 %x 1" % int(kv["intel"]))
        if "hf" in kv:
            gi = GANGS.index(gang)
            for h in kv["hf"].split(","):
                pid, hh, ff = h.split(":")
                out += ["w @%s+%x %x 1" % (pid, 0x18 + gi, int(hh)), "w @%s+%x %x 1" % (pid, 0x1C + gi, int(ff))]
                people.add(pid)
        if "paid" in kv:
            for h in kv["paid"].split(","):
                pid, b = h.split(":")
                out.append("w @%s+90 %s 1" % (pid, b))
                people.add(pid)
        if "ev" in kv:
            f, pid = kv["ev"].split(":")
            out.append("w $e0+%s @%s 4" % (f, pid))
        reads = []
        if op in ("29", "26"):
            x, y = (int(v) for v in kv["pos"].split(","))
            out += ["pre 568670 $o", "w $o+10 %x 1" % int(op, 16),
                    "w $o+c %x 2" % ((int(kv["phase"]) << 10) | int(kv["flags"])),
                    "w $o+8 %x 2" % (int(kv["timer"]) & 0xFFFF), "w $o+14 %x 2" % x, "w $o+16 %x 2" % y,
                    "w $o+18 30 1", "w $o+19 30 1"]
            if kv["tgt"] != "0":
                out.append("w $o+1c @%s 4" % kv["tgt"])
                people.add(kv["tgt"])
            if kv.get("grid") == "1":
                out.append("pre 4121d0 $o+28 $gang+54c")
            out.append("w $me+54 $o 4")
            if op == "26" and kv["tgt"] != "0":
                for m in ("10b6", "11d0", "11b5"):
                    people.add(m)
            out += ["seed %s" % kv["seed"], "func %s" % ("75f940" if op == "29" else "75fff0"), "this $me"]
            reads += ["$o+8 2", "$o+c 2", "$o+14 6", "$gang+514 4", "$gang+500 4", "$me+d8 4", "$e0+14 1", "$e0+28 1"]
            reads += ["#7c0038*+428 4"]
            out.append("goals me $o+54 4")
            if op == "26" and kv["tgt"] != "0":
                out.append("goals d @%s+54*+54 3" % kv["tgt"])
        elif op == "search":
            x, y = (int(v) for v in kv["mepos"].split(","))
            out += ["w $me+4 %x 2" % x, "w $me+6 %x 2" % y, "w $me+8 30 1", "w $me+9 30 1",
                    "seed %s" % kv["seed"], "func 7607c0", "this $me"]
            reads += ["$eax+40 4"]
        elif op == "walk":
            x, y = (int(v) for v in kv["mepos"].split(","))
            dx, dy = (int(v) for v in kv["dest"].split(","))
            people.add(kv["det"])
            out += ["pre 568670 $o", "w $o+10 26 1", "w $o+c 20 2", "w $me+54 $o 4",
                    "w $me+4 %x 2" % x, "w $me+6 %x 2" % y, "w $me+8 30 1", "w $me+9 30 1",
                    "w #%x %x 2" % (MEET, dx), "w #%x %x 2" % (MEET + 2, dy), "w #%x 30 1" % (MEET + 4),
                    "w #%x 30 1" % (MEET + 5), "pre 407068 $o+54 $me+4 #%x 0 0" % MEET, "w $me+44 1 1",
                    "seed %s" % kv["seed"], "func 75e0e0", "this $me"]
            reads += ["$o+c 2", "$o+14 6", "$me+4 6"]
            out.append("goals me $o+54 4")
            out.append("goals d @%s+54*+54 3" % kv["det"])
        elif op == "detbribe":
            det = kv["det"]
            people.add(det)
            out += ["pre 404aac #%x @%s+4" % (SPOT, det), "pre 40681b #%x" % SPOT, "pre 404656 #%x #%x" % (SPOT, MEET),
                    "readpre #%x 24" % SPOT, "seed %s" % kv["seed"], "func 74a090", "this @%s" % det, "arg $me",
                    "arg #%x" % SPOT]
            reads += ["$eax 4", "@%s+c0 4" % det]
            out.append("goals d @%s+54*+54 3" % det)
            out.append("goals m0 @%s+98**+54*+54 3" % det)
        else:
            # run for office / drop out through Hood1B_tick (no goals, order op, no queue)
            if kv["slots"] != "-":
                ids = kv["slots"].split(",")
                for i, s in enumerate(ids):
                    out.append("w g+%x @%s 4" % (0x2568 + 4 * i, s))
                out.append("w g+255c %x 1" % (2 + len(ids)))
            out += ["pre 568670 $o", "w $o+10 %x 1" % int(op, 16), "w $o+c 20 2", "w $me+54 $o 4",
                    "seed %s" % kv["seed"], "func 75e0e0", "this $me"]
            reads += ["g+255c 1", "g+2568 16", "$gang+4cb 1", "#7c0038*+428 4", "#7c0038*+440*+4 4",
                      "#7c0038*+440*+8* 1"]
        for pid in sorted(people):
            for r in PERSON_READS:
                reads.append("@%s%s" % (pid, r))
        reads.append("#%x 16" % GPTR)
        for r in reads:
            e, n = r.split()
            if e != "$eax" and not e.startswith("$eax"):
                out.append("readpre %s %s" % (e, n))
            out.append("read %s %s" % (e, n))
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ")):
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
