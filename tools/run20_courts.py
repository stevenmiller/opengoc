# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the courts weekly (run 20 piece G, crates/sim/tests/run20_courts.rs) on `Week 25.011`:

* `staff` / `staff_att`: `Court_staff_top_up` 0x663080 (judges first: `Person15_ctor` 0x486F90 + init, then attorneys:
  `Person16_ctor` 0x4FBC70 + init). The save has 11/12 judges and 12/12 attorneys; `staff_att` sets the attorneys
  constant 0x902764 to 14, so two attorneys are made too. Reads the counts and the new objects (0x84 bytes, tail of
  the lists `+0xE4` / `+0x104`) and the order serial 0x79D59C.
* `remove`: a fabricated case (state 3, weeks 0, police, verdict 3) for police event 181 (index 8 of the police
  list `+0xF8`, perpetrators 0x131A, 0x185C, 0x179A), the three put in the jail list `+0x1A4` first; then
  `Court_cases_week` 0x484CF0 (this = game `+0x6F20`) runs `Court_progress_week` 0x485030 -> `CourtCase_remove`
  0x4849C0. Reads the event, its perpetrator array, the jail / case / actor / object lists and each perpetrator's
  `+0x24`. Scratch memory: the unused bottom of the emulator stack block (0x0FE10000).

    python -I tools/run20_courts.py spec > spec.txt
    tools\ghidra.ps1 -Proj 12 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" spec.txt Y<doors.bin> > emu.txt
    python -I tools/run20_courts.py golden emu.txt > crates/sim/tests/run20_courts/golden.txt

* `convict` (run 20 piece K, its own run: `spec_convict` -> crates/sim/tests/run20_courts/golden_convict.txt,
  test crates/sim/tests/run20_courts_convict.rs): a fabricated trial case (state 1, weeks 1, police) for police
  event 181 whose perpetrators are replaced by lieutenant 0x1864 (gang 0, 9 squad hoods), gangster 0x12B2 and
  pool hood 0x131A (all arrested: `+0x84` low byte |= 0x80), weight `+0x24` = 1000, one juror (0x179A, 8-byte
  entry at event `+0x3C`, count `+0x38` = 1), event state 5. The verdict convicts (gang 0 has lawyer 0x12EB: one
  draw); each convicted person leaves his gang (0x6D87A0) and goes from list `+0x124` to the jail `+0x1A4`.
  Reads the event, its perpetrator array, the jail list and its three entries, list `+0x124` and its last two
  entries (the new plain hoods), the old objects, the counts of game lists `+0x24` / `+0x27C` and gang 0's lists.

    python -I tools/run20_courts.py spec_convict > spec.txt   (same EmuSteps command, then)
    python -I tools/run20_courts.py golden emu.txt > crates/sim/tests/run20_courts/golden_convict.txt
