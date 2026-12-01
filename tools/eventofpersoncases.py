# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for Police_event_of_person 0x578A30 (crates/sim/src/patrol/steps.rs `event_of_person`, run 9
helper "run9_tick"). Two steps (ghidra.ps1 run directly from PowerShell):

    python -I tools/eventofpersoncases.py spec > %TEMP%/eop_spec.txt
    tools\\ghidra.ps1 -Proj 15 EmuCases.java re\\original %TEMP%\\eop_spec.txt > %TEMP%\\eop_out.txt
    python -I tools/eventofpersoncases.py parse %TEMP%/eop_out.txt > crates/sim/tests/event_of_person_golden.txt

Layout: police 0x20000000 (list +0xF8: nodes 0x20010000 + 0x10*i {event, next}), events 0x20020000 + 0x100*i
(+0xC perpetrator count, +0x10 -> array at event + 0x80, +0x14 state), people 0x20030000 + 0x100*k (+0x40 id
0x1000 + k). Golden line: name id | events "state:perps" (perps = person numbers joined by '.', '-' none) |
the returned event index (-1 none).
"""
import sys

POL, NODE, EV, PER = 0x20000000, 0x20010000, 0x20020000, 0x20030000

# name, person id asked, events [(state, [person numbers])]
CASES = [
    ("none", 0x1001, []),
    ("single", 0x1001, [(2, [1])]),
    ("not_named", 0x1001, [(2, [2, 3])]),
    ("lowest_state", 0x1002, [(4, [2]), (1, [1, 2]), (3, [2])]),
    ("tie_first", 0x1003, [(2, [3]), (2, [1, 3])]),
    ("first_high", 0x1001, [(9, [1]), (12, [1])]),
    ("state_bits", 0x1001, [(0x25, [1]), (0x43, [1])]),
    ("zero_after", 0x1001, [(5, [2]), (5, [1]), (0, [3, 1])]),
    ("empty_perps", 0x1001, [(0, []), (7, [1])]),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def spec():
    out = []
    for name, pid, evs in CASES:
        out += ["case " + name, "func 578a30", "this %x" % POL, "arg %x" % pid]
        out += [w(PER + 0x100 * k + 0x40, 0x1000 + k, 4) for k in range(1, 6)]
        out += [w(POL + 0xF8, NODE if evs else 0, 4)]
        for i, (state, perps) in enumerate(evs):
            n, e = NODE + 0x10 * i, EV + 0x100 * i
            out += [w(n, e, 4), w(n + 4, NODE + 0x10 * (i + 1) if i + 1 < len(evs) else 0, 4)]
            out += [w(e + 0xC, len(perps), 1), w(e + 0x10, e + 0x80, 4), w(e + 0x14, state, 4)]
            out += [w(e + 0x80 + 4 * k, PER + 0x100 * p, 4) for k, p in enumerate(perps)]
        out += ["end"]
    print("\n".join(out))


def parse(path):
    import re
    ret, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
        elif cur and l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            ret[cur] = int(m.group(2), 16) if m.group(1) == "true" else None
    print("# Police_event_of_person 0x578A30 in the emulator (tools/eventofpersoncases.py)")
    for name, pid, evs in CASES:
        r = ret.get(name)
        if r is None:
            print("# %s FAILED" % name)
            continue
        idx = -1 if r == 0 else (r - EV) // 0x100
        ev = " ".join("%d:%s" % (s, ".".join(map(str, p)) or "-") for s, p in evs) or "none"
        print("%s %d | %s | %d" % (name, pid, ev, idx))


if __name__ == "__main__":
    spec() if sys.argv[1] == "spec" else parse(sys.argv[2])
