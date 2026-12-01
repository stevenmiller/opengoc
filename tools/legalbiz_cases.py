# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the profit virtuals +0x108 of building kinds 1 / 6 / 7 (docs/systems/legal_business.md):
0x529480 (kinds 1/8/10), 0x52D6F0 (kind 6) and 0x55F540 (kind 7) on fabricated tiles, with EmuCall.java.

    python -I tools/legalbiz_cases.py [proj]      prints one line per case: NAME RESULT   (the values in
                                                  crates/sim/src/legal_business.rs tests)
Memory: tile 0x20000000 (fake vtable 0x20500000: +0xA8 0x525700, +0xB0 0x526560, +0xC8 0x5268B0), game 0x20100000
(`W7c0024`), cost table pointers 0x20200000 (rows 0x20210000 + 0x100 b), records 0x20300000, percent table 0x20400000,
controller 0x20600000.
"""
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROJ = sys.argv[1] if len(sys.argv) > 1 else "7"
GAME_DIR = os.path.join(ROOT, "re", "original")
TILE, GAME, CT, ROWS, REC, PCT, VT, CTRL = 0x20000000, 0x20100000, 0x20200000, 0x20210000, 0x20300000, 0x20400000, 0x20500000, 0x20600000


def W(a, v, s):
    return "W%x:%x:%d" % (a, v & ((1 << (8 * s)) - 1), s)


def base():
    a = [W(0x7C0024, GAME, 4), W(GAME + 0x9E8, CT, 4), W(GAME + 0x9E0, REC, 4), W(GAME + 0x9D0, 5, 4),
         W(GAME + 0x9FC, 4, 1), W(GAME + 0xA00, PCT, 4), W(VT + 0xA8, 0x525700, 4), W(VT + 0xB0, 0x526560, 4),
         W(VT + 0xC8, 0x5268B0, 4), W(TILE, VT, 4)]
    for b in range(16):  # cost rows: pointer per band, cell c of band b = 1000 * b + 10 * c
        a.append(W(CT + 4 * b, ROWS + 0x100 * b, 4))
        for c in range(16):
            a.append(W(ROWS + 0x100 * b + 2 * c, 1000 * b + 10 * c - (500 if c == 7 else 0), 2))
    for i, p in enumerate([60, 80, 100, 130]):
        a.append(W(PCT + i, p, 1))
    return a


def kind7(t, band, state, ctrl, owner, share_g, share):
    """ctrl: None / 0x1C / 0x1E / 0x15 ; record of type t (index 5 + t)."""
    a = base() + [W(TILE + 0x44, t, 4), W(TILE + 0x40, band << 2, 4), W(TILE + 0x38, state, 4)]
    r = REC + (5 + t) * 0x84   # the record the cost column comes from (+0x9D0 + type)
    q = REC + t * 0x84         # the record the extra cost +0x42 and the shares +0x70 come from (quirk: no +0x9D0)
    a += [W(r + 0x45, 3 + band % 3, 1), W(r + 0x42, 40, 1), W(q + 0x42, 7 + t, 1)]
    for g in range(16):
        a.append(W(q + 0x70 + 2 * g, share if g == share_g else 2, 2))
        a.append(W(r + 0x70 + 2 * g, 3, 2))
    if ctrl is not None:
        a += [W(TILE + 0x2C, CTRL, 4), W(CTRL + 10, ctrl, 1), W(CTRL + 0x84, 0x40 | share_g, 4)]
    if owner:
        a.append(W(TILE + 0x30, CTRL + 0x1000, 4))
    return a


def run(func, args, this="@%x" % TILE):
    out = os.path.join(os.environ.get("TEMP", "."), "legalbiz_out.tsv")
    cmd = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
           "-Proj", PROJ, "EmuCall.java", func, GAME_DIR, out, this] + args + ["R%x:4" % 0x7FFFFFF0]
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    m = re.search(r"returned: \w+ EAX=([0-9a-f]+)", p.stdout + p.stderr)
    if not m:
        print(p.stdout[-1500:], p.stderr[-800:])
        return None
    return int(m.group(1), 16)


def s32(v):
    return v - (1 << 32) if v >> 31 else v


def s16(v):
    v &= 0xFFFF
    return v - 0x10000 if v >> 15 else v


if __name__ == "__main__":
    cases = [
        ("k7_hood_open", kind7(2, 3, 0, 0x1C, False, 2, 4)),
        ("k7_gang_open", kind7(1, 7, 0, 0x1E, False, 5, 1)),
        ("k7_gang_setup", kind7(0, 15, 4, 0x1E, False, 0, 0)),
        ("k7_hood_share0", kind7(3, 0, 0, 0x1C, False, 1, 0)),
        ("k7_hood_share_big", kind7(2, 9, 0, 0x1C, False, 3, 9)),
        ("k7_other_ctrl", kind7(2, 4, 0, 0x15, False, 2, 4)),
        ("k7_owner_only", kind7(2, 4, 0, None, True, 2, 4)),
        ("k7_nobody", kind7(2, 4, 0, None, False, 2, 4)),
    ]
    for name, a in cases:
        r = run("55f540", a)
        print(name, None if r is None else s32(r), flush=True)
    for name, f, band in [("k1_b0", "529480", 0), ("k1_b5", "529480", 5), ("k1_b15", "529480", 15), ("k6_b2", "52d6f0", 2), ("k6_b15", "52d6f0", 15)]:
        r = run(f, base() + [W(TILE + 0x40, band << 2, 4)])
        print(name, None if r is None else s16(r), flush=True)
