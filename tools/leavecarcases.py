# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 49 a5: emulator cases for the squad loop of Gangster_leave_car 0x4E2400 (crates/sim/src/tick/leave_car.rs,
BUGS.md GQ6) on the real save "Week 25.011":
    python -I tools/leavecarcases.py > <spec>          (the four sub-list cases)
    python -I tools/leavecarcases.py only > <spec>     (the two member-without-goals cases)
    tools\emustream.ps1 -Proj 9 -Out <out> <args>: EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre
otes\doors_r20.bin trig
Specs and outputs: crates/sim/tests/run49_a5/leave_car_*.txt. Goals are real stop goals (GoalList_push_stop 0x565C30,
pool blocks) whose kind / phase / car bytes are overwritten, pushed in front (the last of the list first).
"""
import sys
ORD, ITEM = 0x30000000, 0x30200000
POS = 48 << 16 | 48
def case(name, sub, lead_phase=2):
    o = ["case " + name, "let p0 @12b3", "let p1 @12ba", "let tg @1d50"]
    for i in (0, 1):
        o += ["let o%d #%x" % (i, ORD + 0x1000 * i), "pre 568670 $o%d" % i, "w $p%d+54 $o%d 4" % (i, i),
              "pre 565b00 $o%d+54 $tg #%x 1 4" % (i, POS), "w $o%d+10 f 1" % i, "let t%d $o%d+5c*" % (i, i), "let s%d $t%d+c*" % (i, i)]
    o += ["w $p0+154 @811 4", "w #%x $p1 4" % ITEM, "pre 435ed0 $p0+114 #%x" % ITEM, "w $p1+bc $p0 4"]
    # leader: [car phase lead_phase]
    o += ["pre 565c30 $s0 0 0", "w $s0+8*+5 a 1", "w $s0+8*+c %x 1" % lead_phase, "w $s0+8*+8 @811 4"]
    # member: sub goals pushed back to front (last of the list first)
    for kind, phase in reversed(sub):
        o += ["pre 565c30 $s1 0 0", "w $s1+8*+5 %x 1" % kind]
        if kind == 10:
            o += ["w $s1+8*+c %x 1" % phase, "w $s1+8*+8 @811 4"]
    o += ["let c1 $s1+8*", "readpre #79d598 4", "readpre $s1 16", "goals pre_sub1 $s1 6"]
    o += ["func 4e2400", "this $p0",
          "val $eax", "val #79d598*", "read $s1 16", "goals sub1 $s1 6", "goals list1 $o1+54 6", "goals list0 $o0+54 6",
          "goals sub0 $s0 6", "val $t1", "end"]
    return o
out = ["limit 120"]
out += case("lc_head_phase1", [(10, 1)])
out += case("lc_walk_then_phase1", [(2, 0), (10, 1)])
out += case("lc_walk_then_phase3", [(2, 0), (10, 3)])
out += case("lc_two_walks_phase1", [(2, 0), (2, 0), (10, 1)])
def empty(name, order):
    o = ["case " + name, "let p0 @12b3", "let p1 @12ba", "let tg @1d50", "let o0 #%x" % ORD, "pre 568670 $o0", "w $p0+54 $o0 4",
         "pre 565b00 $o0+54 $tg #%x 1 4" % POS, "w $o0+10 f 1", "let t0 $o0+5c*", "let s0 $t0+c*"]
    if order:
        o += ["let o1 #%x" % (ORD + 0x1000), "pre 568670 $o1", "w $p1+54 $o1 4"]
    else:
        o += ["w $p1+54 0 4"]
    o += ["w $p0+154 @811 4", "w #%x $p1 4" % ITEM, "pre 435ed0 $p0+114 #%x" % ITEM, "w $p1+bc $p0 4"]
    o += ["pre 565c30 $s0 0 0", "w $s0+8*+5 a 1", "w $s0+8*+c 2 1", "w $s0+8*+8 @811 4"]
    o += ["func 4e2400", "this $p0", "val $eax", "end"]
    return o
if len(sys.argv) > 1:
    out = ["limit 120"]
    out += empty("lc_member_order_no_goals", True)
    out += empty("lc_member_no_order", False)
print("\n".join(out))
