# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the run-9 "run9_tick2" tick ports (docs/systems/tick_stubs.md "Run 9 helper run9_tick2"):
slot +0x138 of the hoods (crates/sim/src/tick/pace.rs) and Actor_drop_dead_links 0x5A3F10
(crates/sim/src/tick/actor_message.rs). Two steps (ghidra.ps1 is run directly from PowerShell):

    python -I tools/tick2cases.py spec > %TEMP%/tick2_spec.txt
    tools\\ghidra.ps1 -Proj 15 EmuCases.java re\\original %TEMP%\\tick2_spec.txt > %TEMP%\\tick2_out.txt
    python -I tools/tick2cases.py parse %TEMP%/tick2_out.txt > crates/sim/tests/pace_golden.txt

Families (golden lines "family name key=value ... | key=value ..."):
- hood:    Hood_keep_pace 0x6F8050 (this = 0x1D hood, boss = +0xBC)
- wait:    Gangster_pace 0x4DA9D0, +0x84 bit 7 clear (squad of up to 3 hoods, +0x114)
- escort:  Gangster_pace 0x4DA9D0, arrested, escort +0xA4 alive (squad of 2)
- release: Gangster_pace 0x4DA9D0, arrested, escort gone / dead: 0x6E1350 runs for real on a fake gang
- drop:    Actor_drop_dead_links 0x5A3F10 (real actor vtable 0x780118: slot +0x44 Actor_can_see_near runs)

