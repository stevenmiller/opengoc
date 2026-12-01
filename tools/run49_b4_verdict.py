# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for `court_week::case_verdict` (run 49 b4, crates/sim/tests/run49_b4_verdict.rs): the gang AI's
Court Cases handler calls `Court_verdict` 0x484670 through the thunk 0x485B10 with ECX = the case. Set-up as
tools/run20_courts.py `convict` (police event 181 with perpetrators 0x1864 / 0x12B2 / 0x131A arrested, juror 0x179A,
event state 5, a trial case appended to game `+0x6F20`); weight `+0x24` = 1000 ("heavy") or 0 with the first perpetrator's gang bits 0xF ("nogang": no
lawyer, so the defence takes a second draw); then `func 484670`, this = the case.
"heavy": the return value is read through a table (bytes 0..3 at SCRATCH + 0x100, `read $eax+<SCRATCH + 0x100> 1`);
"nogang" runs `Court_cases_week` 0x484CF0 instead and reads the verdict the case stores (byte +3), since 0x484670
sets only AL.

    python -I tools/run49_b4_verdict.py spec > spec.txt
    tools\ghidra.ps1 -Proj 10 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" spec.txt fast Y<doors.bin> > emu.txt
    python -I tools/run20_courts.py golden emu.txt > crates/sim/tests/run49_b4_verdict/golden.txt
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run20_courts as rc  # noqa: E402

TABLE = rc.SCRATCH + 0x100


def case(name, weight, p0_low="80"):
    out = rc.convict()
    out[0] = "case " + name
    out = [l.replace("w $e+24 3e8 4", "w $e+24 %x 4" % weight).replace("fill $p0+84 80", "fill $p0+84 " + p0_low)
           for l in out]
    i = out.index("func 484cf0")
    out = out[:i]
    if p0_low == "80":
        out += ["fill #%x 00010203" % TABLE]
        out += ["func 484670", "this #%x" % (rc.SCRATCH + 0x10), "seed " + rc.SEED]
        out += ["read $eax+%x 1" % TABLE]
    else:
        # 0x484670 returns the verdict in AL only (the rest of EAX is not cleared there), so this case runs
        # `Court_cases_week` 0x484CF0 instead, whose `Court_progress_week` stores it in the case byte +3
        out += ["func 484cf0", "this g+6f20", "seed " + rc.SEED]
        out += ["read #%x 4" % (rc.SCRATCH + 0x10)]
    out += ["read $e 72", "read $e+34* 132", "end"]
    return out


if __name__ == "__main__":
    print("\n".join(["limit 600"] + case("heavy", 1000) + case("nogang", 0, "8f")))
