# SPDX-License-Identifier: GPL-3.0-or-later
"""Turn an EmuNewCity.java run with call tracing (<prefix>.draws with enter / exit / pos lines) into the event list
of the whole Economy_new 0x5330C0 that crates/sim/tests/new_city_full.rs replays (docs/systems/new_city.md "Golden").

    python tools/newcity_events.py <prefix> <seed hex> <out file>

Output lines, in order:
    set <x> <y> <type hex> <current type hex> <draws inside> <seed before>
    call <func hex> <draws inside> <seed before>
    xdraw <func hex> <draws> <seed before>
    end <draws> <seed after>
`set` / `call`: a traced call (Block_set_type 0x545A40, builders) made by Economy_new or by a *transparent* builder
(ported at the block level: its own draws and its set_type calls are checked, see TRANSPARENT). `xdraw`: draws in
an untraced callee (tile layer of a transparent builder, object constructors), merged while consecutive.
Draws made by Economy_new / transparent builders themselves are not listed: the Rust port makes them; the seed
before each event checks them. Draw values are never copied, only counts and the game LCG seed.
"""
import sys

ECON = 0x5330C0
TRANSPARENT = {0x539F60, 0x537170, 0x537D70, 0x5394A0}  # ported at the block level in new_city.rs (pick_lot, grow_seeds, build_grown, big_lots)
FIRST_ECON_DRAW = 1280  # Block_ctor draws come first (40 x 32)


def main():
    prefix, seed, out = sys.argv[1], sys.argv[2], sys.argv[3]
    seed_after = {}
    stack = []  # open traced calls
    top = []  # events
    n = 0
    pos = None
    in_econ = False
    for line in open(prefix + ".draws", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        if f[0] == "crt":
            raise SystemExit("CRT draw inside the generator")
        if f[0] in ("biz", "bb", "il"):
            continue  # Business_setup / 0x54D850 argument lines (newer EmuNewCity runs)
        if f[0] == "pos":
            pos = (f[1], f[2])
            continue
        if f[0] == "set":
            c = stack[-1]
            assert c["func"] == 0x545A40, line
            c["set"] = (pos if pos is not None else (f[2], f[3])) + (f[4], f[5])
            pos = None
            continue
        if f[0] == "enter":
            idx, func = int(f[1]), int(f[2], 16)
            visible = all(s["func"] in TRANSPARENT for s in stack) and idx >= FIRST_ECON_DRAW
            c = {"func": func, "start": idx, "visible": visible and func not in TRANSPARENT}
            stack.append(c)
            if c["visible"]:
                top.append(c)
            continue
        if f[0] == "exit":
            idx, func = int(f[1]), int(f[2], 16)
            c = stack.pop()
            assert c["func"] == func, (c, line)
            c["n"] = idx - c["start"]
            if len(f) > 3:
                c["to"] = f[3]  # Block_set_type: the type the block ended with
            continue
        idx = int(f[0])
        seed_after[idx] = int(f[2]) & 0xFFFFFFFF
        n = idx + 1
        if idx < FIRST_ECON_DRAW or not all(s["func"] in TRANSPARENT for s in stack):
            continue
        caller = f[3].split()[0]
        func = int(caller.split("(")[1].rstrip(")"), 16)
        if func == ECON or func in TRANSPARENT:
            continue  # own draw: made by the port
        last = top[-1] if top else None
        if last is not None and "x" in last and last["start"] + last["n"] == idx:
            last["n"] += 1
        else:
            top.append({"func": func, "x": True, "start": idx, "n": 1})
    # Older runs have no "to" on the exit line: infer it from the next set_type on the same block (its current
    # type), else from the final map dump.
    final = {}
    try:
        for line in open(prefix + ".map", encoding="utf-8"):
            if line.startswith("B ") and "null" not in line:
                f = line.split()
                final[(f[1], f[2])] = f[3]
    except FileNotFoundError:
        pass
    sets = [c for c in top if c.get("func") == 0x545A40 and "set" in c]
    for i, c in enumerate(sets):
        if "to" in c:
            continue
        key = c["set"][:2]
        nxt = next((d for d in sets[i + 1:] if d["set"][:2] == key), None)
        if nxt is not None:
            c["to"] = nxt["set"][3]
        elif key in final:
            c["to"] = final[key]
    lines = ["seed %s" % seed]
    for c in top:
        if "n" not in c:
            print("unfinished call %x: partial run, no end line" % c["func"])
            break
        before = seed_after[c["start"] - 1]
        if "x" in c:
            lines.append("xdraw %x %d %d" % (c["func"], c["n"], before))
        elif c["func"] == 0x545A40:
            x, y, t, cur = c["set"]
            lines.append("set %s %s %s %s %d %d" % (x, y, t, cur, c["n"], before) + (" " + c["to"] if "to" in c else ""))
        else:
            lines.append("call %x %d %d" % (c["func"], c["n"], before))
    if not stack:
        lines.append("end %d %d" % (n, seed_after[n - 1]))
    if final:
        # the block grid when Economy_new returns, row by row: type (hex) and +0x68
        order = sorted(final, key=lambda k: (int(k[1]), int(k[0])))
        lines.append("types " + " ".join(final[k] for k in order))
        vals = {}
        for line in open(prefix + ".map", encoding="utf-8"):
            if line.startswith("B ") and "null" not in line:
                f = line.split()
                vals[(f[1], f[2])] = f[4]
        lines.append("values " + " ".join(vals[k] for k in order))
    open(out, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
    print("events", len(lines) - 2, "draws", n)


if __name__ == "__main__":
    main()
