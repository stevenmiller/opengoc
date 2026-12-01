# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 K3: the GW9 case of `Gang_week_update` 0x6CFB30 (crates/sim/tests/run35_gw9.rs): the first candidate
`+0x27C` of gang 1 gets the id of hood <k> of the game's hoods' list `+0x64`, then the gang's weekly update.

    python -I tools/gw9case.py spec [k] > gw9.spec
    tools\emustream.ps1 -Proj 12 -Out gw9.out -ScriptDir <frozen scripts> re\original \
        "re\extract\state\Saved Games_Week 25.011.bin" gw9.spec Yre\notes\doors_r20.bin trig pc53
    python -I tools/gw9case.py golden gw9.out > crates/sim/tests/run35_gw9/week25.txt

Golden lines (the port's `run35_gw9::port_case` prints the same): "before cand=<old id> hood=<id>", "seed <hex>",
"cands <ids>", "n64 <count> n124 <count> hood_in_64 <0/1>".
"""
import sys


def spec(k):
    node = "g+64*" + "+4*" * k
    return "\n".join([
        "case gw9", "nodraws",
        "readpre g+200*+27c**+40 4", "readpre %s*+40 4" % node,
        "w g+200*+27c**+40 %s*+40* 4" % node,
        "func 6cfb30", "this g+200*",
        "read #9008e4 4", "read g+70 4", "read g+130 4",
        "ids cand g+200*+27c", "ids h64 g+64",
        "end"])


def golden(path):
    reads, pre, cands, h64 = [], [], [], []
    for ln in open(path, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "pre" and len(t) >= 7:
            pre.append(int(t[3]) | int(t[4]) << 8 | int(t[5]) << 16 | int(t[6]) << 24)
        elif t[0] == "read" and len(t) >= 7:
            reads.append(int(t[3]) | int(t[4]) << 8 | int(t[5]) << 16 | int(t[6]) << 24)
        elif t[0] == "ids" and t[1] == "cand" and len(t) > 4:
            cands.append(t[4])
        elif t[0] == "ids" and t[1] == "h64" and len(t) > 4:
            h64.append(t[4])
    hood = "%x" % pre[1]
    out = ["before cand=%x hood=%s" % (pre[0], hood), "seed %08x" % reads[0], "cands " + ",".join(cands),
           "n64 %d n124 %d hood_in_64 %d" % (reads[1], reads[2], hood in h64)]
    sys.stdout.reconfigure(newline=chr(10))
    print("\n".join(out))


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        print(spec(int(a[1]) if len(a) > 1 else 0))
    else:
        golden(a[1])
