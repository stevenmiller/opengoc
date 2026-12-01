# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the vehicle vtable +8 0x618CD0 on "Week 25.011" (crates/sim/tests/run16_vehicle_retire_golden.rs).

    cargo test -q --release -p sim --test run16_vehicle_retire_golden gen_cases -- --ignored --nocapture > crates/sim/tests/run16_vehicle_cases/cases.txt
    python -I tools/run16_vehicle_cases.py spec crates/sim/tests/run16_vehicle_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/run16_vehicle_cases.py golden emu.txt > crates/sim/tests/run16_vehicle_cases/golden.txt

Case line: NAME veh=<game id> tiles=<x:y,...>. Reads: game list +0x24 header before ("pre $g+24", printed before the case line) and after
("read $g+24"), and +0x2C of each tile ("$t<i>+2c").
"""
import sys


def spec(path):
    out = ["limit 60"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        p = line.split()
        kv = dict(a.split("=", 1) for a in p[1:])
        tiles = kv["tiles"].split(",")
        out += ["case " + p[0], "let g g"]
        for i, t in enumerate(tiles):
            x, y = t.split(":")
            out.append("tile t%d %s %s" % (i, x, y))
        out += ["readpre $g+24 16", "func 618cd0", "this @%s" % kv["veh"], "seed 1", "read $g+24 16"]
        out += ["read $t%d+2c 4" % i for i in range(len(tiles))]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    print(spec(sys.argv[2]) if sys.argv[1] == "spec" else golden(sys.argv[2]))
