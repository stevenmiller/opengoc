# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 54 b: emulator cases for the squad cursors of runs 52 / 53 (decompile-only until now), on "Week 25.011"
(EmuMarker spec files).

    python -I tools/run54b_cases.py squad > sq.spec     (Hood1C_tick 0x4C3DD0: the squad tick after a nested walk)
    python -I tools/run54b_cases.py police > po.spec    (Person12_tick 0x743CE0 / Person14_tick 0x5815C0, open fire)
    python -I tools/run54b_cases.py lieut > lt.spec     (Gangster_attack 0x4C8520 with a 0x1F / 0x1C in my squad)
    powershell -File tools\emustream.ps1 -Proj 6 -Out x.out -ScriptDir <frozen copy>\tools\ghidra_scripts re\original \
        "re\extract\state\Saved Games_Week 25.011.bin" x.spec Yre/notes/doors_r20.bin trig
    python -I tools/run54b_cases.py golden x.out > crates/sim/tests/run54b/<name>.txt

Rust: crates/sim/tests/run54b_goldens.rs (the case tables there must match the ones here).
"""
import sys

# ---------------------------------------------------------------------------------------------------------------
# 1. Gangster squad tick
# ---------------------------------------------------------------------------------------------------------------

L = 0x12B3  # gang 1 gangster (0x1C): the squad leader
X = 0x1302  # gang 2 gangster (0x1C): the one shot at
MEMBERS = [0x13A2, 0x1BC6, 0x1549, 0x1847, 0x133A, 0x18B7, 0x1A71, 0x1A70, 0x1788, 0x1654, 0x194C, 0x14E2, 0x1655,
           0x1A74]  # gang 1 hoods (0x1D) at (77, 92)
FIRE_FRAME = 6  # one before the wrap of the 7-frame fire animation


def squad_cases():
    """(name, members, firing member, far members, leader far, seed): run54b_goldens.rs SQUAD_CASES."""
    return [
        ("sq_0", 12, 2, [], False, 0x54B10000),
        ("sq_1", 5, 2, [], False, 0x54B11111),
        ("sq_2", 14, 0, [], False, 0x54B12222),
        ("sq_3", 14, 2, [4, 6], False, 0x54B13333),
        ("sq_4", 14, 10, [], False, 0x54B15555),
        ("sq_5", 10, 2, [], False, 0x54B10000),
        ("sq_6", 9, 2, [], False, 0x54B11111),
        ("sq_7", 12, 2, [], True, 0x54B12222),
        ("sq_8", 14, 1, [], False, 0x54B14444),
        ("sq_9", 14, 12, [], False, 0x54B12222),
        ("sq_10", 12, 2, [], False, 0x54B14444),
    ]


def person_reads(who):
    return ["read " + r for r in ["%s+44 1" % who, "%s+4 6" % who, "%s+e 4" % who, "%s+54 4" % who, "%s+54*+58 2" % who,
            "%s+54*+5c*+4 16" % who, "%s+54*+5c*+8*+40 4" % who]]


def squad():
    out = ["limit 300"]
    for name, n, k, far, lfar, seed in squad_cases():
        out += ["case " + name, "let l @%x" % L, "let x @%x" % X,
                "w $l+4 %x 2" % (90 if lfar else 77), "w $l+6 5c 2", "w $x+4 4d 2", "w $x+6 5c 2",
                "wm $l+150 ffffffff 1", "wm $x+150 fffffffe 0", "wm $l+64 ffffffff 80000"]
        for i, m in enumerate(MEMBERS[:n]):
            out += ["w #30000000 @%x 4" % m, "pre 45cf70 $l+114 #30000000", "w @%x+bc $l 4" % m]
            if i in far:
                out.append("w @%x+4 55 2" % m)
        for m in MEMBERS[:n]:
            out.append("w @%x+c4 9 1" % m)
        out.append("w $l+c4 9 1")
        out.append("pre 6f7360 $l $x")
        for i, m in enumerate(MEMBERS[:n]):
            out.append("pre 6f7360 @%x $x" % m)
            if i == k:
                out += ["pre 6f63f0 @%x 3" % m, "w @%x+f %x 1" % (m, FIRE_FRAME)]
            else:
                out.append("pre 6f63f0 @%x 5" % m)
        for m in MEMBERS[:n]:
            out.append("readpre @%x+44 1" % m)
        out += ["seed %x" % seed, "func 4c3dd0", "this $l"]
        out += ["read $l+11c 4", "read $l+11c**+40 4", "read $l+130 4", "read $x+11c 4", "read $x+130 4"]
        out += person_reads("$x") + person_reads("$l")
        for m in MEMBERS[:n]:
            out += person_reads("@%x" % m)
        out.append("end")
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------------------
# 2. Police / FBI squad cursors: Gangster_attack 0x4C8520 on an officer group, the squad open fire 0x7457B0 /
#    0x582EE0
# ---------------------------------------------------------------------------------------------------------------

DET = 0x10BB  # detective (0x12) at (126, 107), 9 policemen in +0x98
DET_EXTRA = [0x1106, 0x11DC, 0x10BD]  # detective 0x10B9's policemen (at (111, 107)), appended
LEAD = 0x1265  # FBI leader (0x14) at (111, 57), no agents in +0x94
AGENTS = [0x1246 + i for i in range(12)]  # FBI agents (0x13) at (111, 57)
BOSS_POS = {DET: (126, 107), LEAD: (111, 57)}
BASE_MEMBERS = {DET: 9, LEAD: 0}


def police_cases():
    """(name, kind, boss, extra members appended, far member indices, target, seed): run54b_goldens.rs POLICE_CASES.
    kind "att": Gangster_attack by 0x1302 (moved to the boss, +0x150 bit 0: near test) on the target;
    "fire": the boss's squad open fire on the target (0 = none) with the gang-1 gangster 0x12B3 as the target."""
    return [
        ("pa_0", "att", DET, [], [], 0x10C2, 0x54B20000),
        ("pa_1", "att", DET, DET_EXTRA, [], 0x10C2, 0x54B21111),
        ("pa_2", "att", DET, DET_EXTRA, [1, 4], DET, 0x54B22222),
        ("pa_3", "att", DET, DET_EXTRA[:1], [], 0x10E7, 0x54B23333),
        ("pa_4", "att", LEAD, AGENTS, [], AGENTS[0], 0x54B24444),
        ("pa_5", "att", LEAD, AGENTS[:5], [], LEAD, 0x54B25555),
        ("pa_6", "att", LEAD, AGENTS[:11], [0], AGENTS[3], 0x54B26666),
        ("of_0", "fire", DET, [], [], L, 0x54B27777),
        ("of_1", "fire", DET, DET_EXTRA, [], 0, 0x54B28888),
        ("of_2", "fire", LEAD, AGENTS[:4], [], L, 0x54B29999),
        ("of_3", "fire", LEAD, [], [], L, 0x54B2AAAA),
    ]


