# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the econ3 pieces (docs/systems/econ3.md): slot +0x18 of kinds 5 / 9 (0x6272B0, kind 3's), kind 8
(0x6FD880, byte +0x44 == 4), the sale `Gang_sell_property` 0x6D8E60 from the kind-6 / kind-7 weekly (flag 0x200) and the
people cleanup 0x61FD20. Same fabricated block as legalweek_cases.py (real tile vtables).

    python -I tools/econ3_cases.py list           case names
    python -I tools/econ3_cases.py func NAME      the function to call
    python -I tools/econ3_cases.py args NAME      EmuCall arguments, one per line; run from PowerShell (no Bypass):
        $a = python -I tools/econ3_cases.py args NAME
        & tools\\ghidra.ps1 -Proj 9 EmuCall.java (python -I tools/econ3_cases.py func NAME) re\\original $env:TEMP\\e3.tsv "@20000000" @a
The printed "R addr = v" values are listed per case in `READS` (and in crates/sim/tests/econ3_golden.rs).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_argv = sys.argv
sys.argv = [_argv[0], "9"]
import legalbiz_cases as lb  # noqa: E402
import legalweek_cases as lw  # noqa: E402
sys.argv = _argv
from legalbiz_cases import W, TILE, CTRL, GAME  # noqa: E402

GANG = lw.GANG
VT = {5: 0x77E140, 6: 0x77F8B0, 7: 0x77FAC8, 8: 0x781A10, 9: 0x77FF68}
STUBS = ["558d00:4:0", "558ec0:4:0"]
ENT = 0x20A00000  # entities for the cleanup, 0x100 apart


def k3_world(kind, ctrl_type, flags, cd, cost, works, state, counters=(0, 0, 0)):
    """A kind 5 / 9 tile (kind 3 class layout: cost +0x60, counters +0x64 / +0x66 / +0x68)."""
    a = lw.world(6, 0x35, ctrl_type, flags, cd, 0, works, state)
    # +0x40: works bit only (bit 0 clear = the first week of the works: the counters move to the gang's statistics)
    a += [W(TILE, VT[kind], 4), W(TILE + 7, kind, 1), W(TILE + 0x60, cost, 4), W(TILE + 0x40, 2 if works else 0, 4)]
    for i, c in enumerate(counters):
        a.append(W(TILE + 0x64 + 2 * i, c, 2))
    return a


def gang_reads(ctrl_type):
    g = CTRL if ctrl_type == 0x1E else GANG
    return ["R%x:4" % (g + o) for o in (0x514, 0x4F0, 0x504, 0x508, 0x4F8)]


def k3_case(kind, ctrl_type, **kw):
    a = k3_world(kind, ctrl_type, kw.get("flags", 0x100), kw.get("cd", 0), kw.get("cost", 0), kw.get("works", 0),
                 kw.get("state", 0), kw.get("counters", (0, 0, 0)))
    reads = gang_reads(ctrl_type) + ["R%x:4" % (TILE + 0x38), "R%x:1" % (TILE + 0x35), "R%x:4" % (TILE + 0x60),
                                     "R%x:4" % (TILE + 0x40)]
    reads += ["R%x:4" % (GAME + 0x84F0 + 4 * i) for i in range(3)]
    return "6272b0", a + STUBS + reads


def k8_case(b44, cd, state, flags=0x100):
    a = lw.world(6, 0x35, 0x1E, flags, cd, 0, 0, state)
    a += [W(TILE, VT[8], 4), W(TILE + 7, 8, 1), W(TILE + 0x44, b44, 1), W(TILE + 0x1E, 0x55, 1)]
    reads = gang_reads(0x1E) + ["R%x:4" % (TILE + 0x38), "R%x:1" % (TILE + 0x35), "R%x:4" % (TILE + 0x40),
                                "R%x:1" % (TILE + 0x1E)]
    return "6fd880", a + STUBS + reads


