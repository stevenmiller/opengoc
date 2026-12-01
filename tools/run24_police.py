# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for run 24 piece G (crates/sim/tests/run24_police.rs), EmuSteps on "Week 25.011":

* the crime-event loop of the police weekly 0x56D5E0 (0x56E1ED..0x56E4B6) and of the FBI weekly 0x4F4340
  (0x4F4993..0x4F4BD7) alone, through jump hooks (entered right after the prologue, left to the epilogue):
  `pol_base` / `fbi_base` as saved; `pol_order` (police event 3 in state 6 with the free accountant 155f, also
  perpetrator 0 of event 7: the release of event 3 retires him before event 7's clean-up); `pol_dup` (event 7 made
  pending with event 3's victim and perpetrators, 16d4 dead: event 3 is cleaned first, event 7's duplicate test
  sees its own perpetrators uncleaned); `fbi_pos` / `fbi_pos_same` (FBI events 7 and 8 made equal but for the
  position: 0x6090F0);
* `convict_fbi`: `Court_cases_week` 0x484CF0 on a trial case of FBI event 0 (kind 0x37): pool hood 131a convicted,
  gang 0 without lawyer (gang +0x48C = 0: two draws), judge @10a7 strictness 0xFF, loyalty 0: FBI prosecution
  record +0x170 (prefilled aa bb cc dd / 0);
* `stations`: `Police_allocate_stations` 0x574DF0: the kind-0x1E orders of the new station detectives and the
  order counter 0x79D59C.

    python -I tools/run24_police.py spec > spec.txt
    tools\ghidra.ps1 -Proj 9 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" spec.txt Yre\notes\doors_r20.bin fast J56d608:56e1ed J56e4b6:56e752 J4f4368:4f4993 J4f4bd7:4f4c49 > emu.txt
    python -I tools/run24_police.py golden emu.txt > crates/sim/tests/run24_police/golden.txt