def boss_list(boss):
    return ("98", "a0", "b4") if boss == DET else ("94", "9c", "b0")


def police():
    out = ["limit 300"]
    for name, kind, boss, extra, far, tgt, seed in police_cases():
        lst, cur, flag = boss_list(boss)
        bx, by = BOSS_POS[boss]
        out += ["case " + name, "let d @%x" % boss, "let a @%x" % X]
        for m in extra:
            out += ["w #30000000 @%x 4" % m, "pre 45cf70 $d+%s #30000000" % lst, "w @%x+88 $d 4" % m,
                    "w @%x+4 %x 2" % (m, bx), "w @%x+6 %x 2" % (m, by)]
        for i in far:
            out.append("w $d+%s*%s*+4 %x 2" % (lst, "+4*" * i, bx + 8))
        if kind == "att":
            out += ["w $a+4 %x 2" % bx, "w $a+6 %x 2" % by, "seed %x" % seed, "func 4c8520", "this $a",
                    "arg @%x" % tgt]
            out += person_reads("$a")
        else:
            out += ["w @%x+4 %x 2" % (L, bx), "w @%x+6 %x 2" % (L, by)] if tgt else []
            # the started flag cleared first: a walk sets it again (the natural resting state is "at the end")
            out += ["w $d+%s 0 4" % flag, "readpre $d+%s 4" % cur, "readpre $d+%s 4" % flag]
            out += ["seed %x" % seed, "func %s" % ("7457b0" if boss == DET else "582ee0"), "this $d",
                    "arg %s" % ("@%x" % tgt if tgt else "0")]
        out += ["read $d+%s 4" % cur, "read $d+%s**+40 4" % cur, "read $d+%s 4" % flag]
        out += person_reads("$d")
        for i in range(BASE_MEMBERS[boss] + len(extra)):
            out += [r.replace("$m", "$d+%s*%s*" % (lst, "+4*" * i)) for r in person_reads("$m")]
        out.append("end")
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------------------
# 3. Gangster_attack with a gangster / lieutenant in my own squad (his slot +0x14C is 0x4C8520 again)
# ---------------------------------------------------------------------------------------------------------------

