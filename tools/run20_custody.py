# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the custody step of the police / FBI weekly and `CrimeEvent_release_all` 0x724DD0 (run 20
piece P, crates/sim/tests/run20_custody.rs). EmuSteps on "Week 25.011".

Release cases call 0x724DD0 (this = a police event) directly. Custody cases call `Police_week` 0x56D5E0 /
`Fbi_week` 0x4F4340 with jump hooks that run only their custody loop (police 0x56DC10..0x56DF04, FBI
0x4F46CE..0x4F4993; entered right after the prologue, left to the epilogue): a prisoner is put into the list first
with `PtrList_add_unique` 0x434960 (this = the list, police civ part `+0x70` = object `+0xB8`, FBI civ part `+0xB0`
= object `+0xF8`; its argument is the address of a cell holding the person: an event's perpetrator array).

    python -I tools/run20_custody.py spec > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast J56d608:56dc10 J56df04:56e752 J4f4368:4f46ce J4f4993:4f4c49 > emu.txt
    python -I tools/run20_custody.py golden emu.txt > crates/sim/tests/run20_custody/golden.txt

Police events (`$p+b0`, Rust child list "events" in the same order): 0 = lawyer 13ad (not wanted); 3 = 16d4 (wanted),
14fc (wanted + arrested). FBI event 0 (`$f+f0`) names gangster 130c (no police event names him).
"""
import codecs
import sys

HEAD = ["let g g", "let p @10b4", "let f @1245", "let e0 $p+b0**", "let e3 $p+b0*+4*+4*+4**", "let fe0 $f+f0**"]
# a person's reads: position +4 (6 bytes), tile kind +0x6C, flags +0x84, +0xAC / +0xEC
PERSON = ["read @{0}+4 6", "read @{0}+6c 1", "read @{0}+84 4"]


def person(i):
    return [r.format(i) for r in PERSON]


def custody(name, fbi, cell, who, extra_pre=(), extra_read=()):
    lst, func = ("$f+b0", "4f4340") if fbi else ("$p+70", "56d5e0")
    this = "$f" if fbi else "$p"
    out = ["case " + name] + HEAD + list(extra_pre)
    out += ["readpre $e3+8 4", "readpre $fe0+8 4", "readpre $p+bc 4", "readpre #7bfc4c 4"]
    out += ["pre 434960 %s %s" % (lst, cell), "func " + func, "this " + this, "seed 1a2b3c4d"]
    out += person(who) + ["read %s+c 4" % lst, "read $p+ea0 6", "read $f+110 6", "read $p+bc 4"] + list(extra_read) + ["end"]
    return out


def release(name, pre, reads):
    out = ["case " + name] + HEAD + ["let a @155f", "readpre $e3+8 4", "readpre g+130 4"] + list(pre)
    out += ["func 724dd0", "this $e3", "seed 1a2b3c4d"] + list(reads) + ["end"]
    return out


def spec():
    out = ["limit 900"]
    # 0x724DD0: state 2 as saved: both perpetrators lose 0x40 / 0x80
    out += release("rel_st2", [], ["read @16d4+84 4", "read @14fc+84 4", "read $e3+c 1"])
    # state 6: perpetrator 0 replaced by the free accountant 155f (game list +0x124) made wanted + arrested -> out of
    # +0x124 and vtable +8; 14fc (wanted + arrested, not in +0x124) keeps his flags
    out += release("rel_st6", ["w $e3+10* $a 4", "w $a+84 cf 4", "w $e3+14 6 1", "readpre $a+24 4"],
                   ["read $a+84 4", "read $a+24 4", "read @14fc+84 4", "read g+130 4", "read $e3+c 1"])
    # witness and juror (both = perpetrator 0, 16d4, through the perpetrator array), judge 10a5 / attorney 10a7
    out += release("rel_wj", ["w $e3+18 1 1", "w $e3+1c $e3+10* 4", "w $e3+38 1 1", "w $e3+3c $e3+10* 4",
                              "w $e3+30 @10a5 4", "w $e3+34 @10a7 4", "w @16d4+64 ffffffff 4", "w @16d4+25 ff 1",
                              "w @16d4+27 7 1", "readpre @10a5+70 16", "readpre @10a7+74 16"],
                   ["read @16d4+64 4", "read @16d4+24 4", "read @16d4+84 4", "read @10a5+70 16", "read @10a7+74 16",
                    "read $e3+18 1", "read $e3+38 1"])
    out += custody("pol_named", False, "$e3+10*", "16d4")
    out += custody("pol_arrested", False, "$e3+10*+4", "14fc")
    out += custody("pol_lawyer", False, "$e0+10*", "13ad", extra_read=["read @13ad+ec 4"])
    out += custody("pol_unnamed", False, "$fe0+10*", "130c", extra_pre=["w @130c+84 200fc0 4"])
    out += custody("pol_acct_wanted", False, "$fe0+10*", "1303", extra_pre=["w $fe0+10* @1303 4"],
                   extra_read=["read $p+b4** 72", "read $p+b4**+10** 4", "read @1303+ac 4"])
    out += custody("pol_acct_free", False, "$fe0+10*", "156d", extra_pre=["w $fe0+10* @156d 4"])
    out += custody("fbi_unnamed", True, "$e3+10*", "16d4")
    out += custody("fbi_named", True, "$fe0+10*", "130c", extra_pre=["w @130c+84 200fc0 4"])
    return "\n".join(out)


def golden(path):
    raw = open(path, "rb").read()  # PowerShell 5.1 `>` writes UTF-16
    text = raw.decode("utf-16" if raw[:2] == codecs.BOM_UTF16_LE or raw[1:2] == bytes(1) else "utf-8", errors="replace")
    return "\n".join(l.strip() for l in text.splitlines() if l.strip().startswith(("case ", "read ", "pre ", "error ")))


if __name__ == "__main__":
    print(spec() if sys.argv[1] == "spec" else golden(sys.argv[2]))