The golden keeps the case / pre / read lines; the event reads (`$p+b0*+4*..*`) are shortened to `pev<i>` / `fev<i>`.
"""
import codecs
import re
import sys

SEED = "1234567"
SCRATCH = 0x0FE10000
NPOL = 327
NFBI = 17


def ev(lst, i):
    return lst + "*" + "+4*" * i + "*"


def pol(i):
    return ev("$p+b0", i)


def fbi(i):
    return ev("$f+f0", i)


HEAD = ["let g g", "let p @10b4", "let f @1245"]


def loop(name, is_fbi, pre, extra=(), n=None):
    n = n or (NFBI if is_fbi else NPOL)
    e = fbi if is_fbi else pol
    out = ["case " + name] + HEAD + list(pre)
    out += ["readpre %s 4" % ("$f+fc" if is_fbi else "$p+bc")]
    out += ["func " + ("4f4340" if is_fbi else "56d5e0"), "this " + ("$f" if is_fbi else "$p"), "seed " + SEED]
    out += ["read %s 4" % ("$f+fc" if is_fbi else "$p+bc")]
    out += ["read %s 72" % e(i) for i in range(n)]
    out += list(extra) + ["end"]
    return out


def spec():
    out = ["limit 1500"]
    out += loop("pol_base", False, [])
    out += loop("fbi_base", True, [])
    # pol_order: event 3 state 6, perpetrator 0 = accountant 155f (in +0x124) made wanted + arrested; event 7's
    # perpetrator 0 = 155f too
    e3, e7 = pol(3), pol(7)
    out += loop("pol_order", False, ["let a @155f", "let e3 " + e3, "let e7 " + e7, "w $e3+10* $a 4", "w $a+84 cf 4",
                                     "readpre $e3 72", "readpre $e7 72", "w $e3+14 6 1", "w $e7+10* $a 4",
                                     "readpre $a+24 4"],
                ["read $a+24 4", "read $e7+10* 8", "read $e7+10**+40 4", "read $e7+10*+4**+40 4"], n=20)
    # pol_dup: event 7 pending with event 3's victim (perpetrators already the same: 16d4, 14fc); 16d4 dead
    out += loop("pol_dup", False, ["let d @16d4", "let e3 " + e3, "let e7 " + e7, "readpre $d+24 4", "readpre $e3 72",
                                   "readpre $e7 72",
                                   "w $e7+14 1 1", "w $e7+44 $e3+44* 4", "w $d+27 10 1"],
                ["read $d+24 4"], n=20)
    # FBI events 7 / 8: same perpetrator (8 takes 7's), positions differ (192,62) / (192,67)
    f7, f8 = fbi(7), fbi(8)
    out += loop("fbi_pos", True, ["let e7 " + f7, "let e8 " + f8, "w $e8+10* $e7+10** 4"])
    out += loop("fbi_pos_same", True, ["let e7 " + f7, "let e8 " + f8, "w $e8+10* $e7+10** 4", "w $e8+2 3e 2"])
    out += convict_fbi()
    out += stations()
    return "\n".join(out)


def convict_fbi():
    out = ["case convict_fbi"] + HEAD
    out += ["let e " + fbi(0), "let q @131a", "let j @179a", "let att @10a7", "let gang g+1fc*"]
    out += ["readpre $e 72", "readpre $q+84 4", "readpre $q+9c 1", "readpre $att+70 1", "readpre g+2a0*+170 32",
            "readpre $gang+48c 4"]
    out += ["w $e+10* $q 4", "fill $q+84 c0", "w $q+9c 0 1", "w $e+c 1 1", "w $e+14 5 1", "w $e+24 3e8 4",
            "w $e+38 1 1", "w #%x $j 4" % (SCRATCH + 0x30), "w #%x 0 4" % (SCRATCH + 0x34),
            "w $e+3c #%x 4" % (SCRATCH + 0x30), "w $e+34 $att 4", "w $att+70 ff 1", "w $gang+48c 0 4",
            "fill g+2a0*+170 aabbccdd00000000"]
    case = bytes([1, 1, 0, 0]) + (46).to_bytes(4, "little") + bytes(4)
    out += ["fill #%x %s" % (SCRATCH + 0x10, case.hex()), "w #%x #%x 4" % (SCRATCH + 0x20, SCRATCH + 0x10),
            "pre 45d870 g+6f20 #%x" % (SCRATCH + 0x20)]
    out += ["func 484cf0", "this g+6f20", "seed " + SEED]
    out += ["read $e 72", "read g+6f20** 12", "read g+2a0*+170 32", "read $q+84 4", "read g+1a4 16", "read g+124 16",
            "read $att+74 16"]
    out.append("end")
    return out


def stations():
    out = ["case stations"] + HEAD + ["let q g+29c*", "readpre #79d59c 2", "readpre $q+1a4 4"]
    out += ["func 574df0", "this $q", "seed " + SEED, "read #79d59c 2", "read $q+1a4 4"]
    for i in range(7):
        node = "$q+19c*" + "+8*" * i
        out += ["read %s*+40 4" % node, "read %s*+7c* 64" % node]
    out.append("end")
    return out


EV = re.compile(r"\$([pf])\+[bf]0\*((?:\+4\*)*)\*")


def golden(path):
    raw = open(path, "rb").read()  # PowerShell 5.1 `>` writes UTF-16
    text = raw.decode("utf-16" if raw[:2] == codecs.BOM_UTF16_LE or raw[1:2] == bytes(1) else "utf-8", errors="replace")
    out = []
    for l in text.splitlines():
        l = l.strip()
        if l.startswith(("case ", "read ", "pre ", "error ")):
            out.append(EV.sub(lambda m: "%sev%d" % (m.group(1), len(m.group(2)) // 3), l))
    return "\n".join(out)


if __name__ == "__main__":
    print(spec() if sys.argv[1] == "spec" else golden(sys.argv[2]))
