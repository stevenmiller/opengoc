# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for Look_reroll 0x726670(look, state) (sim::tile_sale::look_reroll), on the fabricated look
tables of new_business.rs `golden_look` (6 records, 3 sequences, 2 colour lists) behind a fake game object.

    python -I tools/reroll_cases.py args <n>      # prints the EmuTrace argument list of case n (one per line)
    tools\ghidra.ps1 -Proj N EmuTrace.java 726670 re\original @20000000 i:<state> <args...>

Layout: game 0x20100000 (DAT_007c0024): +0x7BC records (0x14 bytes: u8 seq count, +4 u8* seqs, +8 u16 base),
+0x7C4 sequences (0x18 bytes: u8 mid count, +4 u16* mid, +8 extra count, +0xC extra*, +0x10 u8 top count,
+0x14 u16* top), +0x814 / +0x818 colour list 0 (count, u16*), +0x81C / +0x820 colour list 1. Look 0x20000000:
u8 n, +4 / +8 pieces / offsets (0: no GlobalFree), +0xC i16 record, +0x12 byte (5 before).
Output: Q lines for the look words / bytes and +0x0E / +0x10 / +0x12.
"""
import sys

G, REC, SEQ, C0, C1, LOOK, DATA = 0x20100000, 0x20200000, 0x20300000, 0x20400000, 0x20500000, 0x20000000, 0x20600000
RECS = [([0, 1], 100), ([1], 101), ([], 102), ([2, 0, 1], 103), ([2], 104), ([1, 2], 105)]
SEQS = [([200, 201, 202], [], [210, 211]), ([300, 301], [320, 321, 322], [310]), ([400], [420], [410, 411, 412, 413])]
COL0, COL1 = [0, 11, 12, 13, 14], [0, 21, 22, 23]
# (state, n, record, seed)
CASES = [(3, 1, 0, 12345), (3, 2, 1, 999), (3, 3, 3, 4242), (3, 4, 5, 777), (3, 5, 4, 31337), (3, 6, 3, 2024),
         (3, 3, 0, 5), (3, 5, 3, 1), (2, 4, 3, 99), (0, 3, 1, 7)]


def w(a, v, s):
    return "W%x:%x:%d" % (a, v & ((1 << (8 * s)) - 1), s)


def args(i):
    state, n, rec, seed = CASES[i]
    out = [w(0x7C0024, G, 4), w(G + 0x7BC, REC, 4), w(G + 0x7C4, SEQ, 4),
           w(G + 0x814, len(COL0), 4), w(G + 0x818, C0, 4), w(G + 0x81C, len(COL1), 4), w(G + 0x820, C1, 4)]
    for k, v in enumerate(COL0):
        out.append(w(C0 + 2 * k, v, 2))
    for k, v in enumerate(COL1):
        out.append(w(C1 + 2 * k, v, 2))
    d = DATA
    for r, (seqs, base) in enumerate(RECS):
        a = REC + 0x14 * r
        out += [w(a, len(seqs), 1), w(a + 4, d, 4), w(a + 8, base, 2)]
        for k, s in enumerate(seqs):
            out.append(w(d + k, s, 1))
        d += 0x10
    for j, (mid, extra, top) in enumerate(SEQS):
        a = SEQ + 0x18 * j
        for off, lst in ((0, mid), (8, extra), (0x10, top)):
            out += [w(a + off, len(lst), 1), w(a + off + 4, d, 4)]
            for k, v in enumerate(lst):
                out.append(w(d + 2 * k, v, 2))
            d += 0x10
    out += [w(LOOK, n, 1), w(LOOK + 4, 0, 4), w(LOOK + 8, 0, 4), w(LOOK + 0xC, rec, 2), w(LOOK + 0xE, 0x7777, 2),
            w(LOOK + 0x10, 0x8888, 2), w(LOOK + 0x12, 5, 1), "S%x" % seed]
    out += ["Q%x:0:%d" % (LOOK + 4, 2 * n), "Q%x:0:%d" % (LOOK + 8, n), "R%x:2" % (LOOK + 0xE), "R%x:2" % (LOOK + 0x10),
            "R%x:1" % (LOOK + 0x12)]
    return ["i:%x" % state] + out


if __name__ == "__main__":
    if sys.argv[1] == "args":
        print("\n".join(args(int(sys.argv[2]))))
    elif sys.argv[1] == "count":
        print(len(CASES))
