# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the order steps own business 0x4CC070, donate 0x4CE040, set up 0x4CCEF0, recruit 0x4CF0A0 and
export 0x4CB340 on the real save "Week 25.011" (crates/sim/tests/order_steps4_golden.rs; EmuSteps.java loads the save
once and puts the memory back before every case).

    python -I tools/ordstepcases4.py gen > crates/sim/tests/order_steps4_cases/cases.txt
    (goto: "geng" > .../goto_cases.txt, golden -> goto_golden.txt)
    (kidnap: "genk" > crates/sim/tests/order_steps4_cases/kidnap_cases.txt, golden -> kidnap_golden.txt)
    python -I tools/ordstepcases4.py spec crates/sim/tests/order_steps4_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 15 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> > emu.txt
    python -I tools/ordstepcases4.py golden emu.txt > crates/sim/tests/order_steps4_cases/golden.txt

Case line: NAME op=<ty> me=<id> gang=<id> seed=<hex> phase=P timer=T flags=F pos=x,y intel=I tgt=<id|0> money=M
           hf=<id>:h,...  (hostility byte of that person towards the gang; '-' = none)
           cand=<id>,...  (people whose +0x84 is read; '-' = none)
The gangster gets a new order object (ctor 0x568670 at 0x30000000) as his current order +0x54 with type ty, flag
word (phase << 10) | F, timer, target position (x, y, 0x30, 0x30), counter +0x20 = money, target +0x1C; his
intelligence +0x80 = I. Golden: the emulator's "case" line and its "pre/read <expr> = bytes" lines.
"""
import random
import sys

ORDER = 0x30000000
GANGS = [0x12AE, 0x12AF, 0x12B0, 0x12B1]
ME = [(0x1316, 0x12AE), (0x19D1, 0x12AF), (0x12B3, 0x12AF)]
BIZ = [(76, 76), (77, 76), (78, 87), (77, 86), (87, 81)]
KIND1 = [(77, 87), (82, 87), (87, 82), (82, 92)]
# tiles with people for hire (Week 25.011, discover4): (x, y, [ids])
HIRE = [(86, 83, [0x1E4A, 0x1E4B]), (86, 92, [0x1D50, 0x1DCA, 0x1E4C]), (77, 86, [0x1E43, 0x1E44]),
        (87, 83, [0x1D51]), (83, 97, [0x1E48, 0x1E49]), (101, 92, [0x1E4D, 0x14D6]), (82, 103, [0x1E46, 0x1E47])]
# recruit targets: (id, own gang or 0)
TARGETS = [(0x14D2, 0x12AF), (0x16CE, 0x12AF), (0x1A7C, 0x12AF), (0x1659, 0x12AE), (0x1E4A, 0), (0x1D50, 0)]
FUNC = {0: 0x4CB870, 2: 0x4CC070, 6: 0x4CC470, 8: 0x4CE040, 9: 0x4CCEF0, 15: 0x4CF0A0, 20: 0x4D45B0, 24: 0x4D6060, 26: 0x4D6E40, 31: 0x4CB340}


def gen():
    rng = random.Random(0x4CF0A0)
    lines = []
    k = 0

    def add(op, me, gang, phase, timer, flags, pos, intel, tgt=0, money=0, hf="-", cand="-"):
        nonlocal k
        lines.append("os4_%d op=%d me=%x gang=%x seed=%x phase=%d timer=%d flags=%d pos=%d,%d intel=%d tgt=%x money=%d hf=%s cand=%s" % (
            k, op, me, gang, rng.randrange(1 << 31), phase, timer, flags, pos[0], pos[1], intel, tgt, money, hf, cand))
        k += 1

    for i in range(3):
        me, gang = ME[i]
        # own business: phase 2 (running timer, timer 0), done (stays), phase 1 at a business, phase 3
        add(2, me, gang, 2, rng.randrange(1, 12000), 0, rng.choice(BIZ), rng.randrange(256))
        add(2, me, gang, 2, 0, 0, rng.choice(BIZ), rng.randrange(256))
        add(2, me, gang, 0, 5, 1, rng.choice(BIZ), rng.randrange(256))
        add(2, me, gang, 1, 12000, 0x20, rng.choice(BIZ), rng.randrange(256))
        add(2, me, gang, 3, 0, 0, rng.choice(BIZ), rng.randrange(256))
        # set up: phase 2, done in phase 2 / phase 0, phase 1 on a kind-1 tile and on a business
        add(9, me, gang, 2, rng.randrange(1, 12000), 0, rng.choice(KIND1), rng.randrange(256))
        add(9, me, gang, 2, 0, 0x20, rng.choice(KIND1), rng.randrange(256))
        add(9, me, gang, 2, 0, 1, rng.choice(KIND1), rng.randrange(256))
        add(9, me, gang, 0, 0, 1, rng.choice(KIND1), rng.randrange(256))
        add(9, me, gang, 1, 12000, 0x20, rng.choice(KIND1), rng.randrange(256))
        add(9, me, gang, 1, 12000, 0x20, rng.choice(BIZ), rng.randrange(256))
        # donate: phase 3 at the full time, running, timer 0 (the donation), phase 2, done
        add(8, me, gang, 3, 166, 0x20, rng.choice(BIZ), rng.randrange(256), money=rng.randrange(100, 5000))
        add(8, me, gang, 3, rng.randrange(1, 166), 0x20, rng.choice(BIZ), rng.randrange(256), money=rng.randrange(100, 5000))
        add(8, me, gang, 3, 0, 0x20, rng.choice(BIZ), rng.randrange(256), money=rng.randrange(100, 5000))
        add(8, me, gang, 3, -3, 0x20, rng.choice(BIZ), rng.randrange(256), money=1)
        add(8, me, gang, 2, 166, 0x20, rng.choice(BIZ), rng.randrange(256), money=50)
        # export: phase 0 / 1 away from the docks (failure), bit 8 in phase 1, done
        add(31, me, gang, 0, 6000, 0x20, rng.choice(BIZ), rng.randrange(256))
        add(31, me, gang, 1, 6000, 0x20, rng.choice(BIZ), rng.randrange(256))
        add(31, me, gang, 1, 6000, 0x120, (181, 81), rng.randrange(256))
        add(31, me, gang, 3, 6000, 0, rng.choice(BIZ), rng.randrange(256))
    # recruit, block form: phase 3 on tiles with people for hire, phase 4 timers, phase 2
    for i in range(18):
        me, gang = ME[i % 3]
        x, y, ids = HIRE[i % len(HIRE)]
        gi = GANGS.index(gang)
        hf = ",".join("%x:%d" % (c, rng.choice([rng.randrange(256), rng.randrange(60, 200), 0])) for c in ids)
        intel = rng.choice([rng.randrange(256), 255, rng.randrange(150, 256)])
        add(15, me, gang, 3, 166, 0x20, (x, y), intel, hf=hf, cand=",".join("%x" % c for c in ids))
    for i in range(3):
        me, gang = ME[i]
        add(15, me, gang, 4, rng.randrange(1, 166), 0x20, HIRE[i][:2], 100)
        add(15, me, gang, 4, 0, 0x20, HIRE[i][:2], 100)
        add(15, me, gang, 2, 166, 0x20, HIRE[i][:2], 100)
    # recruit, person form: phase 1 (refuse / accept), phase 0 (tail goal)
    for i in range(12):
        me, gang = ME[i % 3]
        t, tg = TARGETS[i % len(TARGETS)]
        if tg == gang:
            t, tg = TARGETS[(i + 3) % len(TARGETS)]
        intel = rng.choice([rng.randrange(256), 255, rng.randrange(180, 256)])
        hf = "%x:%d" % (t, rng.choice([rng.randrange(256), 0, rng.randrange(0, 60)]))
        add(15, me, gang, 1, 166, 0x20, (77, 92), intel, tgt=t, hf=hf, cand="%x" % t)
    for i in range(3):
        me, gang = ME[i]
        t = TARGETS[4 + i % 2][0]
        add(15, me, gang, 0, 166, 0x20, (86, 83), 150, tgt=t, cand="%x" % t)
    return "\n".join(lines)


def genk():
    """Kidnap 0x4D45B0 cases (crates/sim/tests/order_steps4_cases/kidnap_cases.txt)."""
    rng = random.Random(0x4D45B0)
    lines = []
    k = 0

    def add(me, gang, phase, timer, flags, pos, tgt, money=0):
        nonlocal k
        lines.append("kid_%d op=20 me=%x gang=%x seed=%x phase=%d timer=%d flags=%d pos=%d,%d intel=%d tgt=%x money=%d hf=- cand=%s" % (
            k, me, gang, rng.randrange(1 << 31), phase, timer, flags, pos[0], pos[1], rng.randrange(256), tgt, money,
            "%x" % tgt if tgt else "-"))
        k += 1

    victims = [0x14D2, 0x1659, 0x1E4A, 0x1D50, 0x16CE, 0x1E4D]
    for i in range(3):
        me, gang = ME[i]
        vs = [v for v in victims if v not in (0x14D2, 0x16CE) or gang != 0x12AF]
        # phase 0: the tail goal; phase 1 with counter 0 -> phase 2; phase 1 with a counter (the checks)
        add(me, gang, 0, 0, 0x20, (77, 92), vs[i % len(vs)])
        add(me, gang, 1, 0, 0x20, (77, 92), vs[(i + 1) % len(vs)], money=0)
        add(me, gang, 1, 0, 0x20, (77, 92), vs[(i + 2) % len(vs)], money=3)
        # phase 2 (the victim's slot +0x134) on people for hire, phase 3 (enter), 7 (done), done bit, no target
        add(me, gang, 2, 0, 0x20, (86, 83), [0x1E4A, 0x1D50, 0x1E4D][i])
        add(me, gang, 3, 0, 0x20, (86, 83), vs[i % len(vs)])
        add(me, gang, 7, 0, 0x20, (86, 83), vs[i % len(vs)])
        add(me, gang, 0, 0, 0x21, (86, 83), vs[i % len(vs)])
        add(me, gang, 1, 0, 0x20, (86, 83), 0)
    return "\n".join(lines)


def genk2():
    """Kidnap run 9: gangster victims (0x1C / 0x1F: slot +0x130 0x4E13F0 in phase 1, slot +0x134 0x4E1790 in phase 2,
    the fist contest) -> crates/sim/tests/order_steps4_cases/kidnap2_cases.txt, golden kidnap2_golden.txt."""
    rng = random.Random(0x4E1790)
    lines = []
    k = 0
    for i in range(3):
        me, gang = ME[i]
        for vi in range(3):
            v, vg = ME[vi]
            if vg == gang:
                continue
            for ph, money in ((2, 0), (2, 0), (1, 3)):
                lines.append("kid2_%d op=20 me=%x gang=%x seed=%x phase=%d timer=0 flags=32 pos=86,83 intel=%d tgt=%x money=%d hf=- cand=%x" % (
                    k, me, gang, rng.randrange(1 << 31), ph, rng.randrange(256), v, money, v))
                k += 1
    return "\n".join(lines)


def genf():
    """Fight orders run 11: assault (24) / kill (26) phase 1 with me moved next to the target (mpos=x,y: my entity
    position +4 / +6, sub 0x30), the target's hostility towards my gang varied (hf) -> the target's reaction 0x4E0620
    and the melee goals 0x4E0C90 -> crates/sim/tests/order_fight_cases/cases.txt (golden.txt).
    Week 25.011: 0x1316 (gang 0x12AE) at (77, 77); 0x19D1 (0x1F) at (77, 92) and 0x12B3 at (76, 92) (gang 0x12AF)."""
    rng = random.Random(0x4E0620)
    pos = {0x1316: (77, 77), 0x19D1: (77, 92), 0x12B3: (76, 92)}
    pairs = [(0x1316, 0x12AE, 0x19D1), (0x1316, 0x12AE, 0x12B3), (0x19D1, 0x12AF, 0x1316), (0x12B3, 0x12AF, 0x1316)]
    lines = []
    k = 0
    for me, gang, t in pairs:
        tx, ty = pos[t]
        for op, flags, off, h in ((24, 32, 0, 0), (24, 32, 0, 0xC0), (24, 34, 1, 0xFF), (24, 32, 1, 0x40), (24, 34, 0, 0x90), (26, 32, 0, 0x90)):
            lines.append("fgt_%d op=%d me=%x gang=%x seed=%x phase=1 timer=0 flags=%d pos=%d,%d intel=%d tgt=%x money=3 hf=%x:%d cand=%x mpos=%d,%d" % (
                k, op, me, gang, rng.randrange(1 << 31), flags, tx, ty, rng.randrange(256), t, t, h, t, tx + off, ty))
            k += 1
    return "\n".join(lines)


def genf2():
    """Fight arrivals near a police station (run 35 M2): `Other_officers_near` 0x4C6A10 at the order's place, last
    in phase 1 of assault (24) / kill (26). Week 25.011: officers 0x10B5 (0x12) / 0x10B6, 0x11D0, 0x11B5 (0x11) at
    (71, 97); targets 0x1CD0 (0x1A, at (76, 97)), the officer 0x10B6, 0x19D1 far away (77, 92)
    -> crates/sim/tests/order_fight_cases/officers_cases.txt (officers_golden.txt)."""
    rng = random.Random(0x4C6A10)
    lines = []
    k = 0
    for op, t, tpos, mpos in ((24, 0x1CD0, (76, 97), (76, 97)), (26, 0x1CD0, (76, 97), (76, 97)), (24, 0x1CD0, (74, 97), (74, 97)),
                              (26, 0x10B6, (71, 97), (72, 97)), (24, 0x10B5, (71, 97), (72, 97)), (24, 0x19D1, (77, 92), (77, 92)),
                              (26, 0x1CD0, (82, 97), (82, 97)), (24, 0x1CD0, (76, 99), (76, 99))):
        for flags in (32, 34):
            lines.append("fof_%d op=%d me=1316 gang=12ae seed=%x phase=1 timer=0 flags=%d pos=%d,%d intel=%d tgt=%x money=3 hf=%x:0 cand=%x mpos=%d,%d" % (
                k, op, rng.randrange(1 << 31), flags, tpos[0], tpos[1], rng.randrange(256), t, t, t, mpos[0], mpos[1]))
            k += 1
    return "\n".join(lines)


def genf3():
    """Officer targets' slot +0xA8 (run 51 g): assault (24) phase 1 on the detective 0x10B5 (0x12, 0x74AB40: not
    shooting -> a chase order 0x1A on the attacker via 0x74A4C0) and on the policeman 0x10B6 (0x11, 0x51B5C0: his
    leader +0x88's slot, i.e. the detective's chase; with +0x88 zeroed (nolead) the low byte 0 -> phase 0), placed away
    from the station at (76, 99) -> crates/sim/tests/order_fight_cases/officers2_cases.txt (officers2_golden.txt)."""
    rng = random.Random(0x74AB40)
    lines = []
    k = 0
    cases = [(t, f, "10b5,10b6", extra) for t, extra in ((0x10B5, ""), (0x10B6, ""), (0x10B6, " nolead=1")) for f in (32, 34)]
    # the station's squad outnumbers me (0x1316 has no hoods): the detective 0x113F (no members) and the policeman
    # 0x11D9 (leader 0x117C, one member), flag bit 1 (no Other_officers_near test)
    cases += [(0x113F, 34, "113f", ""), (0x11D9, 34, "117c,11d9", ""), (0x11D9, 34, "117c,11d9", " nolead=1")]
    cases = [(0x1316, 0x12AE) + c for c in cases]
    # run 51 o: the forward to the leader with the outnumber test passed: the armed gangster 0x1302 (gang 0x12B0, no
    # hoods) with flag bit 1 may face twice his group: policemen whose detective has one member (0x11D9 / 0x117C,
    # 0x11A9 / 0x1225, 0x116B / 0x1237); the detective 0x117C himself; and without flag bit 1 (outnumbered)
    cases += [(0x1302, 0x12B0, t, f, chk, "") for t, f, chk in (
        (0x11D9, 34, "117c,11d9"), (0x11A9, 34, "1225,11a9"), (0x116B, 34, "1237,116b"), (0x117C, 34, "117c,11d9"),
        (0x11D9, 32, "117c,11d9"))]
    for me, gang, t, flags, chk, extra in cases:
        lines.append("foa_%d op=24 me=%x gang=%x seed=%x phase=1 timer=0 flags=%d pos=76,99 intel=%d tgt=%x money=3 hf=%x:0 cand=%x mpos=76,99 chk=%s%s" % (
            k, me, gang, rng.randrange(1 << 31), flags, rng.randrange(256), t, t, t, chk, extra))
        k += 1
    return "\n".join(lines)


def genb():
    """Buy premises 0x4CC470 (run 32 C, the `+0x150` writers): phase 3 at an uncontrolled open business (kind 3 / 8 /
    9 of a shopkeeper: `+0x150 |= 1`), a closed kind-1 tile (vt +0xDC: stands 500), a gang-controlled one (failed),
    and done (flags 1) with `+0x150` bit 0 set / clear -> crates/sim/tests/order_steps4_cases/buy_cases.txt
    (buy_golden.txt). "b150=<hex>": the person's `+0x150` dword before the call (Week 25.011's 0x1316 runs a business)."""
    rng = random.Random(0x4CC470)
    lines = []
    k = 0
    places = [(76, 61), (77, 63), (71, 71), (76, 62), (77, 62), (82, 62), (78, 77), (77, 92)]
    for me, gang in ME:
        for pos in places:
            for b in (0, 1):
                lines.append("buy_%d op=6 me=%x gang=%x seed=%x phase=3 timer=0 flags=0 pos=%d,%d intel=%d tgt=0 money=500 hf=- cand=- b150=%x" % (
                    k, me, gang, rng.randrange(1 << 31), pos[0], pos[1], rng.randrange(256), b))
                k += 1
        for b in (0, 1):
            lines.append("buy_%d op=6 me=%x gang=%x seed=%x phase=4 timer=0 flags=1 pos=76,61 intel=%d tgt=0 money=500 hf=- cand=- b150=%x" % (
                k, me, gang, rng.randrange(1 << 31), rng.randrange(256), b))
            k += 1
    return "\n".join(lines)


def geng():
    """Goto 0x4CB870 (run 28): phase 1 (arrived: Pos_street_tile_near 0x609F40 on the target -> line up, phase 2; fails
    -> speech 4 + rand() % 2 for the human gang, done, report 0x481290 on a building), phase 0, phase 2, done ->
    crates/sim/tests/order_steps4_cases/goto_cases.txt (golden goto_golden.txt)."""
    rng = random.Random(0x4CB870)
    lines = []
    k = 0
    places = BIZ + KIND1 + [(77, 77), (82, 82), (87, 87), (92, 77), (75, 75), (80, 81), (76, 80), (90, 84)]
    for i in range(3):
        me, gang = ME[i]
        for pos in places:
            for flags in (0x20, 0):
                lines.append("gto_%d op=0 me=%x gang=%x seed=%x phase=1 timer=0 flags=%d pos=%d,%d intel=%d tgt=0 money=0 hf=- cand=-" % (
                    k, me, gang, rng.randrange(1 << 31), flags, pos[0], pos[1], rng.randrange(256)))
                k += 1
        for _ in range(4):
            pos = (rng.randrange(70, 106), rng.randrange(70, 106))
            lines.append("gto_%d op=0 me=%x gang=%x seed=%x phase=1 timer=0 flags=160 pos=%d,%d intel=%d tgt=0 money=0 hf=- cand=-" % (
                k, me, gang, rng.randrange(1 << 31), pos[0], pos[1], rng.randrange(256)))
            k += 1
        for ph, flags in ((0, 0x20), (2, 0x20), (3, 0x20)):
            pos = rng.choice(BIZ)
            lines.append("gto_%d op=0 me=%x gang=%x seed=%x phase=%d timer=0 flags=%d pos=%d,%d intel=%d tgt=0 money=0 hf=- cand=-" % (
                k, me, gang, rng.randrange(1 << 31), ph, flags, pos[0], pos[1], rng.randrange(256)))
            k += 1
    return "\n".join(lines)


def genk3():
    """Kidnap phases 4 / 5 (run 35 M2): the kind-15 goal of 0x5666C0 and the victim's car pointer (0x1A +0xAC,
    0x1B +0xEC, 0x1C / 0x1F +0x154) = the kidnapper's +0x154 (car=, a free car of Week 25.011, or none)
    -> crates/sim/tests/order_steps4_cases/kidnap3_cases.txt, golden kidnap3_golden.txt."""
    rng = random.Random(0x5666C0)
    lines = []
    victims = [(0x14D6, "ac"), (0x12EB, "ec"), (0x14D4, "ec"), (0x12B3, "154"), (0x19D1, "154")]
    k = 0
    for v, off in victims:
        for ph, car in ((4, 0x811), (5, 0x811), (5, 0), (4, 0)):
            lines.append("kid3_%d op=20 me=1316 gang=12ae seed=%x phase=%d timer=0 flags=32 pos=86,83 intel=%d tgt=%x money=0 hf=- cand=%x car=%x vcar=%s" % (
                k, rng.randrange(1 << 31), ph, rng.randrange(256), v, v, car, off))
            k += 1
    return "\n".join(lines)


def genk4():
    """Run 53 b: kidnap phase 5 (0x4D45B0) with the victim's whole order head and goals read back:
    `Order_copy_goals` 0x568CF0 copies the kidnapper's head (`Order_copy` 0x567220) and goals. Victims 0x1A / 0x1B /
    0x1C / 0x1F, with (vord=1) and without an order of their own; the kidnapper's order has a timer and money
    -> crates/sim/tests/order_steps4_cases/kidnap4_cases.txt, golden kidnap4_golden.txt."""
    rng = random.Random(0x568CF0)
    lines = []
    k = 0
    for v, off in [(0x14D6, "ac"), (0x12EB, "ec"), (0x12B3, "154"), (0x19D1, "154")]:
        for car, vord in ((0x811, 0), (0, 0), (0x811, 1)):
            lines.append("kid4_%d op=20 me=1316 gang=12ae seed=%x phase=5 timer=%d flags=32 pos=86,83 intel=%d tgt=%x "
                         "money=%d hf=- cand=%x car=%x vcar=%s vhead=1%s" % (
                             k, rng.randrange(1 << 31), rng.randrange(1, 300), rng.randrange(256), v,
                             rng.randrange(1, 5000), v, car, off, " vord=1" if vord else ""))
            k += 1
    return "\n".join(lines)


def gensus():
    """Detective_suspend_order 0x74A360 (run 35 M2): a detective (0x10B5, class 0x12) escorting (order 0x20) in
    phases 0..4, the prisoner +0xBC a gangster (0x12B3, 0x1C: 0x4DB3D0(0, 12000), squad too) or a 0x1D hood with
    an order (0x1D50: GoalList_push_stop on his order) -> crates/sim/tests/order_steps4_cases/suspend_cases.txt."""
    rng = random.Random(0x74A360)
    lines = []
    k = 0
    for pr in (0x12B3, 0x19D1, 0x1D50):
        for ph in (3, 1, 2):
            lines.append("sus_%d op=32 me=10b5 gang=12ae seed=%x phase=%d timer=0 flags=32 pos=71,97 intel=- tgt=0 money=0 hf=- cand=- func=74a360 bc=%x" % (
                k, rng.randrange(1 << 31), ph, pr))
            k += 1
    # run 36 F: the prisoner on pavement (ppos=x,y: his position +4 / +6 and step bytes +8 / +9 = 48)
    for pr in (0x12B3, 0x19D1, 0x1D50):
        for pos in ("77,90", "86,90", "71,97"):
            lines.append("sus_%d op=32 me=10b5 gang=12ae seed=%x phase=3 timer=0 flags=32 pos=71,97 intel=- tgt=0 money=0 hf=- cand=- func=74a360 bc=%x ppos=%s pord=1" % (
                k, rng.randrange(1 << 31), pr, pos))
            k += 1
    return "\n".join(lines)


def parse(line):
    p = line.split()
    kv = dict(a.split("=", 1) for a in p[1:])
    return p[0], kv


def spec(path):
    out = []
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        me = int(kv["me"], 16)
        x, y = (int(v) for v in kv["pos"].split(","))
        gi = GANGS.index(int(kv["gang"], 16))
        out += ["case " + name, "let me @%x" % me, "let gang @%s" % kv["gang"], "let o #%x" % ORDER,
                "pre 568670 $o",
                "w $o+10 %x 1" % int(kv["op"]), "w $o+c %x 2" % ((int(kv["phase"]) << 10) | int(kv["flags"])),
                "w $o+8 %x 2" % (int(kv["timer"]) & 0xFFFF), "w $o+14 %x 2" % x, "w $o+16 %x 2" % y, "w $o+18 30 1", "w $o+19 30 1",
                "w $o+20 %x 4" % int(kv["money"])]
        if kv["tgt"] != "0":
            out.append("w $o+1c @%s 4" % kv["tgt"])
        out += ["w $me+54 $o 4"] + ([] if kv["intel"] == "-" else ["w $me+80 %x 1" % int(kv["intel"])])
        if "vord" in kv:
            # run 53 b (genk4): the victim has an order of his own (no Order_ctor in phase 5)
            out += ["pre 568670 #30001000", "w @%s+54 #30001000 4" % kv["tgt"]]
        if "vhead" in kv:
            out.append("readpre #79d59c 2")
        if "car" in kv:
            # run 35 M2 (genk3): the kidnapper's car +0x154
            out.append("w $me+154 %s 4" % ("@" + kv["car"] if kv["car"] != "0" else "0"))
        if "b150" in kv:
            out.append("w $me+150 %x 4" % int(kv["b150"], 16))
        if "mpos" in kv:
            mx, my = (int(v) for v in kv["mpos"].split(","))
            out += ["w $me+4 %x 2" % mx, "w $me+6 %x 2" % my, "w $me+8 30 1", "w $me+9 30 1"]
        if kv["hf"] != "-":
            for h in kv["hf"].split(","):
                cid, hh = h.split(":")
                out.append("w @%s+%x %x 1" % (cid, 0x18 + gi, int(hh)))
        out.append("seed %s" % kv["seed"])
        if "bc" in kv:
            # run 35 M2 (gensus): the escort's prisoner +0xBC
            out.append("w $me+bc @%s 4" % kv["bc"])
        if "ppos" in kv:
            # run 36 F: the prisoner's position (on pavement)
            px, py = (int(v) for v in kv["ppos"].split(","))
            if "pord" in kv:
                # a fresh order object for the prisoner (his +0x54), so the stand goal has a list to go to
                out += ["pre 568670 #30001000", "w @%s+54 #30001000 4" % kv["bc"]]
            out += ["w @%s+4 %x 2" % (kv["bc"], px), "w @%s+6 %x 2" % (kv["bc"], py), "w @%s+8 30 1" % kv["bc"], "w @%s+9 30 1" % kv["bc"]]
        if "nolead" in kv:
            # run 51 g (genf3): the officer target without a leader
            out.append("w @%s+88 0 4" % kv["tgt"])
        out += ["func %s" % (kv["func"] if "func" in kv else "%x" % FUNC[int(kv["op"])]), "this $me"]
        reads = ["$o+8 2", "$o+c 2", "$o+14 6", "$o+20 4", "$o+58 2", "$me+150 1", "#7c0038*+428 4", "$gang+288 4", "g+130 4"]
        if kv["cand"] != "-":
            for c in kv["cand"].split(","):
                reads.append("@%s+84 4" % c)
        for r in reads:
            out.append("readpre " + r)
            out.append("read " + r)
        if "bc" in kv:
            # run 35 M2 (gensus): the prisoner's order goal count and head goal (kind bytes +4 / +5, +8..+0xB)
            for r in ["@%s+54*+58 2" % kv["bc"], "@%s+54*+5c*+4 8" % kv["bc"], "@%s+4 6" % kv["bc"], "@%s+54*+5c*+8 4" % kv["bc"]]:
                out.append("read " + r)
        if "vcar" in kv:
            # run 35 M2 (genk3): the head goal (kind bytes +4 / +5, +0xC against the target +0x1C), the cars, the
            # victim's order type and goal count (after the call only)
            for r in ["$o+1c 4", "$o+5c*+4 2", "$o+5c*+c 4", "$me+154 4", "@%s+%s 4" % (kv["tgt"], kv["vcar"]),
                      "@%s+54*+10 1" % kv["tgt"], "@%s+54*+58 2" % kv["tgt"]]:
                out.append("read " + r)
        if "vhead" in kv:
            # run 53 b (genk4): the kidnapper's order ids and the victim's order head (ids, timer, flags, type /
            # men / +0x12, place, target, money, +0x24, +0x48 / +0x49, +0x4A place) and its first four goals
            v = kv["tgt"]
            for r in ["$o+4 4", "#79d59c 2"] + ["@%s+54*+%s" % (v, x) for x in (
                    "4 4", "8 2", "c 2", "10 3", "14 6", "1c 4", "20 4", "24 1", "48 2", "4a 6", "58 2")]:
                out.append("read " + r)
            g = "@%s+54*+5c*" % v
            for _ in range(4):
                out.append("read %s+4 28" % g)
                g += "+20*"
        if "mpos" in kv:
            # the target's order pointer and goal list (count + the first 2 goals) after the step
            out.append("read @%s+54 4" % kv["tgt"])
            out.append("goals t @%s+54*+54 2" % kv["tgt"])
            out.append("goals me $o+54 2")
        if "chk" in kv:
            # run 51 g (genf3): the officers' current order after the step (type, place, target, goal count)
            # and my own current order (0x4E0AB0, the unarmed switch, replaces $o)
            for r in ["$me+54*+10 1", "$me+54*+14 6", "$me+54*+58 2"]:
                out.append("read " + r)
            for c in kv["chk"].split(","):
                for r in ["@%s+54*+10 1" % c, "@%s+54*+14 6" % c, "@%s+54*+1c 4" % c, "@%s+54*+58 2" % c]:
                    out.append("read " + r)
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "genk":
        print(genk())
    elif cmd == "genf":
        print(genf())
    elif cmd == "geng":
        print(geng())
    elif cmd == "genb":
        print(genb())
    elif cmd == "genk2":
        print(genk2())
    elif cmd == "genf2":
        print(genf2())
    elif cmd == "genf3":
        print(genf3())
    elif cmd == "gensus":
        print(gensus())
    elif cmd == "genk3":
        print(genk3())
    elif cmd == "genk4":
        print(genk4())
    elif cmd == "spec":
        print(spec(sys.argv[2]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
