# SPDX-License-Identifier: GPL-3.0-or-later
"""Turn an EmuNewCity.java run (<prefix>.draws / <prefix>.map) into the compact golden the Rust test
crates/sim/tests/new_city_golden.rs replays (docs/systems/new_city.md "Golden").

    python tools/newcity_fixture.py <prefix> <seed hex> <out file>

The fixture lists, in order, every top-level Block_set_type 0x545A40 call that Economy_new 0x5330C0 makes (x, y,
requested type, current type) with the number of random draws made below it (tile layer, train objects) before
the next draw of Economy_new itself or the next top-level call, up to the end of step 7 (the sixth type-0x31 block).
Draws are only counted, never copied: the values come from the game's own LCG.
"""
import sys

ECON = (0x5330C0, 0x5330C0 + 16077)
SET_TYPE = (0x545A40, 0x545A40 + 9735)


def main():
    prefix, seed, out = sys.argv[1], sys.argv[2], sys.argv[3]
    events = []  # ("set", idx, x, y, type, cur) / ("direct", idx) / ("nested", idx, seed_after)
    seeds = {}
    for line in open(prefix + ".draws", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        if f[0] in ("pos", "enter", "exit"):
            continue  # call tracing (tools/newcity_events.py)
        if f[0] == "set":
            ret = int(f[6], 16)
            if SET_TYPE[0] <= ret < SET_TYPE[1]:
                continue  # nested set_type (0x24 / 0x25 / 0x28 / 0x29 split, 0x22 over 0x27)
            events.append(("set", int(f[1]), int(f[2]), int(f[3]), int(f[4], 16), int(f[5], 16)))
        elif f[0] == "crt":
            raise SystemExit("CRT draw inside the generator")
        else:
            idx = int(f[0])
            seeds[idx] = int(f[2]) & 0xFFFFFFFF
            ret = int(f[3].split()[0].split("(")[0], 16)
            events.append(("direct" if ECON[0] <= ret < ECON[1] else "nested", idx))
    lines = []
    sets = []
    first_econ = None
    for ev in events:
        if ev[0] == "direct" and first_econ is None and ev[1] >= 1280:
            first_econ = ev[1]
        if ev[0] == "set":
            sets.append([ev[2], ev[3], ev[4], ev[5], 0])
        elif ev[0] == "nested" and first_econ is not None:
            if not sets:
                raise SystemExit("nested draw %d before any set_type" % ev[1])
            sets[-1][4] += 1
    # cut after the sixth top-level 0x31
    n31 = 0
    cut = len(sets)
    for i, s in enumerate(sets):
        if s[2] == 0x31:
            n31 += 1
            if n31 == 6:
                cut = i + 1
                break
    total = 1280 + sum(1 for ev in events if ev[0] == "direct" and ev[1] >= 1280)  # not used for the cut
    # draws up to the end of step 7: index of the first direct draw after the cut set's nested draws
    end_idx = None
    seen = 0
    for ev in events:
        if ev[0] == "set":
            seen += 1
        elif ev[0] == "direct" and seen >= cut and seen > 0:
            end_idx = ev[1]
            break
    lines.append("seed %s" % seed)
    lines.append("first_econ_draw %d" % first_econ)
    lines.append("end_draw %d seed_after %d" % (end_idx, seeds[end_idx - 1]))
    for line in open(prefix + ".map", encoding="utf-8"):
        if line.startswith(("size", "river_row", "trams", "station", "landmarks", "river ")):
            lines.append(line.rstrip("\n"))
    for s in sets[:cut]:
        lines.append("set %d %d %x %x %d" % tuple(s))
    open(out, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
    print("sets", cut, "end draw", end_idx, "total events", len(events), total)


if __name__ == "__main__":
    main()
