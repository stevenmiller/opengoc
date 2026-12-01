# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator cases for `Leader_week` 0x580360 (FBI leader, type 0x14) on "Week 25.011" (run 35 H;
crates/sim/tests/run35_fbi_leader.rs, Rust `sim::police_week::leader_week`).

    python -I tools/run35_fbi_leader_cases.py spec > crates/sim/tests/run35_fbi_leader/cases.spec
    powershell -File tools\emustream.ps1 -Proj 9 -Out c.out -ScriptDir <frozen git-archive copy>\tools\ghidra_scripts re\original \
        "re\extract\state\Saved Games_Week 25.011.bin" crates\sim\tests\run35_fbi_leader\cases.spec
    python -I tools/run35_fbi_leader_cases.py golden c.out > crates/sim/tests/run35_fbi_leader/golden.txt
    python -I tools/run35_fbi_leader_cases.py report > r.spec    (run 35 L: report entries of the prisoner cases;
        golden run35_fbi_leader/report.txt, same emulator call and "golden" filter)

Leader 0x1265 (the save's one leader: route kind 0x21, event 0x147 = racket kind 0x39 at (27, 12), state 2,
evidence 0x50, timer 6) with his event edited (kind, evidence, state, timer, investigator, place, victim), with a
prisoner +0xB8 (a hood, a gangster with two hoods appended to his +0x114 by 0x45CF70, an accountant, without the
event: the police event decides), and an arrest team made by `Fbi_start_arrest_team` 0x4F6ED0 on the first FBI event
(route kind 0x15 kept / changed to 0x21 / queue emptied). Each case reads the FBI lists, game list +0x24, the pool's
last agent, the leader, his route, the event, the order serial 0x79D59C and the prisoners.
"""
import os
import re
import sys

# The ids are those of the author's save "Week 25.011" (the defaults). To record on another save set (hex ids, no 0x):
#   GOC_FBI_LEADER (1265)   the FBI leader whose event is edited         GOC_FBI_HOOD (12b6)       a hood prisoner
#   GOC_FBI_GANGSTER (132f) a gangster prisoner                          GOC_FBI_H1 / GOC_FBI_H2 (12b7 / 12b8) two hoods
#   GOC_FBI_ACCOUNTANT (155f)  an accountant prisoner                    GOC_FBI_POLICE (1864)  a person named by a police event
#   GOC_FBI_COP (1249)      the killed policeman of the cop-killing case
#   GOC_FBI_RACKET_KIND     (hex) if set, the racket_* cases first write this event kind (the leader's event of another
#                           save need not be a racket event); the port side must do the same edit.
def _id(name, default):
    return os.environ.get(name) or default


LEADER = _id("GOC_FBI_LEADER", "1265")
HOOD = _id("GOC_FBI_HOOD", "12b6")
GANGSTER = _id("GOC_FBI_GANGSTER", "132f")
H1 = _id("GOC_FBI_H1", "12b7")
H2 = _id("GOC_FBI_H2", "12b8")
ACCOUNTANT = _id("GOC_FBI_ACCOUNTANT", "155f")
POLICE = _id("GOC_FBI_POLICE", "1864")
COP = _id("GOC_FBI_COP", "1249")
RACKET_KIND = os.environ.get("GOC_FBI_RACKET_KIND")

COMMON = [f"let l @{LEADER}", "let f $l+8c*", "let e $l+bc*"]
READS = ["read $f+b8 16", "read $f+d8 16", "read $f+f8 16", "read g+24 16", "read #79d59c 2",
         "read $f+dc**+a 1", "read $f+dc**+40 4", "read $f+dc**+24 4", "read $f+dc**+70 4", "read $f+dc**+88 12",
         "read $f+dc**+4 6"]


def lead_reads(v):
    return [f"read ${v}+{x}" for x in ["a 1", "24 4", "b4 4", "b8 4", "bc 4", "94 16", "54 4", "54*+c 4", "54*+10 1",
                                       "54*+58 2", "7c 4"]]


def cases():
    c = []

    def case(name, body, leader="l", ev="e", extra=()):
        c.append((name, body, leader, ev, list(extra)))

    nonr = ["w $e+6 10 1"]
    rk = [f"w $e+6 {RACKET_KIND} 1"] if RACKET_KIND else []
    case("keep", [])
    case("racket_big", rk + ["w $e+24 400 4"])
    case("s1_solved", nonr + ["w $e+24 200 4", "wm $e+14 ffffffe0 1"])
    case("s2_kept", nonr + ["w $e+24 0 4", "w $e+28 5 1"])
    case("s1_kept", nonr + ["w $e+24 0 4", "w $e+28 5 1", "wm $e+14 ffffffe0 1"])
    case("s2_out_of_time", nonr + ["w $e+24 0 4", "w $e+28 0 1"])
    case("s3", nonr + ["wm $e+14 ffffffe0 3"])
    case("other_investigator", nonr + ["w $e+2c 0 4"])
    case("racket_tile_solved", rk + ["w $e+0 1b 2", "w $e+2 7 2", "w $e+24 200 4"])
    case("racket_no_tile_kept", rk + ["w $e+0 0 2", "w $e+2 0 2", "w $e+28 5 1"])
    case("racket_no_tile_out", rk + ["w $e+0 0 2", "w $e+2 0 2", "w $e+28 0 1"])
    case("copkill_solved", ["w $e+6 1a 1", "w $e+24 200 4", f"w $e+44 @{COP} 4"], extra=["read $e+10**+a0 4"])
    P = "read $e+c 1"
    case("pris_hood", [f"let p @{HOOD}", "w $l+b8 $p 4"], extra=[P, "read $e+10*+4*+40 4", "read $f+f8**+40 4", "who P $p"])
    case("pris_gangster", [f"let G @{GANGSTER}", f"let h1 @{H1}", f"let h2 @{H2}", "w $l+b8 $h1 4", "pre 45cf70 $G+114 $l+b8",
                           "w $l+b8 $h2 4", "pre 45cf70 $G+114 $l+b8", "w $l+b8 $G 4"],
         extra=[P, "read $e+10*+4*+40 4", "read $e+10*+8*+40 4", "read $e+10*+c*+40 4", "read $f+f8**+40 4",
                "read $f+f8*+4**+40 4", "read $f+f8*+4*+4**+40 4", "who G $G", "who H1 $h1", "who H2 $h2"])
    case("pris_accountant", [f"let p @{ACCOUNTANT}", "w $l+b8 $p 4"],
         extra=[P, "read $e+10*+4*+40 4", "read $f+f8**+40 4", "read $p+ac 4", "who P $p"])
    case("pris_noevent_police", [f"let p @{POLICE}", "w $l+b8 $p 4", "w $l+bc 0 4"], extra=["read $f+f8**+40 4", "who P $p"])
    case("pris_noevent_gangster", [f"let G @{GANGSTER}", f"let h1 @{POLICE}", f"let h2 @{H1}", "w $l+b8 $h1 4",
                                   "pre 45cf70 $G+114 $l+b8", "w $l+b8 $h2 4", "pre 45cf70 $G+114 $l+b8", "w $l+b8 $G 4",
                                   "w $l+bc 0 4"],
         extra=["read $f+f8**+40 4", "read $f+f8*+4* 4", "who G $G", "who H1 $h1", "who H2 $h2"])
    arr = ["let a $f+138**", "seed 35a00000", "pre 4f6ed0 $f $a", "let n $f+bc**"]
    case("arrest_other", arr, leader="n", ev="a")
    case("arrest_inv_dropped", arr + ["w $n+7c*+10 21 1"], leader="n", ev="a")
    case("arrest_inv_kept", arr + ["w $n+7c*+10 21 1", "w $a+2c $n 4", "w $a+6 10 1", "w $a+24 0 4", "w $a+28 5 1"],
         leader="n", ev="a")
    case("arrest_noroute", arr + ["w $n+7c 0 4"], leader="n", ev="a")
    return c


def spec():
    out = ["limit 300"]
    for i, (name, body, leader, ev, extra) in enumerate(cases()):
        out += [f"case {name}"] + COMMON + body
        out += ["func 580360", f"this ${leader}", "seed %x" % (0x35000000 + i * 0x1111)]
        out += READS + lead_reads(leader) + [f"read ${ev} 48"] + extra + ["end"]
    return "\n".join(out)


def report_reads():
    """Run 35 L: the last-week report (global 0x7C0038) after the call: the entry count +0x428 (before: "pre"), and
    the last four entries from the tail +0x440 back through +0x18 (kind +4, buffer +8 = {person id, event})."""
    out = ["readpre #7c0038*+428 4", "read #7c0038*+428 4"]
    t = "#7c0038*+440*"
    for _ in range(4):
        out += [f"read {t}+4 4", f"read {t}+8* 8"]
        t += "+18*"
    return out


def report_spec():
    """The prisoner cases only, with [`report_reads`] (golden run35_fbi_leader/report.txt)."""
    out = ["limit 300"]
    for i, (name, body, leader, ev, extra) in enumerate(cases()):
        if not name.startswith("pris_"):
            continue
        out += [f"case {name}"] + COMMON + body
        out += ["func 580360", f"this ${leader}", "seed %x" % (0x35000000 + i * 0x1111)]
        out += report_reads() + [x for x in extra if x.startswith("who")] + ["end"]
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        # a raw analyzeHeadless log: "INFO  EmuMarker.java> <line> (GhidraScript)"
        line = re.sub(r"^.*?Emu\w+\.java> ", "", line.strip())
        line = re.sub(r"\s*\(GhidraScript\)\s*$", "", line)
        if line.startswith(("case ", "read ", "p ", "error ", "pre-call")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec())
    elif sys.argv[1] == "report":
        print(report_spec())
    else:
        print(golden(sys.argv[2]))
