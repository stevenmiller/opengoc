# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the police patrol steps (guards 0x575330, patrols 0x575F40, area patrols 0x577450 = the
`renew` 0x11 <-> 0x12 replacement of `sim::police_week::patrols_week`) on a real save
(crates/sim/tests/run16_patrols_golden.rs). One case per save: guards 0x575330 as a set-up call ("pre"), patrols 0x575F40 as the measured call. The area patrols 0x577450 do not run
in the emulator (ok=false: division by zero at 0x624153, "emulation failure" at 0x624C51), so Rust's state is
snapshotted in the `between` hook of `patrols_week_with` (after both steps, before the area patrols).

    python -I tools/run16_patrols_cases.py spec crates/sim/tests/run16_patrols_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/run16_patrols_cases.py golden emu.txt > crates/sim/tests/run16_patrols_cases/golden.txt

Case line: NAME police=<game id> seed=<hex> [area=1]. Run with `fast Y<doors.bin>` (DOORS_OUT=... dump_doors_bin, run14_doors.rs). Reads before ("pre ...") and after: the police lists +0x118 (guards),
+0x138 (patrols), +0x158 / +0x178 / +0x198, +0x1B8 (pool): 16 bytes each, count at +0xC; game list +0x24 (retired objects).
"""
import codecs
import sys

# police object lists (count at +0xC): +0x118 guards, +0x138 patrols, +0x158 / +0x178 / +0x198 (type 0x12), +0x1B8 pool (0x11)
LISTS = (0x118, 0x138, 0x158, 0x178, 0x198, 0x1B8)


def spec(path):
    out = ["limit 900"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        p = line.split()
        kv = dict(a.split("=", 1) for a in p[1:])
        # the game-id lookup returns the civilian part of the police object (game +0x29C, +0x48): this = $p - 0x48
        head = ["let g g", "let p @%s" % kv["police"], "let q $p-48"]
        rd = lambda c: ["%s $q+%x 16" % (c, o) for o in LISTS] + ["%s $g+24 16" % c]
        out += ["case " + p[0]] + head + rd("readpre") + ["pre 575330 $q", "func 575f40", "this $q", "seed %s" % kv["seed"]] + rd("read") + ["end"]
        if "area" in kv:
            # the area patrols 0x577450 after both business steps (set-up calls)
            out += ["case " + p[0] + "_area"] + head + rd("readpre") + ["pre 575330 $q", "pre 575f40 $q", "func 577450", "this $q", "seed %s" % kv["seed"]] + rd("read") + ["end"]
    return "\n".join(out)


def golden(path):
    out = []
    raw = open(path, "rb").read()  # PowerShell 5.1 `>` writes UTF-16
    text = raw.decode("utf-16" if raw[:2] == codecs.BOM_UTF16_LE or raw[1:2] == bytes(1) else "utf-8", errors="replace")
    for line in text.splitlines():
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    print(spec(sys.argv[2]) if sys.argv[1] == "spec" else golden(sys.argv[2]))
