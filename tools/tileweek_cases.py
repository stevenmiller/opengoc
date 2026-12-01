# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the generic tile weekly 0x527640 (slot +0x18 of kinds 1 / 10; kind 8's 0x6FD880 calls it), the
`sim::legal_week::generic` path (docs/systems/legal_business.md), with EmuCall.java on the fabricated block of
legalweek_cases.py (real tile vtables 1: 0x77F710, 8: 0x781A10, 10: 0x7801B0).

    python -I tools/tileweek_cases.py list               case names
    python -I tools/tileweek_cases.py args NAME          EmuCall arguments, one per line; run them from PowerShell:
        $a = python -I tools/tileweek_cases.py args NAME
        & tools\\ghidra.ps1 -Proj N EmuCall.java <func> re\\original $env:TEMP\\tw.tsv "@20000000" @a
      (func: `python -I tools/tileweek_cases.py func NAME`); the printed "R addr = v" values, in order:
      gang cash, legal income, tile +0x38 word, +0x35 countdown, +0x40 word, controller +0x2C, controller fear +0x1C
Memory as in legalweek_cases.py; the controller CTRL (type 0x1E gang / 0x1C hood / 0x15 civilian), owner 0x20680000
(a gang object, slot `+0xF8`). The redraws 0x558D00 / 0x558EC0 are stubbed (graphics).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import legalbiz_cases as lb  # noqa: E402
from legalbiz_cases import W, TILE, CTRL  # noqa: E402
import legalweek_cases as lw  # noqa: E402

KIND_VT = {1: 0x77F710, 8: 0x781A10, 10: 0x7801B0}  # slot +0x18: kinds 1 / 10 0x527640, kind 8 0x6FD880 (-> 0x527640)
FUNC = {1: "527640", 8: "6fd880", 10: "527640"}
OWNER = 0x20680000
STUBS = ["558d00:4:0", "558ec0:4:0"]

# name: kind, controller type (None = no controller), land, flag word (+0x38 bits 3..), state, countdown, bit0 (+0x40),
#       owner gang slot (None = no owner), fear word of the controller
CASES = [
    ("k1_gang", 1, 0x1E, 0x35, 0x100, 0, 0, 0, None, 0),
    ("k8_gang_closed", 8, 0x1E, 0x72, 0x000, 0, 0, 0, None, 0),
    ("k1_hood", 1, 0x1C, 0x91, 0x100, 0, 0, 0, None, 0),
    ("k1_none", 1, None, 0x35, 0x000, 0, 0, 0, None, 0),
    ("k1_state3", 1, 0x1E, 0x35, 0x100, 3, 0, 0, None, 0),
    ("k8_state3", 8, 0x1E, 0x35, 0x100, 3, 0, 0, None, 0),
    ("k1_cd2", 1, 0x1E, 0x35, 0x000, 2, 2, 1, None, 0),
    ("k1_cd1_end", 1, 0x1E, 0x35, 0x000, 2, 1, 1, None, 0),
    ("k1_cd3_first", 1, 0x1E, 0x35, 0x000, 1, 3, 0, None, 0),
    ("k1_civ_owner", 1, 0x15, 0x35, 0x100, 0, 0, 0, 1, 0x10101010),
    ("k1_civ_owner_f1", 1, 0x15, 0x35, 0x101, 0, 0, 0, 2, 0x03030303),
    ("k1_gang_owner", 1, 0x1E, 0x35, 0x100, 0, 0, 0, 2, 0x10101010),
    ("k10_gang", 10, 0x1E, 0x35, 0x100, 0, 0, 0, None, 0),
    ("k1_flag200_gang", 1, 0x1E, 0x35, 0x300, 0, 0, 0, None, 0),
]


def case_args(c):
    name, kind, ctype, land, flags, state, cd, bit0, oslot, fear = c
    a = lw.world(6, land, ctype if ctype in (0x1C, 0x1E) else 0x1E, flags, cd, 0, 0, state)
    # the kind-6 tile of world() becomes a kind 1 / 8 / 10 tile
    a += [W(TILE, KIND_VT[kind], 4), W(TILE + 0x40, bit0, 4), W(TILE + 7, kind, 1)]  # +7: Tile_kind 0x4066DB (virtual +0x20)
    if ctype is None:
        a.append(W(TILE + 0x2C, 0, 4))
    elif ctype not in (0x1C, 0x1E):
        a += [W(lb.CTRL + 10, ctype, 1)]
    a.append(W(CTRL + 0x1C, fear, 4))
    if oslot is not None:
        a += [W(TILE + 0x30, OWNER, 4), W(OWNER + 10, 0x1E, 1), W(OWNER + 0xF8, oslot, 1)]
    g = CTRL if ctype != 0x1C else lw.GANG
    reads = ["R%x:4" % (g + 0x514), "R%x:4" % (g + 0x4F0), "R%x:4" % (TILE + 0x38), "R%x:1" % (TILE + 0x35),
             "R%x:4" % (TILE + 0x40), "R%x:4" % (TILE + 0x2C), "R%x:4" % (CTRL + 0x1C)]
    return a + STUBS + reads


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "list":
        print("\n".join(c[0] for c in CASES))
    else:
        c = next(c for c in CASES if c[0] == sys.argv[2])
        if cmd == "func":
            print(FUNC[c[1]])
        else:
            print("\n".join(case_args(c)))