Layout: me 0x20000000 (fake vtable 0x20100000: +0x80 -> stub 0x401005, +0xC8 -> stub 0x401014), squad hoods
0x20001000 + 0x400 k (fake vtable 0x20101000: +0x80 -> stub 0x40100F, +0x94 -> stub 0x401019 for the drop
family), boss / escort 0x20009000, orders 0x20200000 + 0x100 k (goal list at +0x54, head at +0x5C), goals
0x20210000 + 0x40 k, tail lists 0x20220000 + 0x40 k, list nodes 0x20300000 + 0x10 k, gang 0x20400000, tiles
0x20410000 + 0x100 k. Stubbed: Sprite_anim_index 0x48A750 (returns 0x77), Pos_on_pavement 0x606450 (pav),
GoalList_push_stop 0x565C30, OrderList_clear 0x569230, GoalList_clear 0x5631B0 (all logged).
"""
import re
import sys

ME, VT, VTM, BOSS = 0x20000000, 0x20100000, 0x20101000, 0x20009000
ORD, GOAL, TAIL, NODE, GANG, TILE = 0x20200000, 0x20210000, 0x20220000, 0x20300000, 0x20400000, 0x20410000
ST_80, ST_C8, ST_M80, ST_94 = 0x401005, 0x401014, 0x40100F, 0x401019
PUSH, OCLR, GCLR = 0x565C30, 0x569230, 0x5631B0


def mem(addr, i):
    return addr + 0x400 * i


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


class Alloc:
    def __init__(self):
        self.o = self.g = self.t = self.n = 0

    def order(self):
        self.o += 1
        return ORD + 0x100 * (self.o - 1)

    def goal(self):
        self.g += 1
        return GOAL + 0x40 * (self.g - 1)

    def tail(self):
        self.t += 1
        return TAIL + 0x40 * (self.t - 1)

    def node(self):
        self.n += 1
        return NODE + 0x10 * (self.n - 1)


def person(a, obj, pos, life=0, action=0, f84=0, vt=None):
    x, y, sx, sy = pos
    out = [w(obj + 4, x, 2), w(obj + 6, y, 2), w(obj + 8, sx, 1), w(obj + 9, sy, 1), w(obj + 0x11, action, 1),
           w(obj + 0x24, life << 27, 4), w(obj + 0x58, 3, 1), w(obj + 0x59, 0x55, 1), w(obj + 0x84, f84, 4)]
    if vt is not None:
        out.append(w(obj, vt, 4))
    return out


def with_goal(a, obj, goal):
    """goal: None = no order; "empty" = an order without goals; (kind, dx, dy, run) or (6, (kind, dx, dy, run))."""
    if goal is None:
        return []
    o = a.order()
    out = [w(obj + 0x54, o, 4)]
    if goal == "empty":
        return out
    g = a.goal()
    out.append(w(o + 0x5C, g, 4))
    if goal[0] == 6:
        lst, g2 = a.tail(), a.goal()
        kind, dx, dy, run = goal[1]
        return out + [w(g + 5, 6, 1), w(g + 0xC, lst, 4), w(lst + 8, g2, 4), w(g2 + 5, kind, 1), w(g2 + 8, dx, 1),
                      w(g2 + 9, dy, 1), w(g2 + 0x10, run, 1)]
    kind, dx, dy, run = goal
    return out + [w(g + 5, kind, 1), w(g + 8, dx, 1), w(g + 9, dy, 1), w(g + 0x10, run, 1)]


def squad_list(a, members):
    out, prev = [], None
    for k, _ in enumerate(members):
        n = a.node()
        out += [w(n, mem(0x20001000, k), 4)]
        if prev is None:
            out.append(w(ME + 0x114, n, 4))
        else:
            out.append(w(prev + 4, n, 4))
        prev = n
    return out


COMMON = ["stub 48a750:8:77", "hit %x" % PUSH, "stub %x:8:0" % PUSH, "hit %x" % ST_80, "stub %x:0:0" % ST_80,
          "hit %x" % ST_M80, "stub %x:0:0" % ST_M80, "hit %x" % ST_C8, "stub %x:0:0" % ST_C8,
          w(VT + 0x80, ST_80, 4), w(VT + 0xC8, ST_C8, 4), w(VTM + 0x80, ST_M80, 4)]

P = (10, 10, 0x30, 0x30)

# ---------------------------------------------------------------------------------------------------------------
# hood: name, action, life, has boss, me, mine goal, boss pos, boss goal, pav
HOOD = [
    ("h_lead_run", 0, 0, 1, P, (2, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_lead_edge", 0, 0, 1, P, (2, 1, 0, 0), (10, 10, 0x70, 0x30), (2, 1, 0, 0), 1),
    ("h_lead_edge1", 0, 0, 1, P, (2, 1, 0, 0), (10, 10, 0x71, 0x30), (2, 1, 0, 0), 1),
    ("h_behind_stop", 0, 0, 1, (11, 10, 0x30, 0x30), (2, 1, 0, 0), P, (2, 1, 0, 0), 1),
    ("h_behind_nopav", 0, 0, 1, (11, 10, 0x30, 0x30), (2, 1, 0, 0), P, (2, 1, 0, 0), 0),
    ("h_run_close", 1, 0, 1, P, (2, 0, -1, 0), (10, 10, 0x30, 0x11), (2, 0, -1, 0), 1),
    ("h_run_behind", 1, 0, 1, (10, 9, 0x30, 0x30), (2, 0, 1, 0), (10, 9, 0x30, 0x0F), (2, 0, 1, 0), 1),
    ("h_stand_lead", 2, 0, 1, P, (2, -1, 0, 0), (10, 10, 0x05, 0x30), (2, -1, 0, 0), 1),
    ("h_stand_close", 2, 0, 1, P, (2, -1, 0, 0), (10, 10, 0x06, 0x30), (2, -1, 0, 0), 1),
    ("h_diag", 1, 0, 1, P, (2, 1, 1, 0), (12, 12, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_boss_runs", 1, 0, 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), (2, 1, 0, 1), 1),
    ("h_boss_noorder", 1, 0, 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), None, 1),
    ("h_boss_empty", 1, 0, 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), "empty", 1),
    ("h_boss_stop", 1, 0, 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), (1, 0, 0, 0), 1),
    ("h_boss_tail", 0, 0, 1, P, (2, 1, 0, 0), (11, 10, 0x30, 0x30), (6, (2, 1, 0, 0)), 1),
    ("h_running_lead", 0, 0, 1, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), (2, 0, 1, 1), 1),
    ("h_running_behind", 1, 0, 1, (10, 11, 0x30, 0x30), (2, 0, 1, 1), P, (2, 0, 1, 0), 1),
    ("h_running_noorder", 0, 0, 1, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), None, 1),
    ("h_tail_lead", 0, 0, 1, P, (6, (2, 1, 0, 0)), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_not_walking", 0, 0, 1, P, (1, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_no_boss", 0, 0, 0, P, (2, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_dead", 0, 1, 1, P, (2, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_no_order", 0, 0, 1, P, None, (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("h_stand_far_behind", 2, 0, 1, (11, 10, 0x30, 0x30), (2, 1, 0, 0), P, (2, 1, 0, 0), 1),
]


def gstr(g):
    if g is None:
        return "none"
    if g == "empty":
        return "empty"
    if g[0] == 6:
        return "6:" + ",".join(str(v) for v in g[1])
    return ",".join(str(v) for v in g)


def pstr(p):
    return ",".join(str(v) for v in p)


def hood_spec():
    out = []
    for name, action, life, has_boss, me, mine, boss, bgoal, pav in HOOD:
        a = Alloc()
        out += ["case " + name, "func 6f8050", "this %x" % ME] + COMMON
        out += person(a, ME, me, life, action, vt=VT) + with_goal(a, ME, mine)
        if has_boss:
            out += [w(ME + 0xBC, BOSS, 4)] + person(a, BOSS, boss) + with_goal(a, BOSS, bgoal)
        out += ["stub 606450:0:%x" % pav, "read %x 1" % (ME + 0x11), "read %x 1" % (ME + 0x59), "end"]
    return out


def hood_line(r, case):
    name, action, life, has_boss, me, mine, boss, bgoal, pav = case
    rd = r["read"]
    return "hood %s action=%d life=%d boss=%d me=%s mine=%s bpos=%s bgoal=%s pav=%d | action=%d anim=%d push=%d start=%d" % (
        name, action, life, has_boss, pstr(me), gstr(mine), pstr(boss), gstr(bgoal), pav, rd[ME + 0x11][0],
        rd[ME + 0x59][0], r["hits"].count(PUSH), r["hits"].count(ST_80))


# ---------------------------------------------------------------------------------------------------------------
# wait: name, me pos, my goal, members [(pos, goal)], pav
WAIT = [
    ("w_behind_x", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x2F), (2, 1, 0, 0))], 1),
    ("w_behind_x_edge", P, (2, 1, 0, 0), [((9, 10, 0x30 - 4, 0x30), (2, 1, 0, 0))], 1),
    ("w_behind_x_edge1", P, (2, 1, 0, 0), [((9, 10, 0x30 - 5, 0x30), (2, 1, 0, 0))], 1),
    ("w_ahead_x", P, (2, 1, 0, 0), [((12, 10, 0x30, 0x30), (2, 1, 0, 0))], 1),
    ("w_behind_nopav", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x30), (2, 1, 0, 0))], 0),
    ("w_behind_y", P, (2, 0, 1, 0), [((10, 8, 0x30, 0x30), (2, 0, 1, 1))], 1),
    ("w_behind_y_neg", P, (2, 0, -1, 0), [((10, 12, 0x30, 0x30), (2, 0, -1, 0))], 1),
    ("w_dx_neg_dy", P, (2, 1, 1, 0), [((8, 13, 0x30, 0x30), (2, 1, 1, 0))], 1),
    ("w_dx_vs_dy", P, (2, 1, 1, 0), [((8, 9, 0x30, 0x30), (2, 1, 1, 0))], 1),
    ("w_dxneg_dyneg", P, (2, -1, -1, 0), [((12, 9, 0x30, 0x30), (2, -1, -1, 0))], 1),
    ("w_member_runs2", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x30), (2, 1, 0, 2))], 1),
    ("w_member_stop", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x30), (1, 0, 0, 0))], 1),
    ("w_member_noorder", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x30), None)], 1),
    ("w_member_tail", P, (2, 1, 0, 0), [((8, 10, 0x30, 0x30), (6, (2, 1, 0, 0)))], 1),
    ("w_my_tail", P, (6, (2, 1, 0, 0)), [((8, 10, 0x30, 0x30), (2, 1, 0, 0))], 1),
    ("w_not_walking", P, (1, 0, 0, 0), [((8, 10, 0x30, 0x30), (2, 1, 0, 0))], 1),
    ("w_no_order", P, None, [((8, 10, 0x30, 0x30), (2, 1, 0, 0))], 1),
    ("w_second", P, (2, 1, 0, 0), [((11, 10, 0x30, 0x30), (2, 1, 0, 0)), ((8, 10, 0x30, 0x30), (2, 1, 0, 0)),
                                   ((7, 10, 0x30, 0x30), (2, 1, 0, 0))], 1),
    ("w_none", P, (2, 1, 0, 0), [], 1),
]


def wait_spec():
    out = []
    for name, me, mine, members, pav in WAIT:
        a = Alloc()
        out += ["case " + name, "func 4da9d0", "this %x" % ME] + COMMON
        out += person(a, ME, me, vt=VT) + with_goal(a, ME, mine) + squad_list(a, members)
        for k, (pos, g) in enumerate(members):
            out += person(a, mem(0x20001000, k), pos, vt=VTM) + with_goal(a, mem(0x20001000, k), g)
        out += ["stub 606450:0:%x" % pav, "read %x 1" % (ME + 0x11), "end"]
    return out


def wait_line(r, case):
    name, me, mine, members, pav = case
    ms = ";".join(pstr(p) + "/" + gstr(g) for p, g in members) or "-"
    return "wait %s me=%s mine=%s members=%s pav=%d | push=%d start=%d mstart=%d" % (
        name, pstr(me), gstr(mine), ms, pav, r["hits"].count(PUSH), r["hits"].count(ST_80), r["hits"].count(ST_M80))


# ---------------------------------------------------------------------------------------------------------------
# escort: name, action, me pos, my goal, escort pos, escort goal, pav, member actions
ESCORT = [
    ("e_lead_run", 0, P, (2, 1, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("e_behind_stop", 0, (11, 10, 0x30, 0x30), (2, 1, 0, 0), P, (2, 1, 0, 0), 1),
    ("e_behind_nopav", 0, (11, 10, 0x30, 0x30), (2, 1, 0, 0), P, (2, 1, 0, 0), 0),
    ("e_run_close", 1, P, (2, 0, -1, 0), (10, 10, 0x30, 0x11), (2, 0, -1, 0), 1),
    ("e_run_behind_stop", 1, (10, 9, 0x30, 0x30), (2, 0, 1, 0), (10, 9, 0x30, 0x0F), (2, 0, 1, 0), 1),
    ("e_stand_lead", 2, P, (2, -1, 0, 0), (10, 10, 0x05, 0x30), (2, -1, 0, 0), 1),
    ("e_diag", 1, P, (2, 1, 1, 0), (12, 12, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("e_esc_runs", 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), (2, 1, 0, 1), 1),
    ("e_esc_noorder", 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), None, 1),
    ("e_esc_empty", 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), "empty", 1),
    ("e_esc_tail", 1, P, (2, 1, 0, 0), (12, 10, 0x30, 0x30), (6, (2, 1, 0, 0)), 1),
    ("e_running_noorder", 0, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), None, 1),
    ("e_running_empty", 0, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), "empty", 1),
    ("e_running_lead", 0, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), (2, 0, 1, 1), 1),
    ("e_running_behind", 1, (10, 11, 0x30, 0x30), (2, 0, 1, 1), P, (2, 0, 1, 0), 1),
    ("e_running_tail", 1, P, (2, 0, 1, 1), (10, 11, 0x30, 0x30), (6, (2, 0, 1, 0)), 1),
    ("e_my_tail", 0, P, (6, (2, 1, 0, 0)), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("e_not_walking", 0, P, (1, 0, 0, 0), (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
    ("e_no_order", 0, P, None, (11, 10, 0x30, 0x30), (2, 1, 0, 0), 1),
]
MEMBERS = [((9, 10, 0x30, 0x30), 2), ((9, 11, 0x30, 0x30), 0)]


def escort_spec():
    out = []
    for name, action, me, mine, esc, egoal, pav in ESCORT:
        a = Alloc()
        out += ["case " + name, "func 4da9d0", "this %x" % ME] + COMMON
        out += person(a, ME, me, action=action, f84=0x80, vt=VT) + with_goal(a, ME, mine) + squad_list(a, MEMBERS)
        out += [w(ME + 0xA4, BOSS, 4)] + person(a, BOSS, esc) + with_goal(a, BOSS, egoal)
        for k, (pos, act) in enumerate(MEMBERS):
            out += person(a, mem(0x20001000, k), pos, action=act, vt=VTM) + with_goal(a, mem(0x20001000, k), "empty")
        out += ["stub 606450:0:%x" % pav, "read %x 1" % (ME + 0x11), "read %x 1" % (ME + 0x59)]
        out += ["read %x 1" % (mem(0x20001000, k) + 0x11) for k in range(len(MEMBERS))] + ["end"]
    return out


def escort_line(r, case):
    name, action, me, mine, esc, egoal, pav = case
    rd = r["read"]
    ma = ",".join(str(rd[mem(0x20001000, k) + 0x11][0]) for k in range(len(MEMBERS)))
    return "escort %s action=%d me=%s mine=%s epos=%s egoal=%s pav=%d macts=%s | action=%d anim=%d macts=%s push=%d start=%d mstart=%d" % (
        name, action, pstr(me), gstr(mine), pstr(esc), gstr(egoal), pav, ",".join(str(m[1]) for m in MEMBERS),
        rd[ME + 0x11][0], rd[ME + 0x59][0], ma, r["hits"].count(PUSH), r["hits"].count(ST_80), r["hits"].count(ST_M80))


# ---------------------------------------------------------------------------------------------------------------
# release: name, escort state (None = no escort, else life), me pos, hq (x, y, sx, sy), tiles [(x, y, type)]
RELEASE = [
    ("r_gone_hq", None, P, (20, 20, 0x10, 0x20), []),
    ("r_dead_hq", 1, P, (20, 20, 0x10, 0x20), []),
    ("r_replaced", 3, P, (20, 20, 0x10, 0x20), [(12, 12, 10)]),
    ("r_tile_nearer", None, P, (20, 20, 0x10, 0x20), [(12, 12, 10)]),
    ("r_tile_wrong_type", None, P, (20, 20, 0x10, 0x20), [(12, 12, 9)]),
    ("r_tile_farther", None, P, (11, 10, 0x30, 0x30), [(15, 15, 10)]),
    ("r_two_tiles", None, P, (30, 30, 0x30, 0x30), [(16, 10, 10), (13, 10, 10), (7, 10, 10)]),
    ("r_tie_hq", None, P, (13, 10, 0x30, 0x30), [(7, 10, 10)]),
]


def release_spec():
    out = []
    for name, esc, me, hq, tiles in RELEASE:
        a = Alloc()
        out += ["case " + name, "func 4da9d0", "this %x" % ME] + COMMON
        out += ["hit %x" % OCLR, "stub %x:0:0" % OCLR, "hit %x" % GCLR, "stub %x:0:0" % GCLR]
        out += person(a, ME, me, f84=0x83, vt=VT) + with_goal(a, ME, (2, 1, 0, 0)) + squad_list(a, MEMBERS)
        out += [w(ME + 0x74, GANG, 4)]
        if esc is not None:
            out += [w(ME + 0xA4, BOSS, 4)] + person(a, BOSS, P, life=esc)
        for k, (pos, act) in enumerate(MEMBERS):
            out += person(a, mem(0x20001000, k), pos, action=act, f84=0x83, vt=VTM)
        x, y, sx, sy = hq
        out += [w(GANG + 0x2D0, x, 2), w(GANG + 0x2D2, y, 2), w(GANG + 0x2D4, sx, 1), w(GANG + 0x2D5, sy, 1)]
        prev = None
        for k, (tx, ty, typ) in enumerate(tiles):
            t, n = TILE + 0x100 * k, a.node()
            out += [w(t + 4, tx, 1), w(t + 5, ty, 1), w(t + 0x54, typ, 1), w(n, t, 4)]
            out.append(w(GANG + 0x1FC, n, 4) if prev is None else w(prev + 4, n, 4))
            prev = n
        out += ["stub 606450:0:1", "read %x 1" % (ORD + 0x10), "read %x 6" % (ORD + 0x14), "read %x 4" % (ME + 0x84),
                "read %x 4" % (ME + 0xA4)]
        out += ["read %x 4" % (mem(0x20001000, k) + 0x84) for k in range(len(MEMBERS))] + ["end"]
    return out


def release_line(r, case):
    name, esc, me, hq, tiles = case
    rd = r["read"]
    p14 = rd[ORD + 0x14]
    x, y = int.from_bytes(p14[0:2], "little", signed=True), int.from_bytes(p14[2:4], "little", signed=True)
    u32 = lambda a: int.from_bytes(rd[a], "little")
    ts = ";".join("%d,%d,%d" % t for t in tiles) or "-"
    return "release %s esc=%s me=%s hq=%s tiles=%s | type=%d pos=%d,%d,%d,%d f84=%x a4=%x mf84=%s oclr=%d gclr=%d c8=%d start=%d" % (
        name, "none" if esc is None else esc, pstr(me), pstr(hq), ts, rd[ORD + 0x10][0], x, y, p14[4], p14[5],
        u32(ME + 0x84), u32(ME + 0xA4), ",".join("%x" % u32(mem(0x20001000, k) + 0x84) for k in range(len(MEMBERS))),
        r["hits"].count(OCLR), r["hits"].count(GCLR), r["hits"].count(ST_C8), r["hits"].count(ST_80))


# ---------------------------------------------------------------------------------------------------------------
# drop: name, actor pos, tag byte, slots [(pos x, y, life) or None], count
DROP = [
    ("d_keep_all", (10, 10), 0x1B, [(11, 11, 0), (7, 13, 0), (13, 7, 0)], 3),
    ("d_far0", (10, 10), 0x1B, [(14, 10, 0), (7, 13, 0), (13, 7, 0)], 3),
    ("d_dead1", (10, 10), 0x39, [(11, 11, 0), (10, 10, 1), (13, 7, 0)], 3),
    ("d_last", (10, 10), 0x2D, [(11, 11, 0), (10, 10, 0), (10, 6, 0)], 3),
    ("d_skip", (10, 10), 0x24, [(20, 10, 0), (30, 10, 0), (10, 10, 0)], 3),
    ("d_null", (10, 10), 0x07, [None, (10, 10, 0)], 2),
    ("d_all_far", (10, 10), 0x3F, [(20, 10, 0), (30, 10, 0), (40, 10, 0)], 3),
    ("d_one", (10, 10), 0x02, [(10, 13, 0)], 1),
    ("d_one_edge", (10, 10), 0x03, [(10, 14, 2)], 1),
    ("d_top_tag", (10, 10), 0xE4, [(10, 10, 0), (30, 10, 0), (10, 10, 0)], 3),
    ("d_empty", (10, 10), 0x00, [], 0),
]


def drop_spec():
    out = []
    for name, apos, tag, slots, count in DROP:
        a = Alloc()
        out += ["case " + name, "func 5a3f10", "this %x" % ME, w(ME, 0x780118, 4), w(ME + 4, apos[0], 2),
                w(ME + 6, apos[1], 2), w(ME + 0x28, count << 5, 4), w(ME + 0x51, tag, 1),
                w(VTM + 0x94, ST_94, 4), "hitargs %x 1" % ST_94, "stub %x:4:0" % ST_94]
        for k, s in enumerate(slots):
            if s is None:
                continue
            o = mem(0x20001000, k)
            out += [w(ME + 0x2C + 4 * k, o, 4)] + person(a, o, (s[0], s[1], 0x30, 0x30), life=s[2], vt=VTM)
        out += ["read %x 4" % (ME + 0x28), "read %x 16" % (ME + 0x2C), "read %x 1" % (ME + 0x51), "end"]
    return out


def drop_line(r, case):
    name, apos, tag, slots, count = case
    rd = r["read"]
    sl = [int.from_bytes(rd[ME + 0x2C][4 * k:4 * k + 4], "little") for k in range(4)]
    idx = lambda v: "-" if v == 0 else str((v - 0x20001000) // 0x400)
    ss = ";".join("-" if s is None else "%d,%d,%d" % s for s in slots) or "none"
    return "drop %s apos=%d,%d tag=%x slots=%s count=%d | count=%d slots=%s tag=%x calls=%s" % (
        name, apos[0], apos[1], tag, ss, count, (int.from_bytes(rd[ME + 0x28], "little") >> 5) & 3,
        ",".join(idx(v) for v in sl), rd[ME + 0x51][0], ";".join(r["calls"]) or "-")


# ---------------------------------------------------------------------------------------------------------------
# incar: Person_in_car 0x5DDD60 (slot +0xA4 of the officer classes). Goal: None / "empty" / (kind, phase) /
# (6, (kind, phase)) / (6, None) = a tail with an empty own list
INCAR = [
    ("i_noorder", None), ("i_empty", "empty"), ("i_car0", (10, 0)), ("i_car2", (10, 2)), ("i_car3", (10, 3)),
    ("i_car4", (10, 4)), ("i_walk", (2, 0)), ("i_stop", (1, 0)), ("i_tail_car1", (6, (10, 1))),
    ("i_tail_car3", (6, (10, 3))), ("i_tail_walk", (6, (2, 0))), ("i_tail_empty", (6, None)),
]


def incar_goal(a, obj, g):
    if g is None:
        return []
    o = a.order()
    out = [w(obj + 0x54, o, 4)]
    if g == "empty":
        return out
    h = a.goal()
    out.append(w(o + 0x5C, h, 4))
    if g[0] == 6:
        lst = a.tail()
        out += [w(h + 5, 6, 1), w(h + 0xC, lst, 4)]
        if g[1] is not None:
            h2 = a.goal()
            out += [w(lst + 8, h2, 4), w(h2 + 5, g[1][0], 1), w(h2 + 0xC, g[1][1], 1)]
        return out
    return out + [w(h + 5, g[0], 1), w(h + 0xC, g[1], 1)]


def incar_spec():
    out = []
    for name, g in INCAR:
        a = Alloc()
        out += ["case " + name, "func 5ddd60", "this %x" % ME] + incar_goal(a, ME, g) + ["read %x 1" % ME, "end"]
    return out


def incar_line(r, case):
    name, g = case
    if g is None or g == "empty":
        gs = "none" if g is None else "empty"
    elif g[0] == 6:
        gs = "6:" + ("-" if g[1] is None else "%d,%d" % g[1])
    else:
        gs = "%d,%d" % g
    return "incar %s goal=%s | busy=%d" % (name, gs, r["ret"])


# ---------------------------------------------------------------------------------------------------------------
# busy: the busy branch of Detective_message 0x745E70 / FbiLeader_message 0x583400 (in a car: head goal kind 10,
# phase 0; Person_in_car runs for real through slot +0xA4). name, class, code, order type, phase
CAR, CVT, BVT, OTHER, ST_PARK = 0x20500000, 0x20103000, 0x20102000, 0x20006000, 0x40101E
BUSY = []
for _cls in (0x12, 0x14):
    for _code in range(9):
        BUSY.append(("b%x_code%d" % (_cls, _code), _cls, _code, 1, 0))
    for _ph in range(5):
        BUSY.append(("b%x_escort_ph%d" % (_cls, _ph), _cls, 0, 0x20, _ph))
    BUSY.append(("b%x_escort_ph2_code4" % _cls, _cls, 4, 0x20, 2))
    BUSY.append(("b%x_escort_ph3_code3" % _cls, _cls, 3, 0x20, 3))
    BUSY.append(("b%x_type1a_ph2" % _cls, _cls, 0, 0x1A, 2))


def busy_spec():
    out = []
    for name, cls, code, typ, ph in BUSY:
        a = Alloc()
        o, g = a.order(), a.goal()
        out += ["case " + name, "func %x" % (0x745E70 if cls == 0x12 else 0x583400), "this %x" % ME, "arg %x" % OTHER,
                "arg %x" % code, w(ME, BVT, 4), w(BVT + 0xA4, 0x5DDD60, 4), w(ME + 0x0A, cls, 1), w(ME + 0x54, o, 4),
                w(o + 0x10, typ, 1), w(o + 0xC, ph << 10, 4), w(o + 0x5C, g, 4), w(g + 5, 10, 1),
                w(ME + (0xB8 if cls == 0x12 else 0xB4), CAR, 4), w(CAR, CVT, 4), w(CVT + 0x40, ST_PARK, 4),
                "hit %x" % ST_PARK, "stub %x:0:0" % ST_PARK, w(OTHER + 0x0A, 0x1D, 1), w(OTHER + 4, 10, 2),
                w(OTHER + 6, 10, 2), "read %x 1" % (g + 0xC), "end"]
    return out


def busy_line(r, case):
    name, cls, code, typ, ph = case
    return "busy %s class=%x code=%d type=%x phase=%d | park=%d goal_phase=%d" % (
        name, cls, code, typ, ph, r["hits"].count(ST_PARK), r["read"][GOAL + 0xC][0])


# ---------------------------------------------------------------------------------------------------------------
# alarm: Person_alarm_tile 0x5DD420(x, y, code, flags, mode). name, tile kind (None = off the map), flags, mode,
# objects on the tile ("me" / class / (0xC or 0xD, [passenger classes])), controller class (None = none)
ATILE, ATVT, VTP, OBJ = 0x20600000, 0x20104000, 0x20105000, 0x20700000
ST_KIND, ST_CTRL, ST_5C, ST_60 = 0x401023, 0x401028, 0x40102D, 0x401032
ALARM = [
    ("a_street_m0", 0, 2, 0, ["me", 0x10, 0x1D, 0x0F, 0x12], None),
    ("a_street_m1", 0, 2, 1, ["me", 0x10, 0x1D, 0x0F, 0x12], None),
    ("a_street_noflag", 0, 1, 1, ["me", 0x10, 0x1D], None),
    ("a_street_car_m0", 0, 3, 0, [(0x0D, [0x10, 0x11, 0x1C]), 0x1D], None),
    ("a_street_car_m1", 0, 2, 1, [(0x0C, [0x1D, 0x10]), (0x0D, [])], None),
    ("a_bld_m0", 3, 1, 0, ["me", 0x0F, 0x10, 0x1D], 0x1E),
    ("a_bld_m1", 3, 1, 1, ["me", 0x0F, 0x10, 0x1D], 0x1E),
    ("a_bld_noctrl_m1", 9, 3, 1, [0x1C, (0x0D, [0x1D])], None),
    ("a_bld_noflag", 3, 2, 1, [0x1D], 0x10),
    ("a_kind11_m1", 11, 1, 1, [0x10], None),
    ("a_kind12", 12, 3, 1, [0x10], 0x10),
    ("a_offmap", None, 3, 1, [], None),
]


def alarm_spec():
    out = []
    for name, kind, flags, mode, objs, ctrl in ALARM:
        a = Alloc()
        out += ["case " + name, "func 5dd420", "this %x" % ME, "arg 5", "arg 7", "arg 9", "arg %x" % flags, "arg %x" % mode,
                w(ME, VTP, 4), w(ME + 0x0A, 0x1D, 1), w(VTP + 0x5C, ST_5C, 4), w(VTP + 0x60, ST_60, 4),
                "hitargs %x 2" % ST_5C, "stub %x:8:0" % ST_5C, "hitargs %x 2" % ST_60, "stub %x:8:0" % ST_60]
        if kind is None:
            out += ["stub 402851:8:0", "end"]
            continue
        out += ["stub 402851:8:%x" % ATILE, w(ATILE, ATVT, 4), w(ATVT + 0x20, ST_KIND, 4), w(ATVT + 0xA8, ST_CTRL, 4),
                "stub %x:0:%x" % (ST_KIND, kind), "stub %x:0:%x" % (ST_CTRL, 0 if ctrl is None else OBJ + 0x9000)]
        if ctrl is not None:
            out += [w(OBJ + 0x9000, VTP, 4), w(OBJ + 0x9000 + 0x0A, ctrl, 1)]
        prev = None
        for k, ob in enumerate(objs):
            o = ME if ob == "me" else OBJ + 0x1000 * k
            if ob != "me":
                cls = ob if isinstance(ob, int) else ob[0]
                out += [w(o, VTP, 4), w(o + 0x0A, cls, 1)]
                if not isinstance(ob, int):
                    pn = None
                    for j, pc in enumerate(ob[1]):
                        q, n = o + 0x100 * (j + 1), a.node()
                        out += [w(q, VTP, 4), w(q + 0x0A, pc, 1), w(n, q, 4)]
                        out.append(w(o + 0x28, n, 4) if pn is None else w(pn + 4, n, 4))
                        pn = n
            out.append(w(ATILE + 0x20, o, 4) if prev is None else w(prev + 0x14, o, 4))
            prev = o
        out += ["end"]
    return out


def alarm_name(addr):
    if addr == ME:
        return "me"
    if addr == OBJ + 0x9000:
        return "ctrl"
    k, j = (addr - OBJ) // 0x1000, ((addr - OBJ) % 0x1000) // 0x100
    return "%d" % k if j == 0 else "%d.%d" % (k, j - 1)


def alarm_line(r, case):
    name, kind, flags, mode, objs, ctrl = case
    os_ = ";".join("me" if o == "me" else ("%x" % o if isinstance(o, int)
                   else "%x:%s" % (o[0], ",".join("%x" % c for c in o[1]) or "-")) for o in objs) or "-"
    calls = ";".join("%s/%s/%s/%s" % (alarm_name(c[1]), c[0], c[2], c[3]) for c in r["acalls"]) or "-"
    return "alarm %s kind=%s flags=%d mode=%d objs=%s ctrl=%s | calls=%s" % (
        name, "none" if kind is None else kind, flags, mode, os_, "none" if ctrl is None else "%x" % ctrl, calls)


FAMILIES = [("hood", HOOD, hood_spec, hood_line), ("wait", WAIT, wait_spec, wait_line),
            ("escort", ESCORT, escort_spec, escort_line), ("release", RELEASE, release_spec, release_line),
            ("drop", DROP, drop_spec, drop_line), ("incar", INCAR, incar_spec, incar_line),
            ("busy", BUSY, busy_spec, busy_line), ("alarm", ALARM, alarm_spec, alarm_line)]


def spec(fams):
    out = []
    for fam, _, sf, _ in FAMILIES:
        if not fams or fam in fams:
            out += sf()
    print("\n".join(out))


def parse(path, fams):
    res, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"read": {}, "hits": [], "calls": [], "acalls": [], "ret": None, "err": []}
        elif cur is None:
            continue
        elif l.startswith("read "):
            addr, b = l[5:].split(" =")
            res[cur]["read"][int(addr, 16)] = bytes(int(v) for v in b.split())
        elif l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            res[cur]["ret"] = int(m.group(2), 16) if m and m.group(1) == "true" else None
        elif l.startswith("hit "):
            m = re.match(r"hit (\w+)(?: ecx=(\w+) args (\w+)(?: (\w+))?)?", l)
            res[cur]["hits"].append(int(m.group(1), 16))
            if m.group(4):
                slot = {ST_5C: "5c", ST_60: "60"}.get(int(m.group(1), 16), "?")
                frm = "me" if int(m.group(3), 16) == ME else "%x" % int(m.group(3), 16)
                res[cur]["acalls"].append((slot, int(m.group(2), 16), frm, int(m.group(4), 16) & 0xFF))
            elif m.group(2):
                ecx = int(m.group(2), 16)
                res[cur]["calls"].append("%d:%d" % ((ecx - 0x20001000) // 0x400, int(m.group(3), 16) & 0xFF))
        elif "ERROR" in l or "Exception" in l or l.startswith("STOPPED") or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    print("# tools/tick2cases.py (EmuCases on the original functions); crates/sim/tests/pace_golden.rs")
    for fam, cases, _, lf in FAMILIES:
        if fams and fam not in fams:
            continue
        for c in cases:
            r = res.get(c[0])
            if r is None or r["err"] or (not r["read"] and r["ret"] is None and fam != "alarm"):
                print("# %s %s NO RESULT %s" % (fam, c[0], (r or {}).get("err", [])[:2]))
                continue
            print(lf(r, c))


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        spec(sys.argv[2:])
    else:
        parse(sys.argv[2], sys.argv[3:])
