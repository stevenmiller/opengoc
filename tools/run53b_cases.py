# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 53 b: emulator cases for run 52's decompile-only port fixes, on "Week 25.011" (EmuMarker spec files).

    python -I tools/run53b_cases.py ordercopy > oc.spec   (Order_copy_goals 0x568CF0 over every goal kind)
    python -I tools/run53b_cases.py attack > at.spec      (Gangster_attack 0x4C8520 with more than 10 targets)
    python -I tools/run53b_cases.py fbidead > fd.spec     (Leader_week 0x580360, dead leader without a queue)
    powershell -File tools\emustream.ps1 -Proj 6 -Out x.out -ScriptDir <frozen copy>\tools\ghidra_scripts re\original \
        "re\extract\state\Saved Games_Week 25.011.bin" x.spec
    python -I tools/run53b_cases.py golden x.out > crates/sim/tests/run53b/<name>.txt
      (fbidead: crates/sim/tests/run35_fbi_leader/dead.txt)

The kidnap victim's order copy (0x4D45B0 phase 5) uses `tools/ordstepcases4.py genk4` (key `vhead`).
Rust: crates/sim/tests/run53b_goldens.rs, run35_fbi_leader.rs `dead_leader_matches_the_original`,
order_steps4_golden.rs `kidnap4_golden`.
"""
import re
import sys

# ---------------------------------------------------------------------------------------------------------------
# Order_copy_goals 0x568CF0
# ---------------------------------------------------------------------------------------------------------------

KINDS = list(range(0x12))  # goal kinds 0..0x11 (0x10 / 0x11: not in the switch of Goal_copy 0x5617B0)
SUB = [3, 9]  # the kinds of the kind-6 goal's own list


def goal_bytes(kind, salt=0):
    """Bytes +4..+0x1F of a patterned goal of `kind` (+5 = the kind)."""
    b = [(0x11 * kind + 3 * i + salt) & 0xFF for i in range(4, 0x20)]
    b[1] = kind
    return b


def head_bytes(salt):
    """Order bytes +4..+0x27 and +0x48..+0x53 (the bit grids +0x28 / +0x38 stay as the ctor made them)."""
    a = [(0x35 + 7 * i + salt) & 0xFF for i in range(4, 0x28)]
    b = [(0x35 + 7 * i + salt) & 0xFF for i in range(0x48, 0x54)]
    return a, b


def hx(bs):
    return "".join("%02x" % x for x in bs)


def chain(base, i):
    return base + "+5c*" + "+20*" * i


def ordercopy():
    out = ["limit 120"]
    for name, n_src, n_dst in (("oc_all", len(KINDS), 0), ("oc_dst2", 3, 2), ("oc_empty", 0, 2)):
        out += ["case " + name, "let s #30000000", "let d #30000100", "let x #30000200",
                "pre 568670 $s", "pre 568670 $d", "pre 568670 $x"]
        for o, salt in (("$s", 0), ("$d", 0x80)):
            a, b = head_bytes(salt)
            out += ["fill %s+4 %s" % (o, hx(a)), "fill %s+48 %s" % (o, hx(b))]
        for _ in range(n_src):
            out.append("pre 565c30 $s+54 0 2ee0")
        for _ in range(n_dst):
            out.append("pre 565c30 $d+54 0 2ee0")
        for _ in SUB:
            out.append("pre 565c30 $x+54 0 2ee0")
        for i in range(n_src):
            k = KINDS[i]
            out.append("fill %s+4 %s" % (chain("$s", i), hx(goal_bytes(k))))
            if k == 6:
                out.append("w %s+c $x+54 4" % chain("$s", i))
        for i, k in enumerate(SUB):
            out.append("fill %s+4 %s" % (chain("$x", i), hx(goal_bytes(k, 0x40))))
        out += ["readpre $s+4 80", "func 568cf0", "this $d", "arg $s", "seed 53b00000",
                "read $d+4 80", "read $d+58 2"]
        for i in range(max(n_src, 1)):
            out.append("read %s+4 28" % chain("$d", i))
        if n_src > 6:
            g6 = chain("$d", 6)
            out += ["read %s+c*+4 2" % g6, "read %s+c*+8*+4 28" % g6, "read %s+c*+8*+20*+4 28" % g6]
        out.append("end")
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------------------
# Gangster_attack 0x4C8520
# ---------------------------------------------------------------------------------------------------------------

ATT = 0x1302  # gang 2 gangster (0x1C), weapon 9, +0x150 bit 0 set: slot +0x44 = 0x5A4000 (alive, |dx|, |dy| < 4)
TGT = 0x12B3  # gang 1 gangster (0x1C) at (76, 92)
MEMBERS = [0x13A2, 0x1BC6, 0x1549, 0x1847, 0x133A, 0x18B7, 0x1A71, 0x1A70, 0x1788, 0x1654, 0x194C, 0x14E2, 0x1655,
           0x1A74]  # gang 1 hoods (0x1D) at (77, 92)
HOODS = [0x134B, 0x13AA, 0x1343]  # gang 2 hoods (0x1D), given weapon 9


def attack_cases():
    """(name, member count, far members (indices), target far, attacker's hoods count)."""
    return [
        ("att_0", 12, [], False, 3),
        ("att_1", 12, [0, 3], True, 3),
        ("att_2", 14, [2], True, 2),
        ("att_3", 5, [], False, 0),
        ("att_4", 11, [], False, 2),
        ("att_5", 10, [], True, 1),
    ]


def attack():
    out = ["limit 300"]
    for k, (name, n, far, tfar, nh) in enumerate(attack_cases()):
        out += ["case " + name, "let a @%x" % ATT, "let t @%x" % TGT, "w $a+4 4d 2", "w $a+6 5c 2"]
        if tfar:
            out.append("w $t+4 5a 2")
        for i, m in enumerate(MEMBERS[:n]):
            out += ["w #30000000 @%x 4" % m, "pre 45cf70 $t+114 #30000000"]
            if i in far:
                out.append("w @%x+4 55 2" % m)
        for h in HOODS[:nh]:
            out += ["w #30000000 @%x 4" % h, "pre 45cf70 $a+114 #30000000", "w @%x+c4 9 1" % h]
        out += ["func 4c8520", "this $a", "arg $t", "seed %x" % (0x53B10000 + k * 0x1111)]
        out += ["read $t+11c 4", "read $t+11c**+40 4", "read $t+130 4", "read $a+11c 4", "read $a+130 4",
                "read $a+54 4", "read $a+54*+58 2", "read $a+54*+5c*+4 16", "read $a+54*+5c*+8*+40 4"]
        for h in HOODS[:nh]:
            out += ["read @%x+54 4" % h, "read @%x+54*+58 2" % h, "read @%x+54*+5c*+4 16" % h,
                    "read @%x+54*+5c*+8*+40 4" % h]
        out.append("end")
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------------------
# Leader_week 0x580360: a dead leader without queued orders keeps his route's phase bits
# ---------------------------------------------------------------------------------------------------------------

FIRST_DEAD = 21  # seeds continue after the 21 cases of run35_fbi_leader_cases.py


def dead_cases():
    """(name, edits): leader 0x1265 (route kind 0x21, empty queue), route phase 5 (bits 10-14 = 0x1400)."""
    ph = "wm $l+54*+c ffff83ff 1400"
    return [
        ("dead2_phase", [ph, "wm $l+24 c7ffffff 10000000"]),
        ("dead1_phase", [ph, "wm $l+24 c7ffffff 08000000"]),
        ("alive_phase", [ph]),
        ("dead2_phase_kind15", [ph, "wm $l+24 c7ffffff 10000000", "w $l+54*+10 15 1"]),
    ]


def fbidead():
    sys.path.insert(0, __file__.rsplit("\\", 1)[0].rsplit("/", 1)[0])
    import run35_fbi_leader_cases as f
    out = ["limit 300"]
    for k, (name, body) in enumerate(dead_cases()):
        out += ["case " + name] + f.COMMON + body + ["readpre $l+54*+c 4", "readpre $l+7c 4", "readpre $l+24 4"]
        out += ["func 580360", "this $l", "seed %x" % (0x35000000 + (FIRST_DEAD + k) * 0x1111)]
        out += f.READS + f.lead_reads("l") + ["read $e 48", "end"]
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        # a raw analyzeHeadless log: "INFO  EmuMarker.java> <line> (GhidraScript)"
        line = re.sub(r"^.*?Emu\w+\.java> ", "", line.strip())
        line = re.sub(r"\s*\(GhidraScript\)\s*$", "", line)
        if line.startswith(("case ", "read ", "pre ", "p ", "error ", "pre-call")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "golden":
        print(golden(sys.argv[2]))
    else:
        print({"ordercopy": ordercopy, "attack": attack, "fbidead": fbidead}[cmd]())