G2_HOODS = [0x134B, 0x13AA, 0x1343, 0x146F, 0x1301, 0x1345]  # gang 2 hoods (0x1D)
DET_MEMBERS = [0x10C2, 0x10E7, 0x1105, 0x1201, 0x117E, 0x190E, 0x11E4, 0x10E9, 0x1185]  # list order; 0x1185: no order


def ptick_cases():
    """(name, boss, agents appended (FBI), member delivering, gangster pending at the boss, seed):
    run54b_goldens.rs PTICK_CASES. Person12_tick 0x743CE0 / Person14_tick 0x5815C0 on the boss (bit 19 set), every
    one moved to (77, 92) with a stop goal (GoalList_push_stop(0, 12000)); the member's pending person +0x48 is the
    next member with code 4 (counter 7: delivered in this tick): the boss gets code 3 from an officer, picks his
    pending gangster 0x12B3 (code 0) and opens fire with the squad (the walk leaves the cursor at the end)."""
    return [
        ("pt_0", DET, [], 2, True, 0x54B50000),
        ("pt_1", DET, [], 0, True, 0x54B51111),
        ("pt_2", DET, [], 5, True, 0x54B52222),
        ("pt_3", DET, [], 2, False, 0x54B53333),
        ("pt_4", LEAD, AGENTS[:5], 1, True, 0x54B54444),
        ("pt_5", LEAD, AGENTS[:5], 1, False, 0x54B55555),
    ]


def ptick():
    out = ["limit 300"]
    for name, boss, extra, k, gp, seed in ptick_cases():
        lst, cur, flag = boss_list(boss)
        ms = (DET_MEMBERS if boss == DET else []) + extra
        out += ["case " + name, "let d @%x" % boss]
        for m in extra:
            out += ["w #30000000 @%x 4" % m, "pre 45cf70 $d+%s #30000000" % lst, "w @%x+88 $d 4" % m]
        for who in ["$d"] + ["@%x" % m for m in ms]:
            out += ["w %s+4 4d 2" % who, "w %s+6 5c 2" % who]
            if who != "@1185":
                out.append("pre 565c30 %s+54*+54 0 2ee0" % who)
        mk = ms[k]
        out += ["w @%x+48 @%x 4" % (mk, ms[(k + 1) % len(ms)]), "w @%x+4c 4 1" % mk, "w @%x+44 7 1" % mk]
        if gp:
            out += ["w @%x+4 4d 2" % L, "w @%x+6 5c 2" % L, "w $d+48 @%x 4" % L, "w $d+4c 0 1"]
        for m in ms:
            out.append("readpre @%x+44 1" % m)
        out += ["seed %x" % seed, "func %s" % ("743ce0" if boss == DET else "5815c0"), "this $d"]
        out += ["read $d+%s 4" % cur, "read $d+%s**+40 4" % cur, "read $d+%s 4" % flag]
        out += person_reads("$d")
        for m in ms:
            out += person_reads("@%x" % m)
        out.append("end")
    return "\n".join(out)


