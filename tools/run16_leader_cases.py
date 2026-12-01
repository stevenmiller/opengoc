# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for `Leader_week` 0x580360 (FBI leader, type 0x14) on "Week 25.011"
(crates/sim/tests/run16_leader_golden.rs; Rust `sim::police_week::fbi_leaders_week` with the FBI pool emptied).

    cargo test -q --release -p sim --test run16_leader_golden gen_cases -- --ignored --nocapture > crates/sim/tests/run16_leader_cases/cases.txt
    python -I tools/run16_leader_cases.py spec crates/sim/tests/run16_leader_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/run16_leader_cases.py golden emu.txt > crates/sim/tests/run16_leader_cases/golden.txt

Case line: NAME leader=<id> fbi=<id> car=<id|-> mode=keep|dead|other seed=<hex>. keep = the save as it is; noroute = the current route pointer +0x54 cleared (the dissolve test is
`route == 0 || life state != 0`; writing life state 1 into +0x27 did not take in the emulator, the weekly resets it?); other = the current route's kind (route +0x10) set to 5.
Reads: the FBI lists through the leader's +0x8C pointer: +0xB8 (leaders, count at +0xC4) / +0xD8 (pool), 32 bytes each, game list +0x24 (16 bytes), the leader's class byte
+0xA, +0x24, +0xB4 (car), +0xBC (event), +0x94 (members header, 16 bytes), the car's +0x24 word.
"""
import sys


def spec(path):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        p = line.split()
        kv = dict(a.split("=", 1) for a in p[1:])
        out += ["case " + p[0], "let g g", "let f @%s" % kv["fbi"], "let l @%s" % kv["leader"]]
        if kv["car"] != "-":
            out.append("let c @%s" % kv["car"])
        if kv["mode"] == "noroute":
            out.append("w $l+54 0 4")
        elif kv["mode"] == "other":
            out.append("w $l+54*+10 5 1")
        out += ["readpre $l+54*+10 4", "func 580360", "this $l", "seed %s" % kv["seed"]]
        out += ["read $l+8c*+b8 32", "read $l+8c*+d8 32", "read $g+24 16", "read $l+a 1", "read $l+24 4", "read $l+b4 4",
                "read $l+bc 4", "read $l+94 16"]
        if kv["car"] != "-":
            out.append("read $c+24 4")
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