"""
import os
import re
import sys

# The ids below are those of the author's save "Week 25.011" (the defaults). To record on another save, set these
# environment variables (all optional; hex ids without 0x):
#   GOC_EVENT_INDEX  index of the police event in the police list +0xF8     GOC_EVENT_ID  its id (decimal)
#   GOC_PERPS        remove case: three perpetrators, comma separated         (default 131a,185c,179a)
#   GOC_CONVICT      convict case: id:low-byte-of-+0x84 pairs, comma separated (default 1864:80,12b2:80,131a:c0)
#   GOC_JUROR        convict case: the juror                                  (default 179a)
#   GOC_JUDGES_CONST if set (decimal), the staff cases also write the judges constant 0x9028E4 (for a save whose
#                    staff is full: a value one above the judge count makes one judge)
#   GOC_FAB_PERPS=1  the event has fewer than three perpetrators: its perpetrator array (+0x10, count +0xC) is
#                    replaced by a fabricated one in scratch memory before the case is set up
def _env(name, default):
    return os.environ.get(name) or default


SEED = "1234567"
PERPS = _env("GOC_PERPS", "131a,185c,179a").split(",")
EVENT_INDEX = int(_env("GOC_EVENT_INDEX", "8"))
EVENT_ID = int(_env("GOC_EVENT_ID", "181"))
SCRATCH = 0x0FE10000
FAB = os.environ.get("GOC_FAB_PERPS") == "1"
JUDGES_CONST = os.environ.get("GOC_JUDGES_CONST")


def fab_array(n):
    """Commands that point the event $e at a perpetrator array in scratch memory (needs the let of $p0..)."""
    arr = SCRATCH + 0x100
    out = []
    for i in range(n):
        out.append("w #%x $p%d 4" % (arr + 4 * i, i))
    out += ["w $e+10 #%x 4" % arr, "w $e+c %x 1" % n]
    return out


def staff(name, extra):
    if JUDGES_CONST:
        extra = ["w #9028e4 %x 4" % int(JUDGES_CONST)] + extra
    return ["case " + name] + extra + [
        "func 663080", "this g", "seed " + SEED,
        "read g+f0 4", "read g+110 4",
        "read g+e8** 132", "read g+108** 132", "read g+108*+8** 132",
        "read #79d59c 2",
        "end",
    ]


def remove():
    out = ["case remove"]
    for i, p in enumerate(PERPS):
        out.append("let p%d @%s" % (i, p))
    for i in range(len(PERPS)):
        out += ["w #%x $p%d 4" % (SCRATCH, i), "pre 45f370 g+1a4 #%x" % SCRATCH]
    case = bytes([3, 0, 1, 3]) + EVENT_ID.to_bytes(4, "little") + bytes(4)
    out += ["fill #%x %s" % (SCRATCH + 0x10, case.hex()), "w #%x #%x 4" % (SCRATCH + 0x20, SCRATCH + 0x10),
            "pre 45d870 g+6f20 #%x" % (SCRATCH + 0x20)]
    out.append("let e g+29c*+f8*" + "+4*" * EVENT_INDEX + "*")
    if FAB:
        out += fab_array(len(PERPS))
    out += ["readpre $e 64", "readpre g+1a4 32", "readpre g+6f20 32", "readpre g+24 16", "readpre g+27c 16"]
    out += ["func 484cf0", "this g+6f20", "seed " + SEED]
    out += ["read $e 64", "read $e+10* 40", "read g+1a4 32", "read g+1a4** 4", "read g+6f20 32", "read g+24 16",
            "read g+27c 16"]
    out += ["read $p%d+24 4" % i for i in range(len(PERPS))]
    out.append("end")
    return out


CONVICT = [tuple(x.split(":")) for x in _env("GOC_CONVICT", "1864:80,12b2:80,131a:c0").split(",")]
JUROR = _env("GOC_JUROR", "179a")


def convict():
    out = ["case convict"]
    for i, (p, _) in enumerate(CONVICT):
        out.append("let p%d @%s" % (i, p))
    out.append("let j @" + JUROR)
    out.append("let e g+29c*+f8*" + "+4*" * EVENT_INDEX + "*")
    out.append("let gang g+1fc*")
    if FAB:
        out += fab_array(len(CONVICT))
    for i, (_, low) in enumerate(CONVICT):
        out += ["readpre $p%d+84 4" % i, "w $e+10*+%x $p%d 4" % (4 * i, i), "fill $p%d+84 %s" % (i, low)]
    out += ["w $e+c 3 1", "w $e+14 5 1", "w $e+24 3e8 4", "w $e+38 1 1",
            "w #%x $j 4" % (SCRATCH + 0x30), "w #%x 0 4" % (SCRATCH + 0x34), "w $e+3c #%x 4" % (SCRATCH + 0x30)]
    case = bytes([1, 1, 1, 0]) + EVENT_ID.to_bytes(4, "little") + bytes(4)
    out += ["fill #%x %s" % (SCRATCH + 0x10, case.hex()), "w #%x #%x 4" % (SCRATCH + 0x20, SCRATCH + 0x10),
            "pre 45d870 g+6f20 #%x" % (SCRATCH + 0x20)]
    out += ["readpre $e 72", "readpre g+1a4 32", "readpre g+124 32", "readpre g+24 16", "readpre g+27c 16",
            "readpre $gang+fc 16", "readpre $gang+13c 16", "readpre $gang+1bc 16", "readpre $p0+fc 16"]
    out += ["func 484cf0", "this g+6f20", "seed " + SEED]
    out += ["read $e 72", "read $e+10* 40", "read g+6f20 32", "read g+6f20** 12", "read g+6f20*+4** 12",
            "read g+1a4 32", "read g+1a4** 192", "read g+1a4*+4** 192", "read g+1a4*+4*+4** 192",
            "read g+124 32", "read g+128** 192", "read g+128*+8** 192",
            "read g+24 16", "read g+27c 16", "read $gang+fc 16", "read $gang+13c 16", "read $gang+1bc 16",
            "read $e+34* 132"]
    out += ["read $p%d 192" % i for i in range(len(CONVICT))]
    out.append("end")
    return out


def spec_convict():
    return chr(10).join(["limit 1200"] + convict())


def spec():
    out = ["limit 1200"]
    out += staff("staff", [])
    out += staff("staff_att", ["w #902764 e 4"])
    out += remove()
    return "\n".join(out)


def golden(path):
    keep = []
    for line in open(path, encoding="utf-8", errors="replace"):
        # a raw analyzeHeadless log: "INFO  EmuSteps.java> <line> (GhidraScript)"
        line = re.sub(r"^.*?Emu\w+\.java> ", "", line.strip())
        line = re.sub(r"\s*\(GhidraScript\)\s*$", "", line)
        if line.startswith(("case ", "read ", "pre ")):
            keep.append(line)
    return "\n".join(keep)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec())
    elif sys.argv[1] == "spec_convict":
        print(spec_convict())
    else:
        print(golden(sys.argv[2]))
