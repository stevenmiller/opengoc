# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 C: emulator cases for the hood / officer branches of slot +0x80 (sim::tick::goals::slot_80) on the real save
"Week 25.011" (crates/sim/tests/run34_slot80.rs).

    python -I tools/slot80case.py spec crates/sim/tests/run34_slot80/cases.txt > s.spec
    tools\emustream.ps1 -Proj 12 -Out s.out re\original "re\extract\state\Saved Games_Week 25.011.bin" s.spec Yre\notes\doors_r20.bin trig
    python -I tools/slot80case.py golden s.out > crates/sim/tests/run34_slot80/golden.txt

Case line: name seed func id body goals. The person's goal list (his order +0x54, list at +0x54) is cleared
(GoalList_clear 0x5631B0), the goals below the head pushed back to front (GoalList_push_stop 0x565C30(0, 0x10); a
"shoot" is such a stop goal whose kind byte +5 is then set to 3), then a watch goal on top (GoalList_push_watch
0x565790(1, 1, 0); +8 = 1 for Hood_tick, 0 for Civilian_behave): it ends on this tick and slot +0x80 starts the
rest. Counter +0x44 = 1 (no look / message slots), body set +0x58 = body unless "-". Golden line:
"<name> draws=<n> seed=<hex> body=<b> goals=<kind:b8..b1f hex>,..."
"""
import sys


def cases(path):
    out = []
    for line in open(path, encoding="utf-8"):
        line = line.split("#")[0].strip()
        if line:
            n, seed, func, pid, body, goals = line.split()
            out.append((n, seed, func, pid, body, [] if goals == "-" else goals.split(",")))
    return out


def spec(path):
    out = []
    for n, seed, func, pid, body, goals in cases(path):
        lst = "@%s+54*+54" % pid
        head = "@%s+54*+5c*" % pid
        out += ["case %s" % n, "pre 5631b0 %s" % lst]
        for g in reversed(goals):
            out.append("pre 565c30 %s 0 10" % lst)
            if g == "shoot":
                out.append("w %s+5 3 1" % head)
        out.append("pre 565790 %s 1 1 0" % lst)
        out.append("w %s+8 %d 2" % (head, 1 if func == "6f22d0" else 0))
        out.append("w @%s+44 1 1" % pid)
        if body != "-":
            out.append("w @%s+58 %s 1" % (pid, body))
        out += ["seed %s" % seed, "func %s" % func, "this @%s" % pid, "limit 120",
                "read @%s+58 1" % pid, "goals g %s 6" % lst, "end"]
    return "\n".join(out)


def golden(path):
    res, cur = [], None
    for line in open(path, encoding="ascii", errors="replace"):
        line = line.strip()
        if line.startswith("case ") and " ok=" in line:
            t = dict(x.split("=", 1) for x in line.split()[2:] if "=" in x)
            cur = [line.split()[1], "ok=" + t["ok"], "draws=" + t["draws"], "seed=" + t["seed"]]
            res.append(cur)
        elif cur and line.startswith("read ") and "+58" in line:
            cur.append("body=" + line.split("=")[1].strip())
        elif cur and line.startswith("goals g ="):
            cur.append("n=" + line.split("=")[1].strip())
            cur.append("goals=")
        elif cur and line.startswith("goal g "):
            b = [int(x) for x in line.split("=")[1].split()]
            cur[-1] += "%x:%s," % (b[5], "".join("%02x" % x for x in b[8:0x20]))
    return "\n".join(" ".join(c) for c in res)


if __name__ == "__main__":
    print(spec(sys.argv[2]) if sys.argv[1] == "spec" else golden(sys.argv[2]))
