# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for the goal kinds of sim::tick::goals (docs/systems/behaviour.md).

    python -I tools/goalcases.py spec  <out spec> <out sine.bin>    write the EmuMap spec (+ the sine table image)
    python -I tools/goalcases.py gold  <EmuMap output>              print the Rust golden tables (goals_gold.rs)

Run:  tools\\ghidra.ps1 -Proj 4 EmuMap.java <game dir> <spec>  > out.txt

Memory image (all fabricated):
  0x7C0024 g_game -> 0x21000000 game: +0x16D8 speed, +0x858 -> anim table 0x22000000, +0x948..+0x979 facing bytes
  anim table: entry a*0xC: +4 direction count, +8 -> 0x22100000 + a*0x100 (dir*0x10 + 4 = frame count)
  person 0x23000000 (vtable 0x24000000), its order 0x23100000 (goal list at +0x54), goals 0x23200000 + k*0x40
  (goal vtable 0x24100000), target person 0x23300000 (vtable 0x24200000), tile 0x25000000 (vtable 0x25100000)
  sine row: 0x8FCE7C -> 0x8FF19C (321 i32, n = 256 row of sim::trig, written from <sine.bin>)
Stubs: Map_tile_at 0x664D50 -> the tile; Sprite_anim_index 0x48A750 -> ANIM; unused thunks as virtual slots:
  0x40100F (0 args, ret 0), 0x40101E (1 arg), 0x40114A (2 args), 0x4011F9 (3 args).
