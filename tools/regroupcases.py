# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator golden cases for `Group23_regroup_home` 0x6EFA50 (Type23 vtable 0x781748 slot +0x0C) and the
follower init 0x702710 (Person19 vtable 0x781E58 slot +0x0C) it runs on the leader and on each new member.

  python tools/regroupcases.py ps1 <outdir>    -> <outdir>/regroup.ps1 (EmuCall -Proj 16, one run per case)
  python tools/regroupcases.py rust <outdir>   -> Rust case table (stdout) for crates/sim/tests/regroup_golden.rs

Fake objects: leader 0x20000000 (vtable 0x781748, type 0x23, +0x28 flags, members list +0x7C head / +0x80 tail /
+0x88 count with `have` fabricated nodes 0x20001000 + k * 0x10 whose persons 0x20002000 + k * 0x100 are not read,
home +0xCC x / +0xCE y), game 0x20040000 (global 0x7C0024; difficulty byte +0x25BD), players 0x20050000 (global
0x7C0014; AI byte +0x5FC + g), REPORTER_SQUEAL_BASE 0x902800, rand seed 0x9008E4.
Stubbed (verified on their own in sim::person / new_business): Civilian_init 0x5D1FB0, Name_pick (face pick)
thunk 0x405DF8, Body_reroll thunk 0x402E28, Civilian_set_pos 0x5D1E50 (virtual +4), Entity_unlink_from_map
0x712810, Pos_in_gang_territory thunk 0x4038C3 (returns the case's `terr` for every gang). Real: 0x702710's gang
loop (GangIsAi, difficulty switch, virtual +0x68 / Actor_set_gang_attr2 / virtual +0x78 0x7029B0 /
Actor_set_attitude), Person19_ctor 0x702640, list append 0x45E470, operator_new.
"""
import random
import re
import sys
from pathlib import Path

LEADER, NODES, PERS, GAME, PLAYERS = 0x20000000, 0x20001000, 0x20002000, 0x20040000, 0x20050000


def make_cases():
    # (name, seed, difficulty, ai[4], terr, squeal, have, flags28, home (x, y))
    cases = [
        ("d0", 1, 0, [0, 0, 0, 0], 0, 125, 7, 0x0B, (300, 41)),
        ("d1", 2, 1, [0, 1, 1, 1], 1, 125, 7, 0x0A, (12, 260)),
        ("d2", 3, 2, [0, 1, 0, 1], 0, 10, 6, 0x15, (3, 4)),
        ("d3", 4, 3, [1, 1, 1, 1], 1, 200, 8, 0x01, (90, 91)),
        ("d5", 5, 5, [0, 0, 1, 1], 0, 0, 5, 0x1F, (511, 2)),
    ]
    rng = random.Random(6511)
    for k in range(5):
        cases.append(("rnd%d" % k, rng.randrange(1 << 31), rng.choice([0, 1, 2, 3]),
                      [rng.choice([0, 1]) for _ in range(4)], rng.choice([0, 1]), rng.randrange(256),
                      rng.randint(4, 7), rng.randrange(32), (rng.randrange(512), rng.randrange(512))))
    return cases


def args(c):
    name, seed, diff, ai, terr, squeal, have, f28, home = c
    w = []

    def W(a, v, s=4):
        w.append("W%x:%x:%d" % (a, v & ((1 << (8 * s)) - 1), s))
    W(0x9008E4, seed)
    W(0x7C0024, GAME)
    W(0x7C0014, PLAYERS)
    W(GAME + 0x25BD, diff, 1)
    for g in range(4):
        W(PLAYERS + 0x5FC + g, ai[g], 1)
    W(0x902800, squeal)
    W(LEADER, 0x781748)
    W(LEADER + 0x0A, 0x23, 1)
    W(LEADER + 0x28, f28)
    for k in range(have):
        nd = NODES + k * 0x10
        W(nd, PERS + k * 0x100)
        if k + 1 < have:
            W(nd + 4, nd + 0x10)
        if k > 0:
            W(nd + 8, nd - 0x10)
    if have:
        W(LEADER + 0x7C, NODES)
        W(LEADER + 0x80, NODES + (have - 1) * 0x10)
    W(LEADER + 0x88, have)
    W(LEADER + 0xCC, home[0], 2)
    W(LEADER + 0xCE, home[1], 2)
    r = ["R9008e4:4", "R20000088:4", "R20000018:4", "R2000001c:4", "R20000020:4", "R20000028:4", "R20000058:1",
         "R2000003e:1", "R2000003f:1"]
    t = "[[20000080]]"
    r += ["R%s+18:4" % t, "R%s+1c:4" % t, "R%s+20:4" % t, "R%s+28:4" % t, "R%s+58:1" % t, "R%s+3e:1" % t,
          "R%s+3f:1" % t, "R%s+70:4" % t, "R%s+a:1" % t, "R%s:4" % t]
    stub = ["5d1fb0:0:0", "405df8:16:0", "402e28:4:0", "5d1e50:4:0", "712810:0:0", "4038c3:4:%x" % terr]
    return w + r + stub


def ps1(outdir):
    lines = ['$repo = $env:OPENGOC_REPO_ROOT', '$game = $env:OPENGOC_GAME_DIR',
             'if (-not $repo -or -not $game) { throw "Set OPENGOC_REPO_ROOT and OPENGOC_GAME_DIR." }',
             'Set-Location $repo']
    for c in make_cases():
        a = " ".join("'%s'" % x for x in args(c))
        lines.append("& (Join-Path $repo 'tools/ghidra.ps1') -Proj 16 EmuCall.java 6EFA50 $game \"%s/%s.tsv\" " % (outdir, c[0])
                     + "'@20000000' %s | Out-File -Encoding utf8 \"%s/%s.out\"" % (a, outdir, c[0]))
    Path(outdir, "regroup.ps1").write_text("\n".join(lines) + "\n", encoding="utf-8")


def rust(outdir):
    for c in make_cases():
        name, seed, diff, ai, terr, squeal, have, f28, home = c
        txt = Path(outdir, name + ".out").read_text(encoding="utf-8-sig")
        if "returned: true" not in txt:
            print("// %s: FAILED %s" % (name, txt.replace("\n", " ")[:300]))
            continue
        v = [int(m.group(1)) & 0xFFFFFFFF for m in re.finditer(r"^R \S+ = (-?\d+)", txt, re.M)]
        for k in (6, 7, 8, 13, 14, 15, 17):  # the 1-byte reads
            v[k] &= 0xFF
        seed2, cnt, lh, lf, la, l28, l58, l3e, l3f = v[:9]
        mh, mf, ma, m28, m58, m3e, m3f, m70, m0a, mvt = v[9:19]
        print('    ("%s", %#x, %d, [%s], %d, %d, %d, %#x, (%d, %d), %#x, %d, [%#x, %#x, %#x, %#x, %d, %d, %d], '
              '[%#x, %#x, %#x, %#x, %d, %d, %d, %#x, %#x, %#x]),' % (
                  name, seed, diff, ", ".join(str(x) for x in ai), terr, squeal, have, f28, home[0], home[1], seed2, cnt,
                  lh, lf, la, l28, l58, l3e, l3f, mh, mf, ma, m28, m58, m3e, m3f, m70, m0a, mvt))


if __name__ == "__main__":
    {"ps1": ps1, "rust": rust}[sys.argv[1]](sys.argv[2])