def sell_case(kind, flags=0x300, share=0, ctrl_type=0x1C):
    a = lw.world(kind, 0x35, ctrl_type, flags, 0, 0, 0, 0, share=share)
    a += [W(TILE + 7, kind, 1), W(GANG + 0xF8, 0, 1)]
    reads = gang_reads(ctrl_type) + ["R%x:4" % (TILE + 0x2C), "R%x:4" % (TILE + 0x38), "R%x:1" % (TILE + 0x28)]
    # +0xA8 of kinds 6 / 7 (0x52D030 / 0x55ED70) follow Tile_anchor, which fails on this block once +7 holds the kind
    # (needed by Tile_controlled_by_gang): stubbed to return the controller. Tile_set_controller 0x525710 (called by
    # the sale 0x527890) needs real person objects: stubbed, so the value is computed on the still open building.
    stubs = ["52d030:0:%x" % CTRL, "55ed70:0:%x" % CTRL, "525710:4:0", "52cfa0:4:0", "55ece0:4:0"]
    return ("52d330" if kind == 6 else "55f270"), a + STUBS + stubs + reads


# Cleanup: entities (type, word +0xC, x, y); the tile is at (2, 2).
CLEAN = [(0x10, 0, 2, 2), (0x08, 0, 2, 2), (0x08, 0, 3, 2), (0x02, 0x1F, 2, 2), (0x02, 5, -1, 7), (0x0B, 0, 2, 2),
         (0x1D, 0, 2, 2), (0x01, 4, 2, 2)]


def clean_case(ents=CLEAN):
    a = lw.world(6, 0x35, 0x1E, 0x100, 0, 0, 0, 0)
    a.append(W(TILE + 0x20, ENT, 4))
    for i, (t, c, x, y) in enumerate(ents):
        e = ENT + 0x100 * i
        a += [W(e + 4, x, 2), W(e + 6, y, 2), W(e + 10, t, 1), W(e + 0xC, c, 2),
              W(e + 0x14, ENT + 0x100 * (i + 1) if i + 1 < len(ents) else 0, 4)]
    reads = ["R%x:4" % (TILE + 0x20)] + ["R%x:4" % (ENT + 0x100 * i + 0x14) for i in range(len(ents))]
    return "61fd20", a + STUBS + reads


CASES = {
    "k9_hood_build": lambda: k3_case(9, 0x1C, flags=0, cd=3, cost=900, works=1, state=1, counters=(5, 6, 7)),
    "k9_gang_build_state4": lambda: k3_case(9, 0x1E, flags=0, cd=1, cost=700, works=1, state=4),
    "k5_hood_build": lambda: k3_case(5, 0x1C, flags=0, cd=2, cost=1000, works=1, state=2, counters=(1, 0, 3)),
    "k9_gang_open": lambda: k3_case(9, 0x1E, flags=0x100),
    "k8_44_4_cd3": lambda: k8_case(4, 3, 1),
    "k8_44_4_cd0": lambda: k8_case(4, 0, 0, flags=0),
    "k8_44_3_cd3": lambda: k8_case(3, 3, 1),
    "k6_hood_sell": lambda: sell_case(6),
    "k7_hood_sell": lambda: sell_case(7),
    "k6_gang_sell": lambda: sell_case(6, ctrl_type=0x1E),
    "k6_hood_sell_other_gang": lambda: sell_case(6, share=2),
    "cleanup": clean_case,
    "cleanup_a": lambda: clean_case([(0x08, 0, 2, 2), (0x08, 0, 3, 2), (0x02, 5, -1, 7), (0x0B, 0, 2, 2), (0x1D, 0, 2, 2),
                                     (0x01, 4, 2, 2), (0x0F, 0, 2, 9)]),
    "cleanup_a1": lambda: clean_case([(0x08, 0, 2, 2), (0x08, 0, 3, 2), (0x02, 5, -1, 7)]),
    "cleanup_a2": lambda: clean_case([(0x0B, 0, 2, 2), (0x1D, 0, 2, 2), (0x01, 4, 2, 2), (0x0F, 0, 2, 9)]),
    "cleanup_b":lambda: clean_case([(0x08, 0, 2, 2), (0x02, 0x1F, 2, 2)]),
    "cleanup_keep1":lambda: clean_case([(0x08, 0, 2, 2)]),
    "cleanup_person1": lambda: clean_case([(0x08, 0, 2, 2), (0x10, 0, 2, 2)]),
}

if __name__ == "__main__":
    if sys.argv[1] == "list":
        print("\n".join(CASES))
    elif sys.argv[1] == "func":
        print(CASES[sys.argv[2]]()[0])
    else:
        print("\n".join(CASES[sys.argv[2]]()[1]))