LT2 = 0x147B  # gang 2 lieutenant (0x1F)
GS2 = 0x1422  # gang 2 gangster (0x1C), +0x150 bit 0, weapon 9


def lieut_cases():
    """(name, my squad (ids), the gangster member, his squad, he is near (moved, +0x150 bit 0), target members,
    seed): run54b_goldens.rs LIEUT_CASES."""
    return [
        ("lt_0", [0x134B, LT2, 0x13AA], LT2, [0x1343, 0x146F], True, 5, 0x54B30000),
        ("lt_1", [0x134B, LT2, 0x13AA], LT2, [0x1343, 0x146F], False, 5, 0x54B31111),
        ("lt_2", [GS2, 0x134B], GS2, [0x1343], True, 12, 0x54B32222),
        ("lt_3", [LT2], LT2, [], True, 3, 0x54B33333),
        ("lt_4", [0x134B, 0x13AA, GS2, 0x1301], GS2, [0x1343, 0x146F, 0x1345], True, 0, 0x54B34444),
    ]


def lieut():
    out = ["limit 300"]
    for name, mine, g, gsq, near, nt, seed in lieut_cases():
        out += ["case " + name, "let a @%x" % X, "let t @%x" % L, "let g @%x" % g,
                "w $a+4 4d 2", "w $a+6 5c 2"]
        for m in MEMBERS[:nt]:
            out += ["w #30000000 @%x 4" % m, "pre 45cf70 $t+114 #30000000"]
        for h in mine:
            out += ["w #30000000 @%x 4" % h, "pre 45cf70 $a+114 #30000000", "w @%x+c4 9 1" % h]
        for h in gsq:
            out += ["w #30000000 @%x 4" % h, "pre 45cf70 $g+114 #30000000", "w @%x+c4 9 1" % h]
        if near:
            out += ["w $g+4 4d 2", "w $g+6 5c 2", "wm $g+150 ffffffff 1"]
        # his started flag cleared: his own walk sets it again
        out += ["w $g+130 0 4", "readpre $g+11c 4", "readpre $g+130 4"]
        out += ["seed %x" % seed, "func 4c8520", "this $a", "arg $t"]
        out += ["read $t+11c 4", "read $t+11c**+40 4", "read $t+130 4", "read $a+11c 4", "read $a+130 4",
                "read $g+11c 4", "read $g+11c**+40 4", "read $g+130 4"]
        for who in ["$a"] + ["@%x" % h for h in mine + gsq]:
            out += person_reads(who)
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "p ", "error ", "pre-call")):
            out.append(line)
    return "\n".join(out)


def golden_of(path, prefixes):
    """The golden lines of the cases whose names start with one of `prefixes` (comma separated); a case's "pre"
    lines come before its "case" line, its "read" lines after it."""
    out, pending, keep = [], [], False
    for line in golden(path).splitlines():
        if line.startswith("case "):
            keep = any(line.split()[1].startswith(x) for x in prefixes.split(","))
            if keep:
                out += pending + [line]
            pending = []
        elif line.startswith(("read ", "error ")):
            if keep:
                out.append(line)
        else:
            pending.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "golden":
        print(golden(sys.argv[2]) if len(sys.argv) < 4 else golden_of(sys.argv[2], sys.argv[3]))
    else:
        print({"squad": squad, "police": police, "lieut": lieut, "ptick": ptick}[cmd]())
