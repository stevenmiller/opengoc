# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator golden cases for Lieutenant_schedule_cleanup 0x494D50 (and its comparator 0x493AE0).

  python tools/cleanupcases.py ps1 <out.ps1> <outdir>   -> PowerShell script running EmuCall once per case
  python tools/cleanupcases.py rust <outdir>            -> Rust case table (stdout) from the EmuCall outputs

Fake objects (EmuCall -Proj 5, oracle mode): lieutenant 0x20000000 (+0x240 slot count, +0x248 slot array with its
count at -4, plan list +0x258 head / +0x25C tail / +0x264 count / +0x274 = 1), slots 0x18 bytes (person, hours
array, current plan), hours arrays 0x20002000 + k * 0x100, persons 0x20010000 + k * 0x200 (+0x24 life bits 0,
+0x84 bit 7 = arrested; slot person 0 = already empty), list nodes 0x20020000 + k * 0x10 (data, next, prev), plans
0x20030000 + k * 0x100 (+0x10 kind 7, +0x11 men, +0x18 target 0 = valid, +0x50, +0x54, +0x5C hours, +0x64),
game 0x20040000 (global 0x7C0024; crime minimum +0x16FC + 7 * 0x20), hour count 0x7C4750, rand seed 0x9008E4.
Dead-person branch (helper run8misc): `python tools/cleanupcases.py dead <outdir>` writes <outdir>/dead.ps1 (EmuCall
-Proj 16 per case), `deadrust <outdir>` prints the table of tests/cleanup_golden.rs `dead_cases`. Slot state "D" =
person +0x24 life bits 2 << 27 (killed), +0x40 an id; `Game_object_by_id` 0x664E30 is stubbed to return the case's
replacement REPL 0x20018000 (or 0): "L" alive, "A" arrested, "D" killed, "0" none, "H" a killed class-0x1D hood whose
gangster (+0xBC = LEADER 0x20019000) has him last in his +0x114 list (nodes 0x2001A000 + k * 0x10 after `others`
members, +0x118 tail, +0x120 count). Extra reads: the leader's list, game +0x1C4 (graveyard list, 0x45C670).
"""
import random
import re
import sys
from pathlib import Path

LT, ARR, HRS, PERS, NODES, PLANS, GAME = 0x20000000, 0x20001000, 0x20002000, 0x20010000, 0x20020000, 0x20030000, 0x20040000
REPL, LEADER, LNODES = 0x20018000, 0x20019000, 0x2001A000
KIND = 7


def make_cases():
    cases = []
    # (name, seed, hours, min, slots [(state 'L' live / 'A' arrested / 'E' empty, hours [plan idx or -1], cur)],
    #  plans [(men, f50, f54, f5c, f64)])
    H = 6
    cases.append(("unit", 1, H, 1,
                  [("L", [0, 0, 2, -1, -1, -1], -1), ("A", [0, 0, -1, -1, -1, -1], -1), ("L", [0, 0, 1, -1, -1, -1], -1)],
                  [(3, 0, 0, 2, 0), (1, 0, 1, 1, 0), (1, 0, 0, 1, 0)]))
    cases.append(("minleft", 1, H, 2, [("L", [0] + [-1] * 5, -1), ("E", [0] + [-1] * 5, -1)], [(2, 0, 0, 1, 0)]))
    cases.append(("nolive", 1, H, 0, [("A", [0] + [-1] * 5, -1), ("E", [-1] * 6, -1)], [(1, 0, 0, 1, 0)]))
    cases.append(("running", 5, H, 1,
                  [("L", [0, 0, 1, 1, -1, -1], 0), ("E", [-1] * 6, -1), ("L", [2, 2, 2, -1, -1, -1], -1)],
                  [(1, 0, 1, 2, 0), (1, 0, 1, 2, 0), (1, 0, 0, 3, 4)]))
    cases.append(("toolong", 9, 4, 1,
                  [("L", [0, 0, 0, 0], -1), ("A", [1, 1, -1, -1], -1), ("L", [1, 1, -1, -1], -1), ("L", [-1] * 4, -1)],
                  [(1, 0, 0, 4, 0), (2, 0, 0, 2, 3), (3, 0, 0, 5, 1)]))
    rng = random.Random(4931)
    for k in range(12):
        hours = rng.choice([4, 6, 8])
        n = rng.randint(2, 6)
        np_ = rng.randint(1, 6)
        plans = []
        for _ in range(np_):
            plans.append((rng.randint(1, 4), rng.choice([0, 0, 1]), rng.choice([0, 0, 1]), rng.randint(1, hours),
                          rng.randint(0, 3)))
        slots = []
        for s in range(n):
            hs = [rng.choice([-1, -1] + list(range(np_))) for _ in range(hours)]
            st = rng.choice("LLLAE")
            cur = rng.choice([-1, -1] + list(range(np_)))
            slots.append((st, hs, cur))
        if all(s[0] == "L" for s in slots):
            slots[rng.randrange(n)] = ("A",) + slots[0][1:]
        cases.append(("rnd%d" % k, rng.randrange(1 << 32), hours, rng.randint(1, 3), slots, plans))
    return cases


def make_dead_cases():
    """(name, seed, hours, min, slots, plans, repl state, other squad members before him)"""
    H = 4
    cases = []
    for r in "LAD0H":
        cases.append(("dead" + r, 3, H, 1,
                      [("L", [0, 0, -1, -1], -1), ("D", [0, 0, 1, -1], 1), ("L", [1, -1, -1, -1], -1)],
                      [(2, 0, 0, 2, 0), (1, 0, 1, 1, 0)], r, 0))
    cases.append(("deadH2", 7, H, 1, [("D", [0, 0, -1, -1], -1), ("L", [0, 0, -1, -1], 0)], [(2, 0, 1, 2, 0)], "H", 2))
    cases.append(("deadL1", 11, H, 1, [("D", [0, 0, 0, -1], 0)], [(1, 0, 1, 3, 0)], "L", 0))
    cases.append(("deadAA", 13, H, 2, [("D", [0, -1, -1, -1], -1), ("A", [0, -1, -1, -1], -1), ("L", [-1] * 4, -1)],
                  [(2, 0, 0, 1, 0)], "A", 0))
    return cases


def args(c):
    name, seed, hours, mn, slots, plans = c[:6]
    repl, others = (c[6], c[7]) if len(c) > 6 else (None, 0)
    w = []

    def W(a, v, s=4):
        w.append("W%x:%x:%d" % (a, v & 0xFFFFFFFF, s))
    W(0x7C4750, hours)
    W(0x7C0024, GAME)
    W(GAME + 0x16FC + KIND * 0x20, mn)
    W(0x9008E4, seed)
    W(ARR, len(slots))
    W(LT + 0x240, len(slots))
    W(LT + 0x248, ARR + 4)
    for k, (st, hs, cur) in enumerate(slots):
        s = ARR + 4 + k * 0x18
        p = PERS + k * 0x200
        if st != "E":
            W(s, p)
            W(p + 0x84, 0x80 if st == "A" else 0)
        if st == "D":
            W(p + 0x24, 2 << 27)
            W(p + 0x40, 0x7000 + k)
        W(s + 4, HRS + k * 0x100)
        if cur >= 0:
            W(s + 8, PLANS + cur * 0x100)
        for h, v in enumerate(hs):
            if v >= 0:
                W(HRS + k * 0x100 + 4 * h, PLANS + v * 0x100)
    for k, (men, f50, f54, f5c, f64) in enumerate(plans):
        a, nd = PLANS + k * 0x100, NODES + k * 0x10
        W(a + 0x10, KIND, 1)
        W(a + 0x11, men, 1)
        for off, v in ((0x50, f50), (0x54, f54), (0x5C, f5c), (0x64, f64)):
            if v:
                W(a + off, v)
        W(nd, a)
        if k + 1 < len(plans):
            W(nd + 4, nd + 0x10)
        if k > 0:
            W(nd + 8, nd - 0x10)
    if plans:
        W(LT + 0x258, NODES)
        W(LT + 0x25C, NODES + (len(plans) - 1) * 0x10)
    W(LT + 0x264, len(plans))
    W(LT + 0x274, 1)
    stub = []
    if repl is not None:
        stub = ["664e30:4:%x" % (0 if repl == "0" else REPL)]
        if repl in "ADH":
            W(REPL + 0x24, 0 if repl == "A" else 2 << 27)
        if repl == "A":
            W(REPL + 0x84, 0x80)
        if repl == "H":
            W(REPL + 0x0A, 0x1D, 1)
            W(REPL + 0xBC, LEADER)
            n = others + 1
            for k in range(n):
                nd = LNODES + k * 0x10
                W(nd, PERS + 0x1000 + k * 0x200 if k < others else REPL)
                if k + 1 < n:
                    W(nd + 4, nd + 0x10)
                if k > 0:
                    W(nd + 8, nd - 0x10)
            W(LEADER + 0x114, LNODES)
            W(LEADER + 0x118, LNODES + others * 0x10)
            W(LEADER + 0x120, n)
    r = ["R20000240:4", "R9008e4:4", "R2000017a:1", "R20000280:1"]
    for k in range(len(slots)):
        r.append("R[20000248]+%x:4" % (k * 0x18))
        r.append("R[20000248]+%x:4" % (k * 0x18 + 8))
        for h in range(hours):
            r.append("R[[20000248]+%x]+%x:4" % (k * 0x18 + 4, 4 * h))
    for k in range(len(plans)):
        r.append("R%x:1" % (PLANS + k * 0x100 + 0x11))
        r.append("R%x:4" % (PLANS + k * 0x100 + 0x50))
    if repl is not None:
        for k in range(len(slots)):
            r.append("R[20000248]+%x:4" % (k * 0x18))
        r += ["R%x:4" % (LEADER + 0x114), "R%x:4" % (LEADER + 0x118), "R%x:4" % (LEADER + 0x120),
              "R%x:4" % (LEADER + 0x124), "R%x:4" % (LEADER + 0x128), "R%x:4" % (LEADER + 0x12C),
              "R%x:4" % (GAME + 0x1C4), "R%x:4" % (GAME + 0x1C8), "R%x:4" % (GAME + 0x1D0)]
    return w + r + stub


def ps1(out, outdir):
    lines = ['$repo = $env:OPENGOC_REPO_ROOT', '$game = $env:OPENGOC_GAME_DIR',
             'if (-not $repo -or -not $game) { throw "Set OPENGOC_REPO_ROOT and OPENGOC_GAME_DIR." }',
             'Set-Location $repo']
    for c in make_cases():
        a = " ".join("'%s'" % x for x in args(c))
        lines.append("& (Join-Path $repo 'tools/ghidra.ps1') -Proj 5 EmuCall.java 494D50 $game "
                     "\"%s/%s.tsv\" '@20000000' %s | Out-File -Encoding utf8 \"%s/%s.out\"" % (outdir, c[0], a, outdir, c[0]))
    Path(out).write_text("\n".join(lines) + "\n", encoding="utf-8")



def rust(outdir):
    def pid(v):
        v &= 0xFFFFFFFF
        return "None" if v == 0 else "Some(%d)" % ((v - PLANS) // 0x100 + 1)
    for c in make_cases():
        name, seed, hours, mn, slots, plans = c
        txt = Path(outdir, name + ".out").read_text(encoding="utf-8-sig")
        if "returned: true" not in txt:
            print("// %s: FAILED %s" % (name, txt.replace("\n", " ")[:200]))
            continue
        vals = [int(m.group(1)) for m in re.finditer(r"^R \S+ = (-?\d+)", txt, re.M)]
        cnt, seed2, f17a, f280 = vals[:4]
        i = 4
        out_slots = []
        for k in range(len(slots)):
            person, cur = vals[i], vals[i + 1]
            hs = vals[i + 2:i + 2 + hours]
            i += 2 + hours
            if k < cnt:
                out_slots.append("(%s, [%s])" % (pid(cur), ", ".join(pid(v) for v in hs)))
        out_plans = []
        for k in range(len(plans)):
            out_plans.append("(%d, %d)" % (vals[i] & 0xFF, vals[i + 1]))
            i += 2
        sl = ", ".join('("%s", vec![%s], %d)' % (st, ", ".join(str(v + 1) for v in hs), cur + 1) for st, hs, cur in slots)
        pl = ", ".join("(%d, %d, %d, %d, %d)" % p for p in plans)
        print('    ("%s", %#x, %d, %d, vec![%s], vec![%s], %#x, %d, vec![%s], vec![%s]),' % (
            name, seed, hours, mn, sl, pl, seed2 & 0xFFFFFFFF, cnt, ", ".join(out_slots), ", ".join(out_plans)))
        print("    // %s: +0x17A %d, +0x280 %d" % (name, f17a, f280))


def dead_rust(outdir):
    """Rows for tests/cleanup_golden.rs `dead_cases`: the cleanup_rest row (slot "D" becomes "L" when the case's
    replacement was kept by the person pass, else "E"), then (repl, +0x17A, +0x280, the slot persons after as
    0 none / 1 REPL / 2 other, leader +0x120 count, graveyard list +0x1D0 count)."""
    def pid(v):
        v &= 0xFFFFFFFF
        return "None" if v == 0 else "Some(%d)" % ((v - PLANS) // 0x100 + 1)
    for c in make_dead_cases():
        name, seed, hours, mn, slots, plans, repl, others = c
        txt = Path(outdir, name + ".out").read_text(encoding="utf-8-sig")
        if "returned: true" not in txt:
            print("// %s: FAILED %s" % (name, txt.replace("\n", " ")[:300]))
            continue
        vals = [int(m.group(1)) for m in re.finditer(r"^R \S+ = (-?\d+)", txt, re.M)]
        cnt, seed2, f17a, f280 = vals[:4]
        i = 4
        out_slots = []
        for k in range(len(slots)):
            cur, hs = vals[i + 1], vals[i + 2:i + 2 + hours]
            i += 2 + hours
            if k < cnt:
                out_slots.append("(%s, vec![%s])" % (pid(cur), ", ".join(pid(v) for v in hs)))
        out_plans = []
        for k in range(len(plans)):
            out_plans.append("(%d, %d)" % (vals[i] & 0xFF, vals[i + 1]))
            i += 2
        persons = []
        for k in range(len(slots)):
            v = vals[i] & 0xFFFFFFFF
            persons.append(0 if v == 0 else 1 if v == REPL else 2)
            i += 1
        lead = vals[i:i + 6]
        grave = vals[i + 6:i + 9]
        sl = ", ".join('("%s", vec![%s], %d)' % (st, ", ".join(str(v + 1) for v in hs), cur + 1) for st, hs, cur in slots)
        pl = ", ".join("(%d, %d, %d, %d, %d)" % p for p in plans)
        print('    ("%s", "%s", %#x, %d, %d, vec![%s], vec![%s], %#x, %d, vec![%s], vec![%s], (%d, %d, vec!%s, %d, %d)),' % (
            name, repl, seed, hours, mn, sl, pl, seed2 & 0xFFFFFFFF, cnt, ", ".join(out_slots), ", ".join(out_plans),
            f17a, f280, persons, lead[2], grave[2]))
        print("    // %s: leader list head/tail/count %s free head/tail/count %s; graveyard head/tail/count %s" % (
            name, [hex(v & 0xFFFFFFFF) for v in lead[:3]], [hex(v & 0xFFFFFFFF) for v in lead[3:]],
            [hex(v & 0xFFFFFFFF) for v in grave]))


def dead_ps1(outdir):
    lines = ['$repo = $env:OPENGOC_REPO_ROOT', '$game = $env:OPENGOC_GAME_DIR',
             'if (-not $repo -or -not $game) { throw "Set OPENGOC_REPO_ROOT and OPENGOC_GAME_DIR." }',
             'Set-Location $repo']
    for c in make_dead_cases():
        a = " ".join("'%s'" % x for x in args(c))
        lines.append(r'& (Join-Path $repo "tools/ghidra.ps1") -Proj 16 EmuCall.java 494D50 $game "%s/%s.tsv" ' % (outdir, c[0])
                     + "'@20000000' %s | Out-File -Encoding utf8 \"%s/%s.out\"" % (a, outdir, c[0]))
    Path(outdir, "dead.ps1").write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "dead":
        dead_ps1(sys.argv[2])
    elif sys.argv[1] == "deadrust":
        dead_rust(sys.argv[2])
    elif sys.argv[1] == "ps1":
        ps1(sys.argv[2], sys.argv[3])
    else:
        rust(sys.argv[2])
