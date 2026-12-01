#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fight health in the original: run the defender's melee reaction in the emulator and read the field.

The unit-info mod shows a hood's health. The original has no persistent per-person health: the only health
it keeps is the close fight's, bits 10..13 of the fight goal's `+0x10` word (0..15). This tool runs the
original's `Melee_receive` 0x465C20 through the person message handler 0x5D6B70 (code 0x11) in
tools/pe_emu.py on fabricated memory, with a fabricated `CART` (one attack type whose four result lists
each hold one result of damage 3), and prints the health bits before and after one blow.

    python tools/mods_healthcase.py [--game-dir DIR]

`--game-dir` may also come from $OPENGOC_GAME_DIR. Nothing from the game's data files is used or printed: the
CART, the two people, their goals and the animation table are made up here, so the output is a property of
the routine. The port's own reaction (`sim::combat::melee_result`) is checked against these numbers by the
test `game::mods_glue::tests::fight_health_matches_the_emulators_melee_reaction`.
"""

import argparse
import os
import struct
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Fabricated addresses (as tools/patrolcase.py: people, a fake vtable, orders and goal blocks).
PERSON_R, PERSON_A = 0x20001000, 0x20001400
ORDER_R, ORDER_A = 0x20200000, 0x20200100
GOAL_R, GOAL_A = 0x20210000, 0x20220000
VTABLE = 0x20100000
# The game object (`g_game` 0x7C0024) and the two tables the routine reaches: the CART is inline at
# game + 0x6F70 (docs/formats/tables.md), the people animation table pointer at game + 0x858.
GAME_OBJ = 0x10000000
CART = GAME_OBJ + 0x6F70
RECORD, RESULT = 0x10200000, 0x10210000
ANIM, DIRS = 0x10300000, 0x10301000
STUB_80, STUB_B8, STUB_REPLAN = 0x401037, 0x40103C, 0x405830
GAME_PTR, PEOPLE_PTR, RNG_SEED = 0x7C0024, 0x7C0018, 0x9008E4


def w(addr, value, size):
    return "w %x %x %d" % (addr, value & ((1 << (8 * size)) - 1), size)


def goals(addr, head):
    """A goal list at `addr` (count `+4`, head `+8`, tail `+0xC`) holding one goal at `head`."""
    return [w(addr + 4, 1, 2), w(addr + 8, head, 4), w(addr + 0xC, head, 4)]


def goal(addr, kind, phase, attack, flags, opponent=None):
    """A goal block: kind `+5`, phase `+0xC`, attack index `+0xD`, the flags word `+0x10`."""
    out = [w(addr, VTABLE, 4), w(addr + 5, kind, 1), w(addr + 0xC, phase, 1), w(addr + 0xD, attack, 1),
           w(addr + 0xE, 2, 1), w(addr + 0xF, 0, 1), w(addr + 0x10, flags, 4)]
    if opponent is not None:
        out.append(w(addr + 8, opponent, 4))
    out
    return out


def case(seed, health):
    """One blow: the receiver's fight goal carries the health (and the hit bit the earlier start set)."""
    flags = (1 << 3) | (health << 10) | (1 << 9) | 1  # facing, health, hit, front
    out = ["case health%d_seed%x" % (health, seed), "func 5d6b70", "this %x" % PERSON_R,
           "arg %x" % PERSON_A, "arg 11", "seed %x" % seed]
    out += [w(PERSON_R + 0x0A, 0x10, 1), w(PERSON_R + 0x24, 0, 4), w(PERSON_R + 0x54, ORDER_R, 4),
            w(PERSON_R + 0x0E, 1, 1), w(PERSON_R + 0x10, 1, 1), w(PERSON_R + 0x11, 2, 1),
            w(PERSON_R + 0x58, 0, 1), w(PERSON_R + 0x59, 0, 1)]
    out += goals(ORDER_R + 0x54, GOAL_R) + goal(GOAL_R, 13, 3, 0, flags, PERSON_A)
    out += [w(PERSON_A + 0x0A, 0x10, 1), w(PERSON_A + 0x54, ORDER_A, 4), w(PERSON_A + 0x0E, 1, 1),
            w(PERSON_A + 0x10, 1, 1)]
    out += goals(ORDER_A + 0x54, GOAL_A) + goal(GOAL_A, 13, 4, 0, 1 << 3)
    # the vtable slots and the re-plan the handler reaches
    out += [w(VTABLE + 0x80, STUB_80, 4), "stub %x:0:0" % STUB_80, "hit %x" % STUB_80,
            w(VTABLE + 0xB8, STUB_B8, 4), "stub %x:0:0" % STUB_B8, "hit %x" % STUB_B8,
            "stub %x:4:0" % STUB_REPLAN, "hit %x" % STUB_REPLAN]
    # the game object, the people tables and an animation table (all animations: 8 directions, 6 frames)
    out += [w(GAME_PTR, GAME_OBJ, 4), w(PEOPLE_PTR, ANIM, 4), w(GAME_OBJ + 0x858, ANIM, 4),
            "load %x %s" % (ANIM, os.path.join(TMP, "anim.bin")),
            "load %x %s" % (DIRS, os.path.join(TMP, "dirs.bin"))]
    # the CART: one attack type, one result in each list, damage 3 (id 0, trigger frame 2)
    out += [w(CART, 1, 4), w(CART + 4, RECORD, 4), w(RECORD, 0x01010101, 4),
            w(RECORD + 4, RESULT, 4), w(RECORD + 8, RESULT, 4), w(RECORD + 0xC, RESULT, 4),
            w(RECORD + 0x10, RESULT, 4), w(RESULT, 0x03000200, 4)]
    out += ["read %x 4" % (GOAL_R + 0x10), "read %x 4" % RNG_SEED, "end"]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--game-dir", default=os.environ.get("OPENGOC_GAME_DIR"))
    args = ap.parse_args()
    if not args.game_dir:
        print("need --game-dir or $OPENGOC_GAME_DIR", file=sys.stderr)
        return 2
    global TMP
    TMP = tempfile.mkdtemp(prefix="mods-health")
    open(os.path.join(TMP, "dirs.bin"), "wb").write((bytes([0, 0, 0, 0, 6]) + bytes(11)) * 8)
    open(os.path.join(TMP, "anim.bin"), "wb").write(b"".join(struct.pack("<III", 0, 8, DIRS) for _ in range(256)))
    lines = []
    cases = []
    for seed in (0x1234, 0x4321, 0x777):
        for health in (15, 2):
            lines += case(seed, health)
            cases.append((seed, health))
    spec = os.path.join(TMP, "spec.txt")
    open(spec, "w").write("\n".join(lines) + "\n")
    p = subprocess.run([sys.executable, os.path.join(REPO, "tools", "pe_emu.py"), args.game_dir, spec],
                       capture_output=True, text=True)
    if p.returncode != 0:
        print(p.stdout[-2000:], p.stderr[-2000:], sep="\n", file=sys.stderr)
        return p.returncode
    got = {}
    cur = None
    for line in p.stdout.splitlines():
        if line.startswith("case "):
            cur = line[5:]
            got[cur] = {}
        elif line.startswith("read ") and cur:
            addr, _, rest = line[5:].partition(" = ")
            got[cur][int(addr, 16)] = [int(x) for x in rest.split()]
    named = 0
    for seed, health in cases:
        g = got.get("health%d_seed%x" % (health, seed), {})
        fl = g.get(GOAL_R + 0x10)
        if not fl or len(fl) < 4:
            print("health %2d seed %x: no result" % (health, seed))
            continue
        v = sum(b << (8 * i) for i, b in enumerate(fl[:4]))
        after = (v >> 10) & 0xF
        if after < health:
            named += 1
        print("health_in %2d seed %x -> health_out %2d (flags 0x%08x, hit bit %d)" % (health, seed, after, v, (v >> 9) & 1))
    print("%d of %d cases lost health; the reaction never raises it" % (named, len(cases)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
