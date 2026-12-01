# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the weekly update of kind-6 / kind-7 tiles (0x52D330 / 0x55F270, docs/systems/legal_business.md),
with EmuCall.java on a fabricated block (REAL tile vtables 0x77F8B0 / 0x77FAC8, so every virtual is original code).

    python -I tools/legalweek_cases.py [proj]   prints one line per case: NAME cash legal_income f504 f508 flags cd cost
                                                (the values in crates/sim/tests/legal_week_golden.rs)
Memory: game 0x20100000 (`W7c0024`), block grid 0x20800000, block 0x20810000 (25 tile pointers, land at +0x68), street
tile 0x20900000 (fake vtable 0x20910000: +0x20 -> `xor eax,eax; ret` 0x41827F), tile 0x20000000 at block cell (2, 2),
hood 0x20600000, gang 0x20700000; cost table / records / percent table as in legalbiz_cases.py.
"""
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.argv = [sys.argv[0]] + sys.argv[1:]
import legalbiz_cases as lb  # noqa: E402
from legalbiz_cases import W, TILE, GAME, CTRL  # noqa: E402

GRID, BLK, STREET, SVT, GANG = 0x20800000, 0x20810000, 0x20900000, 0x20910000, 0x20700000
KIND_VT = {6: 0x77F8B0, 7: 0x77FAC8}
RET0 = 0x41827F


def world(kind, land, ctrl_type, flags, cd, cost, works, state, cash=100000, t7=2, share=3):
    a = lb.base()
    a += [W(GAME, GRID, 4), W(GAME + 0x2C8, 1, 4), W(GAME + 0x2D0, 5, 4), W(GAME + 0x2D4, 5, 4), W(GAME + 0x1220, 1, 4),
          W(GRID, BLK, 4), W(BLK + 0x68, land, 1), W(SVT + 0x20, RET0, 4), W(STREET, SVT, 4), W(STREET + 0x28, 1, 4)]
    for i in range(25):
        a.append(W(BLK + 4 * i, STREET, 4))
    a.append(W(BLK + 4 * 12, TILE, 4))
    a += [W(TILE, KIND_VT[kind], 4), W(TILE + 4, 2, 1), W(TILE + 5, 2, 1), W(TILE + 0x2C, CTRL, 4),
          W(TILE + 0x38, (flags << 3) | state, 4), W(TILE + 0x34, 0, 1), W(TILE + 0x35, cd, 1),
          W(TILE + 0x40, (1 if cd else 0) | (2 if works else 0), 4)]
    # CTRL: hood (0x1C) or gang (0x1E); the gang that gets the money
    if ctrl_type == 0x1C:
        a += [W(CTRL + 10, 0x1C, 1), W(CTRL + 0x74, GANG, 4), W(CTRL + 0x84, share, 4)]
        a += [W(GANG + 10, 0x1E, 1)]
    else:
        a += [W(CTRL + 10, 0x1E, 1), W(CTRL + 0x84, share, 4), W(CTRL + 0xF8, 0, 1)]
    if kind == 6:
        a += [W(TILE + 0x6C, cost, 4)]
    else:
        a += [W(TILE + 0x44, t7, 4), W(TILE + 0x4C, cost, 4)]
        r = lb.REC + (5 + t7) * 0x84
        q = lb.REC + t7 * 0x84
        a += [W(r + 0x45, 3 + (land >> 4) % 3, 1), W(r + 0x42, 40, 1), W(q + 0x42, 7 + t7, 1)]
        for g in range(16):
            a.append(W(q + 0x70 + 2 * g, 4 if g == share else 2, 2))
    a.append(W(CTRL + 0x514 if ctrl_type == 0x1E else GANG + 0x514, cash, 4))
    return a


def run_case(name, kind, **kw):
    ctrl_type = kw.get("ctrl_type", 0x1E)
    a = world(kind, kw.get("land", 0x35), ctrl_type, kw.get("flags", 0x100), kw.get("cd", 0), kw.get("cost", 0),
              kw.get("works", 0), kw.get("state", 0), t7=kw.get("t7", 2), share=kw.get("share", 3))
    g = CTRL if ctrl_type == 0x1E else GANG
    reads = ["R%x:4" % (g + o) for o in (0x514, 0x4F0, 0x504, 0x508)] + ["R%x:4" % (TILE + 0x38), "R%x:1" % (TILE + 0x35),
                                                                           "R%x:4" % (TILE + (0x6C if kind == 6 else 0x4C))]
    func = "52d330" if kind == 6 else "55f270"
    out = os.path.join(os.environ.get("TEMP", "."), "legalweek_out.tsv")
    cmd = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", os.path.join(lb.ROOT, "tools", "ghidra.ps1"),
           "-Proj", lb.PROJ, "EmuCall.java", func, lb.GAME_DIR, out, "@%x" % TILE] + a + reads
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=lb.ROOT)
    txt = p.stdout + p.stderr
    vals = [int(m, 16) if False else int(m) for m in re.findall(r"R [0-9a-f]+ = (-?\d+)", txt)]
    ok = "returned: true" in txt or "returned:" in txt
    print(name, vals if vals else txt[-1500:], flush=True)


if __name__ == "__main__":
    only = sys.argv[2:] if len(sys.argv) > 2 else None
    cases = [
        ("k6_gang_open", 6, dict(ctrl_type=0x1E, land=0x35, flags=0x100)),
        ("k6_hood_closed", 6, dict(ctrl_type=0x1C, land=0x72, flags=0x000)),
        ("k6_gang_build_pay", 6, dict(ctrl_type=0x1E, land=0x35, flags=0x000, cd=3, cost=900, works=1, state=1)),
        ("k6_gang_build_state4", 6, dict(ctrl_type=0x1E, land=0x35, flags=0x000, cd=2, cost=900, works=1, state=4)),
        ("k7_gang_open", 7, dict(ctrl_type=0x1E, land=0x35, flags=0x100, t7=2, share=3)),
        ("k7_hood_open", 7, dict(ctrl_type=0x1C, land=0x91, flags=0x100, t7=1, share=2)),
        ("k7_hood_build_pay", 7, dict(ctrl_type=0x1C, land=0x35, flags=0x000, cd=4, cost=1000, works=1, state=2, t7=2, share=3)),
    ]
    for n, k, kw in cases:
        if only and n not in only:
            continue
        run_case(n, k, **kw)
