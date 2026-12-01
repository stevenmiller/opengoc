# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 73 c: arrest report entries across the week end, in the emulated original (crates/sim/tests/run73c_arrest_report.rs).

    python -I tools/run73c_cases.py spec <out dir, forward slashes> > a.spec     (cases: see CASES)
    EmuWeekSave (tools/emuweeksave.ps1 / emustream.ps1 form with relative paths; work copy, EmuWeekSave.java):
        <ghidra_proj> re\original "re\extract\state\Saved Games_Week 25.011.bin" a.spec Yre
otes\doors_r20.bin trig pc53         <python tools/weeksavecase.py args>
    EmuWeek (News_build, recipe re/notes/run34_newspaper_handover.md, EMU_WSPRINTF=1), once per case on the file the
    first run wrote: 596640 T30000000 q C5c1d80 Xe30001408:30010000:4 Xe30001420:30020000:4 <stubs> Ge30003be8*:160
    Ge30003bec*:200 Gt3bc4:4 Gt3b78:24 and Ge30000000L<3bd0 + 4 (kind - 1)>/<i>:200 per item (i decimal)
    python -I tools/run73c_golden.py <dir of r73c_<case>.bin> <dir of news_<case>.out> > crates/sim/tests/run73c_arrest_report/golden.txt

Each case: set-up calls on the loaded "Week 25.011" (a person named by a crime event of the leader / the police, put in
custody by the weekly step that calls LastWeekReport_add_custody 0x438C80 with his event), then `Week_end` 0x65FA00
(its Week_fix_references runs the kind-9 pass 0x43BDA0), then the original `Game_save` written unpacked to <dir>/r73c_<case>.bin.
"""
import sys

BOSS = "@12ae"  # gang 0's boss
MS = ["w @%x+4ec ffffffff 4" % i for i in (0x12AE, 0x12AF, 0x12B0, 0x12B1)]  # the four gangs' milestone bits: no milestone headline
LEAD = ["let l @1265", "let e $l+bc*"]
# the FBI leader 0x1265 (his event 0x147, a racket) holds a prisoner; Leader_week 0x580360 adds him to the event
# (CrimeEvent_add_perp 0x723A10) and puts him into custody with the report entry {id, event} (0x438C80)
FBI_BOSS = LEAD + ["w $l+b8 " + BOSS + " 4", "pre 580360 $l"]
CASES = {
    "boss": FBI_BOSS,
    "boss_ms": MS + FBI_BOSS,
    "hood_ms": MS + LEAD + ["w $l+b8 @12b6 4", "pre 580360 $l"],
    # police: detective 10b5 holds the boss; police event 0 (a lawyer's) names him as perpetrator 0; the police weekly
    # 0x57A260 runs Detective_week 0x7425E0 (prisoner hand-over, report entry)
    "pol_boss_ms": MS + ["w @10b4+b0**+10* " + BOSS + " 4", "w @10b5+bc " + BOSS + " 4", "pre 57a260 g+29c*"],
}


def spec(out):
    s = []
    for name, steps in CASES.items():
        s += ["case " + name, "nodraws"] + steps + ["pre 65fa00 g", "gamesave %s/r73c_%s.bin" % (out, name)]
    return "\n".join(s)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
