# SPDX-License-Identifier: GPL-3.0-or-later
"""Split the draws of a whole Game_new_city 0x654C50 run (EmuNewCity.java without E<addr>) by the call in
Game_new_city they come from: the caller-chain entry `<ret>(00654c50)` names the call site, the entry before it the
callee. Consecutive draws from the same call site are merged; a draw whose (six-entry) chain does not reach
Game_new_city belongs to the step running.

    python tools/newcity_steps.py <prefix> [out]

Output lines: `step <ret hex> <callee hex> <draws> <seed before> <first draw index>` and `end <draws> <seed after>`.
Only counts and seeds are written (no draw values). The Economy_new call (return 0x6550D1) is one step.
"""
import re
import sys

PAT = re.compile(r"([0-9a-f]+)\(([0-9a-f]+)\)")


def main():
    prefix = sys.argv[1]
    out = open(sys.argv[2], "w", encoding="utf-8", newline="\n") if len(sys.argv) > 2 else sys.stdout
    steps = []  # [ret, callee, n, seed before, first index]
    prev_seed = None
    total = 0
    for line in open(prefix + ".draws", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        if not f[0].isdigit():
            continue
        chain = PAT.findall(f[3])
        site = callee = None
        for i, (ret, func) in enumerate(chain):
            if func == "00654c50":
                site = ret
                callee = chain[i - 1][1] if i > 0 else "direct"
                break
        if site is None:
            # the chain is cut after six entries: a deep draw belongs to the step running
            site = steps[-1][0] if steps else "none"
            callee = steps[-1][1] if steps else "?"
        if steps and steps[-1][0] == site:
            steps[-1][2] += 1
        else:
            steps.append([site, callee, 1, prev_seed, int(f[0])])
        prev_seed = int(f[2]) & 0xFFFFFFFF
        total += 1
    for s in steps:
        out.write(f"step {s[0]} {s[1]} {s[2]} {s[3]} {s[4]}\n")
    out.write(f"end {total} {prev_seed}\n")


if __name__ == "__main__":
    main()
