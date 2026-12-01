# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for `Gang_kill_member` 0x6D8360 (sim::actions::kill) on the real save "Week 25.011"
(crates/sim/tests/run16_kill_golden.rs). Cases + the people to compare come from the ignored test `gen_cases`:

    cargo test -q --release -p sim --test run16_kill_golden gen_cases -- --ignored --nocapture > crates/sim/tests/run16_kill_cases/cases.txt
    python -I tools/run16_kill_cases.py spec crates/sim/tests/run16_kill_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/run16_kill_cases.py golden emu.txt > crates/sim/tests/run16_kill_cases/golden.txt

Case line: NAME gang=<id> target=<id> ids=<id,...>. Per id: +0xA (class), +0x18 (hostility, fear, attitude: 12 bytes),
+0x24 (life state bits 27-29), +0x9C (loyalty). The gang: list headers +0xFC +0x11C +0x13C +0x15C (16 bytes, count
at +12) and the slots +0x488 / +0x48C.
"""
import sys


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        ids = kv["ids"].split(",")
        out += ["case " + name, "let g @%s" % kv["gang"]]
        for i, h in enumerate(ids):
            out.append("let p%d @%s" % (i, h))
        out += ["func 6d8360", "this $g", "arg @%s" % kv["target"], "seed 1"]
        for off in (0xfc, 0x11c, 0x13c, 0x15c):
            out.append("read $g+%x 16" % off)
        out += ["read $g+488 4", "read $g+48c 4"]
        for i in range(len(ids)):
            out += ["read $p%d+a 1" % i, "read $p%d+18 12" % i, "read $p%d+24 4" % i, "read $p%d+9c 1" % i]
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    print(spec(sys.argv[2]) if sys.argv[1] == "spec" else golden(sys.argv[2]))
