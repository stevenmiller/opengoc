# SPDX-License-Identifier: GPL-3.0-or-later
"""Tile-level fixture of 0x5382B0 (the tile finishing pass at the end of Economy_new) from an EmuNewCity.java run
(<prefix>.draws + <prefix>.map; docs/systems/new_city.md "Golden").

    python tools/newcity_tiles.py <prefix> <out file>

Output lines:
    first <draws> <seed before>            the re-kinding half (draws before the first 0x548E50 call)
    river <value hex>/<step> ...           the river table game +0x1398 as the map dump shows it
    b <x> <y> <seed before> <draws> <kinds>  one 0x548E50 call per block (rows outer), its draw count and
                                           the block's 25 tile slots (slot = tx*5 + ty) as two hex digits each:
                                           the street kind +0x29 of a kind-0 tile, 'ff' any other tile,
                                           'fe' no tile -- the state the emulator dumped at the end of
                                           Economy_new (0x548E50 does not change kinds).
    end <seed after>
Only counts, seeds and tile kinds are written (no draw values).
"""
import sys

FIRST_SITE = "548ea4(00548e50)"  # local_1c = rand() & 1: the first draw of every 0x548E50 call


def u32(v):
    return int(v) & 0xFFFFFFFF


def main():
    prefix, out = sys.argv[1], sys.argv[2]
    inside = False
    prev_seed = None
    first = 0
    first_seed = None
    blocks = []  # [seed before, draws]
    end_seed = None
    for line in open(prefix + ".draws", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        if f[0] == "enter":
            if f[2] == "5382b0":
                inside = True
                first_seed = prev_seed
            continue
        if f[0] == "exit":
            if inside and f[2] == "5382b0":
                inside = False
                end_seed = prev_seed
                break
            continue
        if not f[0].isdigit():
            continue
        if inside:
            if f[3].strip().startswith(FIRST_SITE):
                blocks.append([prev_seed, 0])
            if blocks:
                blocks[-1][1] += 1
            else:
                first += 1
        prev_seed = u32(f[2])
    w = h = 0
    river = ""
    kinds = {}
    cur = None
    for line in open(prefix + ".map", encoding="utf-8"):
        p = line.split()
        if not p:
            continue
        if p[0] == "size":
            w, h = int(p[1]), int(p[2])
        elif p[0] == "river":
            river = " ".join(p[1:])
        elif p[0] == "B":
            cur = [None] * 25
            kinds[(int(p[1]), int(p[2]))] = cur
        elif p[0] == "T":
            tx, ty = int(p[1]), int(p[2])
            if p[3] == "null":
                v = 0xFE
            elif int(p[4]) != 0:
                v = 0xFF
            else:
                v = int(p[10])
            cur[tx * 5 + ty] = v
    assert len(blocks) == w * h, (len(blocks), w, h)
    with open(out, "w", encoding="utf-8", newline="\n") as o:
        o.write(f"first {first} {first_seed}\n")
        o.write(f"river {river}\n")
        for i, (seed, n) in enumerate(blocks):
            x, y = i % w, i // w
            k = "".join(f"{v:02x}" for v in kinds[(x, y)])
            o.write(f"b {x} {y} {seed} {n} {k}\n")
        o.write(f"end {end_seed}\n")


if __name__ == "__main__":
    main()