"""
import math
import os
import struct
import sys

PI = 3.1415926536
ANIM = 3
S0, S1, S2, S3 = 0x40100F, 0x40101E, 0x40114A, 0x4011F9
GAME, ATAB, PERSON, ORDER, GOALS, TARGET, TILE = 0x21000000, 0x22000000, 0x23000000, 0x23100000, 0x23200000, 0x23300000, 0x25000000
PVT, GVT, TVT, TILEVT = 0x24000000, 0x24100000, 0x24200000, 0x25100000
FACING = [2, 1, 0, 3, 0, 7, 4, 5, 6, 6, 5, 4, 7, 4, 3, 0, 1, 2, 10, 9, 9, 8, 7, 7, 6, 6, 6, 5, 5, 4, 3, 3, 2, 2,
          2, 1, 1, 0, 15, 15, 14, 14, 14, 13, 13, 12, 11, 11, 10, 10]


def sine_row():
    def rnd(x):
        return int(x - 0.5) if x < 0 else int(x + 0.5)
    row = [0] * 321
    for i in range(320):
        row[i] = rnd(math.sin(i * PI / 128.0) * 65536.0)
    row[320] = rnd(math.tan(PI / 256.0) * 131072.0)
    return row


def w(out, addr, val, size):
    out.append("w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size))


def pos(out, addr, x, y, sx, sy):
    w(out, addr, x, 2)
    w(out, addr + 2, y, 2)
    w(out, addr + 4, sx, 1)
    w(out, addr + 5, sy, 1)


def base(out, sinfile, speed=1, dirs=16, frames=8):
    out.append("load 8ff19c %s" % sinfile)
    w(out, 0x8FCE7C, 0x8FF19C, 4)
    w(out, 0x7C0024, GAME, 4)
    w(out, GAME + 0x16D8, speed, 1)
    w(out, GAME + 0x858, ATAB, 4)
    for i, b in enumerate(FACING):
        w(out, GAME + 0x948 + i, b, 1)
    for a in range(16):
        w(out, ATAB + a * 0xC + 4, dirs, 1)
        w(out, ATAB + a * 0xC + 8, 0x22100000 + a * 0x100, 4)
        for d in range(16):
            w(out, 0x22100000 + a * 0x100 + d * 0x10 + 4, frames, 1)
    out.append("stub 664d50:8:%x" % TILE)
    out.append("stub 48a750:8:%x" % ANIM)
    for s, n in ((S0, 0), (S1, 4), (S2, 8), (S3, 12)):
        out.append("stub %x:%d:0" % (s, n))
    # person vtable: every slot a 0-arg stub, then the ones we know
    for k in range(0, 0x140, 4):
        w(out, PVT + k, S0, 4)
        w(out, TVT + k, S0, 4)
    w(out, PVT + 0x80, 0x5D7110, 4)       # Person_start_goal (real)
    w(out, PVT + 0x5C, S2, 4)
    w(out, TVT + 0x5C, S2, 4)
    w(out, TVT + 0xF8, S1, 4)
    w(out, TVT + 0x80, S0, 4)
    w(out, GVT, S1, 4)                    # goal destructor (arg 1)
    w(out, TILE, TILEVT, 4)
    for k in range(0, 0x100, 4):
        w(out, TILEVT + k, S0, 4)
    w(out, TILEVT + 0x30, S1, 4)
    w(out, TILEVT + 0x34, S1, 4)
    w(out, TILE + 0x28, 1, 1)
    w(out, TILE + 0x29, 5, 1)
    w(out, PERSON, PVT, 4)
    w(out, PERSON + 0x0A, 0x10, 1)
    w(out, PERSON + 0x54, ORDER, 4)
    w(out, TARGET, TVT, 4)
    w(out, TARGET + 0x0A, 0x10, 1)


def person(out, x, y, sx, sy, frame=0, action=2, body=0, dir_=0, counter=1, flags=0, oid=5):
    pos(out, PERSON + 4, x, y, sx, sy)
    w(out, PERSON + 0x0E, dir_, 1)
    w(out, PERSON + 0x0F, frame, 1)
    w(out, PERSON + 0x10, (dir_ + 8) & 0xF, 1)
    w(out, PERSON + 0x11, action, 1)
    w(out, PERSON + 0x40, oid, 4)
    w(out, PERSON + 0x44, counter, 1)
    w(out, PERSON + 0x58, body, 1)
    w(out, PERSON + 0x59, ANIM, 1)
    w(out, PERSON + 0x64, flags, 4)


def goals(out, recs):
    """recs: list of dicts offset -> (value, size); kind at +5."""
    prev = 0
    addrs = [GOALS + k * 0x40 for k in range(len(recs))]
    for k, r in enumerate(recs):
        a = addrs[k]
        w(out, a, GVT, 4)
        for off, (v, size) in r.items():
            w(out, a + off, v, size)
        w(out, a + 0x20, addrs[k + 1] if k + 1 < len(recs) else 0, 4)
        w(out, a + 0x24, prev, 4)
        prev = a
    w(out, ORDER + 0x54 + 4, len(recs), 2)
    w(out, ORDER + 0x54 + 8, addrs[0] if recs else 0, 4)
    w(out, ORDER + 0x54 + 0xC, addrs[-1] if recs else 0, 4)


def tail(out):
    out.append("read %x 112" % PERSON)
    out.append("read %x 40" % GOALS)
    out.append("read %x 40" % (GOALS + 0x40))
    out.append("read %x 16" % (ORDER + 0x54))
    out.append("end")


def math_cases(out, sinfile):
    tos = [(10, 10, 48, 48), (10, 9, 48, 48), (11, 10, 48, 48), (10, 11, 48, 48), (9, 10, 48, 48), (11, 9, 48, 48),
           (12, 9, 10, 70), (9, 12, 0, 95), (8, 7, 33, 5), (13, 11, 1, 2), (10, 10, 50, 47), (10, 10, 47, 90),
           (40, 12, 48, 48), (3, -20, 48, 48), (10, 30, 20, 48), (11, 11, 0, 0), (9, 9, 95, 95), (10, 10, 48, 0),
           (12, 10, 48, 60), (7, 8, 12, 80)]
    for k, t in enumerate(tos):
        out.append("case angle%d" % k)
        out.append("func 60a970")
        out.append("this 20000000")
        out.append("arg 20000010")
        base(out, sinfile)
        pos(out, 0x20000000, 10, 10, 48, 48)
        pos(out, 0x20000010, *t)
        out.append("end")
    for k, (a, n) in enumerate([(0, 4), (0x20, 4), (0x40, 4), (0x55, 4), (0x80, 4), (0x81, 4), (0xA0, 4), (0xC0, 4),
                                (0xE3, 4), (0xFF, 4), (0x13, 2), (0x9B, 2), (0x37, 7), (0xC9, 15)]):
        for f in ("60ac10", "60ac50"):
            out.append("case vec%d_%s" % (k, f))
            out.append("func %s" % f)
            out.append("arg %x" % a)
            out.append("arg %x" % n)
            base(out, sinfile)
            out.append("end")
    for dirs in (16, 8):
        for k, t in enumerate(tos):
            out.append("case face%d_%d" % (dirs, k))
            out.append("func 5d7fa0")
            out.append("this %x" % PERSON)
            out.append("arg 20000010")
            base(out, sinfile, dirs=dirs)
            person(out, 10, 10, 48, 48)
            pos(out, 0x20000010, *t)
            out.append("read %x 4" % (PERSON + 0xE))
            out.append("end")


GOAL_CASES = []  # (name, seed, speed, person kwargs, goal recs, target pos or None)


def goal_case(name, seed, speed, pk, recs, tpos=None, dirs=16, frames=8, tclass=0x10, tgoal=None):
    GOAL_CASES.append((name, seed, speed, pk, recs, tpos, dirs, frames, tclass, tgoal))


def define_goal_cases():
    T = TARGET
    # kind 11 move to target: new leg, arrival, moving, overshoot
    goal_case("move_leg", 0x1234, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (11, 1), 8: (T, 4), 0xE: (0, 1)}], (12, 11, 20, 40))
    goal_case("move_leg_run", 0x99, 2, dict(x=10, y=10, sx=48, sy=48), [{5: (11, 1), 8: (T, 4), 0xE: (1, 1)}], (10, 10, 60, 70))
    goal_case("move_arrive", 0x77, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (11, 1), 8: (T, 4)}, {5: (1, 1), 8: (5, 2)}], (10, 10, 49, 47))
    goal_case("move_step", 0x55, 3, dict(x=10, y=10, sx=90, sy=48, frame=6), [{5: (11, 1), 8: (T, 4), 0xC: (3, 1), 0xD: (0xFE, 1), 0xF: (5, 1)}], (12, 9, 0, 0))
    # kind 12 watch: frame 0 (look choice), counting, end
    for k, seed in enumerate((1, 2, 3, 0x4321)):
        goal_case("watch%d" % k, seed, 1 + k % 3, dict(x=10, y=10, sx=48, sy=48, oid=4 + k), [{5: (12, 1), 8: (20, 2), 0xC: (T, 4)}], (11, 12, 48, 48))
    goal_case("watch_end", 5, 1, dict(x=10, y=10, sx=48, sy=48, frame=3), [{5: (12, 1), 8: (0, 2), 0xC: (T, 4)}, {5: (1, 1), 8: (7, 2)}], (11, 12, 48, 48))
    # kind 5 flee on an open street (tile stub: street kind 5)
    goal_case("flee_run", 6, 2, dict(x=10, y=10, sx=48, sy=48, frame=7), [{5: (5, 1), 8: (T, 4), 0xE: (1, 1)}], (9, 9, 30, 30))
    goal_case("flee_far", 6, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (5, 1), 8: (T, 4), 0xE: (1, 1)}, {5: (1, 1), 8: (3, 2)}], (21, 10, 48, 48))
    goal_case("flee_over", 6, 1, dict(x=10, y=10, sx=48, sy=48, flags=0x20001), [{5: (5, 1), 8: (T, 4), 0xE: (0, 1)}, {5: (1, 1), 8: (3, 2)}], (9, 10, 48, 48))
    # kind 14 act: starts (via the end of a preceding watch goal) and ticks of each sub-kind
    for sub in range(8):
        goal_case("act_start%d" % sub, 0x100 + sub, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (12, 1), 8: (0, 2), 0xC: (T, 4)}, {5: (14, 1), 8: (sub, 1)}], (11, 12, 48, 48))
    goal_case("act3_stand", 0x31, 1, dict(x=10, y=12, sx=48, sy=48, action=2), [{5: (14, 1), 8: (3, 1), 9: (5, 1), 0xA: (2, 1)}])
    goal_case("act3_mid", 0x32, 1, dict(x=12, y=12, sx=48, sy=48, action=2), [{5: (14, 1), 8: (3, 1), 9: (5, 1), 0xA: (2, 1)}])
    goal_case("act3_end", 0x33, 2, dict(x=12, y=12, sx=48, sy=48, action=10, frame=7), [{5: (14, 1), 8: (3, 1), 9: (5, 1), 0xA: (2, 1)}])
    goal_case("act3_last", 0x34, 2, dict(x=12, y=12, sx=48, sy=48, action=10, frame=7, flags=0x40000), [{5: (14, 1), 8: (3, 1), 9: (5, 1), 0xA: (0, 1)}, {5: (1, 1), 8: (3, 2)}])
    goal_case("act6_wait", 0x61, 1, dict(x=12, y=12, sx=48, sy=48, action=4, frame=2), [{5: (14, 1), 8: (6, 1), 9: (5, 1), 0xA: (2, 1)}])
    goal_case("act6_rep", 0x62, 1, dict(x=12, y=12, sx=48, sy=48, action=4, frame=7), [{5: (14, 1), 8: (6, 1), 9: (1, 1), 0xA: (2, 1)}])
    goal_case("act7_look", 0x71, 1, dict(x=12, y=12, sx=48, sy=48, action=5), [{5: (14, 1), 8: (7, 1), 9: (5, 1), 0xA: (2, 1)}])
    goal_case("act7_edge", 0x72, 1, dict(x=15, y=14, sx=48, sy=48, action=5), [{5: (14, 1), 8: (7, 1), 9: (5, 1), 0xA: (2, 1)}])
    for k, seed in enumerate((0x73, 0x74, 0x75)):
        goal_case("act7_pick%d" % k, seed, 1, dict(x=12, y=12, sx=48, sy=48, action=2, frame=7), [{5: (14, 1), 8: (7, 1), 9: (1, 1), 0xA: (2, 1)}])
        goal_case("act7_29_%d" % k, seed, 1, dict(x=12, y=12, sx=48, sy=48, action=0x29, frame=7), [{5: (14, 1), 8: (7, 1), 9: (1, 1), 0xA: (2, 1)}])
    goal_case("act7_2b", 0x76, 1, dict(x=12, y=12, sx=48, sy=48, action=0x2B, frame=7), [{5: (14, 1), 8: (7, 1), 9: (1, 1), 0xA: (2, 1)}])
    goal_case("act0", 0x81, 2, dict(x=12, y=12, sx=48, sy=48, action=0x1C, frame=7), [{5: (14, 1), 8: (0, 1), 9: (3, 1)}])
    goal_case("act2_wait", 0x82, 2, dict(x=12, y=12, sx=48, sy=48, action=0x22, frame=1), [{5: (14, 1), 8: (2, 1), 9: (2, 1)}])
    goal_case("act4", 0x83, 1, dict(x=12, y=12, sx=48, sy=48, action=0x25, frame=7), [{5: (14, 1), 8: (4, 1), 9: (4, 1)}])
    goal_case("act5", 0x84, 1, dict(x=12, y=12, sx=48, sy=48, action=5, frame=7), [{5: (14, 1), 8: (5, 1), 9: (1, 1)}, {5: (1, 1), 8: (3, 2)}])
    # kind 13 close combat: run to a civilian opponent who fights back, meet, timers
    tg = {5: (13, 1), 8: (PERSON, 4), 0xC: (3, 1), 0x10: (0x3C00, 4)}
    goal_case("melee_run", 0x91, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (13, 1), 8: (T, 4), 0xC: (7, 1), 0x10: (0x3C00, 4)}], (11, 10, 48, 48), tgoal=tg)
    goal_case("melee_meet", 0x92, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (13, 1), 8: (T, 4), 0xC: (7, 1), 0x10: (0x3C00, 4)}], (10, 10, 55, 50), tgoal=tg)
    goal_case("melee_meet_hood", 0x93, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (13, 1), 8: (T, 4), 0xC: (7, 1), 0x10: (0x3C00, 4)}], (10, 10, 55, 50), tgoal=tg, tclass=0x1D)
    goal_case("melee_wind", 0x94, 2, dict(x=10, y=10, sx=48, sy=48, frame=6), [{5: (13, 1), 8: (T, 4), 0xC: (1, 1), 0xE: (5, 1), 0x10: (0x3C00, 4)}], (10, 10, 55, 50), tgoal=tg)
    goal_case("melee_blow", 0x95, 2, dict(x=10, y=10, sx=48, sy=48, frame=6), [{5: (13, 1), 8: (T, 4), 0xC: (1, 1), 0xE: (2, 1), 0x10: (0x3D00, 4)}], (10, 10, 55, 50), tgoal=tg)
    goal_case("melee_lost", 0x96, 1, dict(x=10, y=10, sx=48, sy=48), [{5: (13, 1), 8: (T, 4), 0xC: (2, 1), 0x10: (0x3C00, 4)}], (10, 10, 55, 50), tgoal={5: (1, 1)})


def goal_spec(out, sinfile):
    for (name, seed, speed, pk, recs, tpos, dirs, frames, tclass, tgoal) in GOAL_CASES:
        out.append("case %s" % name)
        out.append("func 5d2740")
        out.append("this %x" % PERSON)
        out.append("seed %x" % seed)
        base(out, sinfile, speed=speed, dirs=dirs, frames=frames)
        person(out, **pk)
        goals(out, recs)
        if tpos:
            pos(out, TARGET + 4, *tpos)
            w(out, TARGET + 0x0A, tclass, 1)
            w(out, TARGET + 0x0E, 3, 1)
        if tgoal:
            w(out, TARGET + 0x54, 0x23400000, 4)
            a = 0x23500000
            w(out, a, GVT, 4)
            for off, (v, size) in tgoal.items():
                w(out, a + off, v, size)
            w(out, 0x23400000 + 0x54 + 4, 1, 2)
            w(out, 0x23400000 + 0x54 + 8, a, 4)
            w(out, 0x23400000 + 0x54 + 0xC, a, 4)
            out.append("read %x 40" % a)
        tail(out)


def gold(path):
    """Parse EmuMap output into Rust tables."""
    cases = {}
    cur = None
    for line in open(path, encoding="utf-8-sig", errors="replace"):
        line = line.strip()
        if line.startswith("case "):
            cur = {"name": line[5:], "rand": [], "reads": []}
            cases[cur["name"]] = cur
        elif cur is None:
            continue
        elif line.startswith("rand#"):
            cur["rand"].append(int(line.split("value=")[1]))
        elif line.startswith("returned"):
            cur["ok"] = "true" in line
            cur["eax"] = int(line.split("EAX=")[1].split()[0], 16)
        elif line.startswith("read "):
            cur["reads"].append([int(x) for x in line.split("=")[1].split()])
    return cases


def emit(cases):
    tos = {}
    o = []
    o.append("// Generated by tools/goalcases.py gold (EmuMap on the original); do not edit.")
    angles = [c for n, c in cases.items() if n.startswith("angle")]
    o.append("const GOLD_ANGLES: [(Pos, u32); %d] = [" % len(angles))
    # positions are re-derived from the spec order
    TOS = [(10, 10, 48, 48), (10, 9, 48, 48), (11, 10, 48, 48), (10, 11, 48, 48), (9, 10, 48, 48), (11, 9, 48, 48),
           (12, 9, 10, 70), (9, 12, 0, 95), (8, 7, 33, 5), (13, 11, 1, 2), (10, 10, 50, 47), (10, 10, 47, 90),
           (40, 12, 48, 48), (3, -20, 48, 48), (10, 30, 20, 48), (11, 11, 0, 0), (9, 9, 95, 95), (10, 10, 48, 0),
           (12, 10, 48, 60), (7, 8, 12, 80)]
    for k, t in enumerate(TOS):
        c = cases["angle%d" % k]
        o.append("    (Pos { x: %d, y: %d, sx: %d, sy: %d }, %d)," % (t + (c["eax"],)))
    o.append("];")
    VECS = [(0, 4), (0x20, 4), (0x40, 4), (0x55, 4), (0x80, 4), (0x81, 4), (0xA0, 4), (0xC0, 4), (0xE3, 4), (0xFF, 4),
            (0x13, 2), (0x9B, 2), (0x37, 7), (0xC9, 15)]
    o.append("const GOLD_VECS: [(u8, i32, i32, i32); %d] = [" % len(VECS))
    for k, (a, n) in enumerate(VECS):
        x = cases["vec%d_60ac10" % k]["eax"]
        y = cases["vec%d_60ac50" % k]["eax"]
        x = x - (1 << 32) if x >= 1 << 31 else x
        y = y - (1 << 32) if y >= 1 << 31 else y
        o.append("    (0x%02X, %d, %d, %d)," % (a, n, x, y))
    o.append("];")
    o.append("const GOLD_FACE: [(u8, Pos, u8, u8); %d] = [" % (2 * len(TOS)))
    for dirs in (16, 8):
        for k, t in enumerate(TOS):
            r = cases["face%d_%d" % (dirs, k)]["reads"][0]
            o.append("    (%d, Pos { x: %d, y: %d, sx: %d, sy: %d }, %d, %d)," % ((dirs,) + t + (r[0], r[2])))
    o.append("];")
    # goal cases: inputs from GOAL_CASES, outputs from the emulator
    define_goal_cases()
    o.append("const GOLD_GOALS: &[GoldGoal] = &[")

    def recs_rs(recs):
        return "&[" + ", ".join("&[" + ", ".join("(0x%X, 0x%X, %d)" % (off, v, sz) for off, (v, sz) in sorted(r.items())) + "]"
                                for r in recs) + "]"

    def arr(v):
        return str(v).replace(" ", "")

    for (name, seed, speed, pk, recs, tpos, dirs, frames, tclass, tgoal) in GOAL_CASES:
        c = cases[name]
        rd = c["reads"]
        tg = None
        if len(rd) == 5:
            tg, rd = rd[0], rd[1:]
        d = dict(frame=0, action=2, body=0, dir_=0, counter=1, flags=0, oid=5)
        d.update(pk)
        o.append("    GoldGoal {")
        o.append("        name: \"%s\", seed: 0x%X, speed: %d, dirs: %d, frames: %d," % (name, seed, speed, dirs, frames))
        o.append("        person: (%d, %d, %d, %d, %d, 0x%X, %d, %d, %d, 0x%X, %d)," % (
            d["x"], d["y"], d["sx"], d["sy"], d["frame"], d["action"], d["body"], d["dir_"], d["counter"], d["flags"], d["oid"]))
        o.append("        goals: %s," % recs_rs(recs))
        o.append("        target: %s," % ("None" if tpos is None else "Some(((%d, %d, %d, %d), 0x%X))" % (tpos + (tclass,))))
        o.append("        tgoal: %s," % ("None" if tgoal is None else "Some(%s)" % recs_rs([tgoal])[2:-1]))
        o.append("        draws: &%s," % arr(c["rand"]))
        o.append("        out_person: %s," % arr(rd[0]))
        o.append("        out_goals: [%s, %s]," % (arr(rd[1]), arr(rd[2])))
        o.append("        out_list: %s," % arr(rd[3]))
        o.append("        out_tgoal: %s," % ("None" if tg is None else "Some(%s)" % arr(tg)))
        o.append("    },")
    o.append("];")
    return "\n".join(o)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        spec, sinfile = sys.argv[2], sys.argv[3]
        with open(sinfile, "wb") as f:
            f.write(struct.pack("<321i", *sine_row()))
        out = []
        math_cases(out, sinfile)
        define_goal_cases()
        goal_spec(out, sinfile)
        open(spec, "w").write("\n".join(out) + "\n")
    else:
        print(emit(gold(sys.argv[2])))
