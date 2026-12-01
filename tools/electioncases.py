# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for sim::election::Election::enter (0x4BC040) and is_candidate (0x4BCCC0) on a fabricated
election object (0x20000000: count +8, gang slots +0x14..+0x20) and gang objects 0x20001000 + 0x100 k (index byte
+0xF8 = k). Two steps (call Ghidra yourself, without -ExecutionPolicy Bypass):

    python -I tools/electioncases.py spec <dir>          writes <dir>/spec.txt and <dir>/cases.json
    tools\ghidra.ps1 -Proj N EmuCases.java re\original <dir>\spec.txt > <dir>\out.txt
    python -I tools/electioncases.py golden <dir> > crates/sim/tests/election_cases/golden.txt

Golden line: func count_before slots_before g | count_after slots_after ret_low_byte (slots: gang index or '-').
"""
import json
import os
import sys

E = 0x20000000


def G(k):
    return 0x20001000 + 0x100 * k


def w(a, v, s):
    return "w %x %x %d" % (a, v & ((1 << (8 * s)) - 1), s)


PATS = [[], [0], [1], [0, 2], [3, 1], [0, 1, 2], [2, 3, 1], [0, 1, 2, 3], [1, 0, 3, 2]]


def cases():
    cs = []
    for func in ("enter", "cand"):
        for count in range(0, 7):
            for pat in PATS:
                if func == "enter" and len(pat) < max(count - 2, 0):
                    continue
                for g in range(4):
                    cs.append((func, count, pat, g))
    return cs


def spec(d):
    cs = cases()
    out = []
    for i, (func, count, pat, g) in enumerate(cs):
        out += ["case c%d" % i, "func %x" % (0x4BC040 if func == "enter" else 0x4BCCC0), "this %x" % E, "arg %x" % G(g)]
        out += [w(G(k) + 0xF8, k, 1) for k in range(4)]
        out.append(w(E + 8, count, 1))
        out += [w(E + 0x14 + 4 * s, G(pat[s]) if s < len(pat) else 0, 4) for s in range(4)]
        out += ["read %x 1" % (E + 8), "read %x 16" % (E + 0x14), "end"]
    open(os.path.join(d, "spec.txt"), "w").write("\n".join(out) + "\n")
    json.dump(cs, open(os.path.join(d, "cases.json"), "w"))


def golden(d):
    cs = json.load(open(os.path.join(d, "cases.json")))
    res, cur = {}, None
    for l in open(os.path.join(d, "out.txt"), encoding="utf-8-sig"):
        l = l.strip()
        if l.startswith("case "):
            cur = int(l[6:])
            res[cur] = {}
        elif cur is None:
            continue
        elif l.startswith("returned"):
            res[cur]["eax"] = int(l.split("EAX=")[1].split()[0], 16)
        elif l.startswith("read "):
            a, b = l[5:].split(" =")
            res[cur][int(a, 16)] = bytes(int(v) & 0xFF for v in b.split())
    for i, (func, count, pat, g) in enumerate(cs):
        r = res[i]
        cnt = r[E + 8][0]
        slots = []
        for s in range(4):
            p = int.from_bytes(r[E + 0x14][4 * s:4 * s + 4], "little")
            slots.append("-" if p == 0 else str((p - 0x20001000) // 0x100))
        before = ",".join(str(pat[s]) if s < len(pat) else "-" for s in range(4))
        print("%s %d %s %d | %d %s %d" % (func, count, before, g, cnt, ",".join(slots), r["eax"] & 0xFF))


if __name__ == "__main__":
    {"spec": spec, "golden": golden}[sys.argv[1]](sys.argv[2])
