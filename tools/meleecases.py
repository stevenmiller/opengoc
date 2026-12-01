# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for close combat (crates/sim/src/tick/melee.rs, test crates/sim/tests/melee_golden.rs), EmuSteps on
the real save "Week 25.011": Melee_attack 0x465330, Melee_receive 0x465C20, Melee_step_back 0x466240,
Gangster_find_fight_partner 0x4E1260;
msg (run 21 piece E): the receiver's handler +0x5C (fn=) from p0 with code=, as goals::melee_tick sends it.

    python -I tools/meleecases.py gen > crates/sim/tests/melee_cases/cases.txt
    python -I tools/meleecases.py spec crates/sim/tests/melee_cases/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 9 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast > emu.txt
    python -I tools/meleecases.py golden emu.txt > crates/sim/tests/melee_cases/golden.txt

Case line: NAME call=<attack|receive|back|partner|msg> who=<person index> seed=<hex> [sq=<m>:<l>,...] p0=... p1=...
Person: id,x,y,sx,sy,dir,dir2,action,body,weapon,fists,knives,stealth,goal (decimal; id hex).
Every person gets a new order object (Order_ctor 0x568670 at 0x30000000 + 0x1000 i, his +0x54); goal "-" leaves its
list empty, else "opp/phase/d/e/f/flags" (opp = person index or n, flags hex) is a fresh kind-13 goal (0x28 zero
bytes at 0x30100000 + 0x100 i) pushed with GoalList_push 0x563080. sq=m:l puts person m in l's list +0x114
(List_append_unique 0x435ED0) with +0xBC = l. The person addresses are printed first ("pre #303000.. = ...").
Since run 34 E the emulator's real people animation table (EmuSteps loads it at game +0x858) is used and every person
+0x59 = 0; the Rust test uses the PeopleSprites.dat table (actions: the real Graphics actions file); `spec <cases> fake`
gives the old fake table (every animation: 8 directions x 6 frames). Pass
the game dir as an ABSOLUTE path (a relative one loads no data files).
"""
import random
import struct
import sys

ORD, GOAL, ITEM, ADDR, ANIM = 0x30000000, 0x30100000, 0x30200000, 0x30300000, 0x30400000
GANG = [0x12B3, 0x1316, 0x12F8, 0x130C]  # 0x1C gangsters
HOOD = [0x12B6, 0x12B7, 0x12B8, 0x12B9, 0x12BA, 0x12BB, 0x12BC, 0x12BD]  # 0x1D hoods
X, Y = 77, 92


def person(pid, dx=0, dy=0, sx=48, sy=48, d=0, d2=None, act=2, body=0, weapon=0, fists=30, knives=30, stealth=20, goal="-"):
    return "%x,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s,%s,%s,%s" % (pid, X + dx, Y + dy, sx, sy, d, d if d2 is None else d2, act, body,
                                                    weapon, fists, knives, stealth, goal)


def g(opp, phase=0, d=0, e=0, f=0, flags=0x3C00):
    return "%s/%d/%d/%d/%d/%x" % (opp, phase, d, e, f, flags)


def fl(face=0, stance=0, health=15, hit=0, front=0):
    return (face << 3) | (stance << 14) | (health << 10) | (hit << 9) | front


def gen():
    rng = random.Random(0x465330)
    out = []

    def add(name, call, people, who=0, sq=()):
        s = "%s call=%s who=%d seed=%x" % (name, call, who, rng.randrange(1 << 31))
        if sq:
            s += " sq=" + ",".join("%d:%d" % x for x in sq)
        for i, p in enumerate(people):
            s += " p%d=%s" % (i, p)
        out.append(s)

    # Melee_attack: p0 attacks p1 (p1 fights p0)
    a, b = HOOD[0], HOOD[1]
    for k in range(2):
        add("att_aside_%d" % k, "attack", [person(a, d=2 * k + 2, goal=g(1)), person(b, sx=60, d=6, goal=g(0, flags=fl(6)))])
    add("att_aside_d0", "attack", [person(a, d=0, goal=g(1)), person(b, sy=30, d=4, goal=g(0, flags=fl(4)))])
    for carry in (0, 4, 5, 11, 1, 9):
        for st in range(4):
            for k, (bd, bact) in enumerate([(5, 2), (1, 0x16)]):
                flags = fl(bd if st else 0, st)
                add("att_c%d_s%d_%d" % (carry, st, k), "attack",
                    [person(a, d=1 + 2 * k, body=carry, fists=rng.randrange(64), knives=rng.randrange(64), goal=g(1)),
                     person(b, sx=58 + 10 * k, sy=40, d=bd, act=bact, stealth=rng.randrange(64), goal=g(0, flags=flags))])
    for act in (0x16, 0x17, 0x1C, 0x12):
        for face in (0, 1, 3, 4, 6):
            add("att_down_%x_%d" % (act, face), "attack",
                [person(a, d=2, body=rng.choice((0, 4, 11)), fists=60, knives=60, goal=g(1)),
                 person(b, sx=70, d=face, act=act, stealth=0, goal=g(0, flags=fl(face, 2, health=rng.choice((1, 3)))))])
    for k in range(6):
        add("att_pistol_%d" % k, "attack",
            [person(a, d=3, body=rng.choice((0, 0, 11)), weapon=rng.choice((9, 10)), fists=63, knives=63, goal=g(1)),
             person(b, sx=55, d=rng.choice((3, 7)), stealth=0, goal=g(0, flags=fl(7, rng.choice((2, 3)), health=1)))])
    # Melee_receive: p1 receives p0's blow (p1's goal +8 = p0, attack type +0xD, hit bit 9)
    for k in range(28):
        t = k % 16
        bact = rng.choice((2, 2, 0x17, 0x16))
        hit = rng.randrange(2)
        bf = fl(rng.randrange(8), rng.randrange(4), health=rng.randrange(1, 16), hit=hit)
        af = fl(rng.randrange(8), rng.randrange(4)) | 2
        add("recv_%d_t%d" % (k, t), "receive",
            [person(a, d=af >> 3 & 7, goal=g(1, phase=2, d=t, flags=af)),
             person(b, sx=60, d=rng.randrange(8), d2=rng.randrange(8), act=bact, goal=g(0, phase=4, d=t, f=5, flags=bf))], who=1)
    add("recv_nogoal", "receive", [person(a), person(b, goal=g(0, phase=4, d=3, flags=fl(1, hit=1)))], who=1)
    # Melee_step_back: p0 steps back from p1
    for st in range(4):
        for face in ((0, 2, 5, 7) if st < 2 else (0, 1, 2, 3, 4, 5, 6, 7, 9)):
            add("back_s%d_f%d" % (st, face), "back",
                [person(a, d=rng.randrange(8), goal=g(1, flags=fl(rng.randrange(8)) | 2)),
                 person(b, sx=66, d=face, act=0x16 if st == 2 else 2, goal=g(0, flags=fl(face, st)))])
    add("back_nogoal", "back", [person(a, goal=g(1, flags=2)), person(b)])
    # Gangster_find_fight_partner (this = p0, a gangster): squad p1, p2; enemy p3 (hood of gangster p4), p5 (p4's)
    L, E = GANG[0], GANG[1]
    h1, h2, h3, h5 = HOOD[2], HOOD[3], HOOD[4], HOOD[5]
    sq = ((1, 0), (2, 0), (3, 4), (5, 4))
    variants = [
        ("leader_free", g(3), "-", "-", g(0), g("n")),
        ("leader_busy_member_free", g(3), "-", "-", g(0), g(1), g("n")),
        ("leader_busy_none_free", g(3), "-", "-", g(0), g(1), g(2)),
        ("via_member", "-", g(3), "-", g(1), g("n")),
        ("via_member2", "-", "-", g(3), g(2), g(0), g("n")),
        ("enemy_not_fighting", g(3), "-", "-", g(0), "-", g("n")),
        ("nobody", "-", "-", "-", g("n"), g("n")),
        ("opp_is_gangster", g(4), "-", "-", "-", g("n"), g("n")),
    ]
    for name, *goals in variants:
        goals = list(goals) + ["-"] * (6 - len(goals))
        ids = [L, h1, h2, h3, E, h5]
        add("partner_" + name, "partner", [person(ids[i], dx=i, goal=goals[i]) for i in range(6)], who=0, sq=sq)
    # run 21 piece E: the officers' handlers +0x5C (policeman 0x516450, detective 0x745E70, FBI agent 0x4255A0, FBI
    # leader 0x583400) on the close-combat codes from goals::melee_tick (p0 = the attacking hood, p1 the officer);
    # hood 0x6F1DD0 as a control. Officers: "-" = weapon / skills not written (other fields there).
    officers = [(0x10B6, 0x11, 2), (0x10BD, 0x11, 9), (0x10B5, 0x12, 0), (0x117C, 0x12, 1), (0x1246, 0x13, 9),
                (0x1247, 0x13, 2), (0x1265, 0x14, 0)]
    fns = {0x11: "516450", 0x12: "745e70", 0x13: "4255a0", 0x14: "583400", 0x1D: "6f1dd0"}
    for oid, cls, body in officers:
        for code in (0xD, 0x11, 0x12, 0x13):
            for k in range(2):
                t = rng.randrange(16)
                af = fl(rng.randrange(8), rng.randrange(4), hit=rng.randrange(2)) | 2
                og = "-"
                if k == 0:
                    og = g(0, phase=rng.choice((0, 3, 4, 6)), d=t, flags=fl(rng.randrange(8), rng.randrange(4), health=rng.randrange(1, 16)))
                add("msg_%x_%x_%x_%d" % (cls, oid, code, k), "msg",
                    [person(a, d=af >> 3 & 7, body=rng.choice((0, 4, 11)), goal=g(1, phase=2, d=t, flags=af)),
                     person(oid, sx=60, d=rng.randrange(8), body=body, weapon="-", fists="-", knives="-", stealth="-",
                            goal=og)], who=1)
                out[-1] += " code=%x fn=%s" % (code, fns[cls])
    for code in (0xD, 0x11):
        add("msg_1d_ctl_%x" % code, "msg",
            [person(a, d=3, goal=g(1, phase=2, d=5, flags=fl(3, 1, hit=1) | 2)),
             person(b, sx=60, d=7, goal=g(0, phase=3, d=5, flags=fl(7, 1, health=9)))], who=1)
        out[-1] += " code=%x fn=%s" % (code, fns[0x1D])
    # run 21 piece E: an accountant (0x1A, no car) attacks: +0xC4 / +0xB4 / +0xB0 are his tax-cut history bytes
    # 0x14 / 4 / 0, +0xAD byte 1 of his (null) car pointer ("-": not written)
    for k, acc in enumerate((0x155F, 0x1958, 0x1A82, 0x1B41) * 3):
        carry = (0, 4, 5, 11)[k % 4]
        pistol = k >= 8
        add("att_acc_%x_c%d_%d" % (acc, carry, k), "attack",
            [person(acc, d=1 + 2 * (k % 2), body=carry, weapon=rng.choice((9, 10)) if pistol else rng.randrange(256),
                    fists="-", knives=rng.randrange(256), stealth=rng.randrange(256), goal=g(1)),
             person(b, sx=58, sy=40, d=5, stealth=0 if pistol else rng.randrange(64),
                    goal=g(0, flags=fl(5, rng.choice((2, 3)) if pistol else 0, health=1 if pistol else 15)))])
    return "\n".join(out)


# run 35 M2: Person_start_goal 0x5D7110 on a hood with a fresh kind-13 goal in phase 7 (running into a close fight):
# the body set of `goals::melee_run_body` (+0xB8 bit 1, fists +0xAD vs knives +0xB4, +0x28 bit 0 a woman). b8= is the
# hood's whole +0xB8 dword as the emulator read it (readpre), with bit 1 as wanted.
START_HOODS = [0x12B3, 0x1316, 0x12BA, 0x12B7, 0x12BC]


def gen_start(b8=None):
    """call=start cases -> crates/sim/tests/melee_cases/start_cases.txt. b8: {id: +0xB8 dword} from a first run
    (readpre lines); None writes the probe cases only (no b8=)."""
    rng = random.Random(0x5D7110)
    out = []
    k = 0
    for h in START_HOODS:
        for fists, knives in ((40, 20), (20, 40), (30, 30)):
            for bit in (0, 1):
                for rep in range(2 if fists > knives and bit == 0 else 1):
                    s = "st_%d call=start who=0 seed=%x p0=%x,77,92,48,48,2,2,2,0,-,%d,%d,-,1/7/0/0/0/0 p1=1d50,77,92,60,48,6,6,2,0,-,-,-,-,-" % (
                        k, rng.randrange(1 << 31), h, fists, knives)
                    if b8 is not None:
                        s += " b8=%x" % ((b8[h] & ~2) | (bit << 1))
                    out.append(s)
                    k += 1
    return "\n".join(out)


def parse(line):
    p = line.split()
    return p[0], dict(a.split("=", 1) for a in p[1:])


def people(kv):
    out = []
    i = 0
    while "p%d" % i in kv:
        out.append(kv["p%d" % i].split(","))
        i += 1
    return out


def spec(path, fake=False):
    out = ["limit 120"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, kv = parse(line)
        ps = people(kv)
        out += ["case " + name]
        # the emulator has no sprite tables: a fake animation table (game +0x858) whose 256 animations all have 8
        # directions of 6 frames (+0x59 = 0 for everyone; the actions table is the real one)
        # (run 34 E: the default is the real table EmuSteps loads at game +0x858; "fake" gives the old one)
        dirs = ANIM + 0x1000
        if fake:
            out += ["fill #%x %s" % (ANIM, ("00000000" "08000000" + struct.pack("<I", dirs).hex()) * 256),
                    "fill #%x %s" % (dirs, ("00000000" + "06" + "00" * 11) * 8), "w g+858 #%x 4" % ANIM]
        for i, p in enumerate(ps):
            pid, x, y, sx, sy, d, d2, act, body, weapon, fists, knives, stealth, goal = p
            out += ["let p%d @%s" % (i, pid), "let o%d #%x" % (i, ORD + 0x1000 * i), "pre 568670 $o%d" % i,
                    "w $p%d+54 $o%d 4" % (i, i), "w #%x $p%d 4" % (ADDR + 4 * i, i), "readpre #%x 4" % (ADDR + 4 * i)]
            for off, v, n in ((4, x, 2), (6, y, 2), (8, sx, 1), (9, sy, 1), (0xE, d, 1), (0x10, d2, 1), (0x11, act, 1),
                              (0x58, body, 1), (0x59, 0, 1), (0xC4, weapon, 1), (0xAD, fists, 1), (0xB4, knives, 1), (0xB0, stealth, 1)):
                if v != "-":
                    out.append("w $p%d+%x %x %d" % (i, off, int(v), n))
        for i, p in enumerate(ps):
            goal = p[13]
            if goal == "-":
                continue
            opp, phase, d, e, f, flags = goal.split("/")
            ga = GOAL + 0x100 * i
            out += ["fill #%x %s" % (ga, "00" * 0x28), "w #%x d 1" % (ga + 5), "w #%x %x 1" % (ga + 0xC, int(phase)),
                    "w #%x %x 1" % (ga + 0xD, int(d)), "w #%x %x 1" % (ga + 0xE, int(e)), "w #%x %x 1" % (ga + 0xF, int(f)),
                    "w #%x %s 4" % (ga + 0x10, flags)]
            if opp != "n":
                out.append("w #%x $p%s 4" % (ga + 8, opp))
            out.append("pre 563080 $o%d+54 #%x" % (i, ga))
        if "g10" in kv:
            # run 35 M2: person g10 gets a kind-10 (vehicle) goal at the head (0x28 zero bytes, kind 0xA)
            i = int(kv["g10"])
            ga = GOAL + 0x100 * i + 0x80
            out += ["fill #%x %s" % (ga, "00" * 0x28), "w #%x a 1" % (ga + 5), "pre 563080 $o%d+54 #%x" % (i, ga)]
        if "g7" in kv:
            # run 35 M2: person g7 gets a kind-7 (scan) goal at the head (0x28 zero bytes, kind 7)
            i = int(kv["g7"])
            ga = GOAL + 0x100 * i + 0x80
            out += ["fill #%x %s" % (ga, "00" * 0x28), "w #%x 7 1" % (ga + 5), "pre 563080 $o%d+54 #%x" % (i, ga)]
        if "g4" in kv:
            # run 36 F: person g4=<i>:<dx>:<dy> gets a die goal (kind 4, step bytes +8 / +9 signed) at the head
            i, dx, dy = (int(v) for v in kv["g4"].split(":"))
            ga = GOAL + 0x100 * i + 0x80
            out += ["fill #%x %s" % (ga, "00" * 0x28), "w #%x 4 1" % (ga + 5), "w #%x %x 1" % (ga + 8, dx & 255),
                    "w #%x %x 1" % (ga + 9, dy & 255), "pre 563080 $o%d+54 #%x" % (i, ga)]
        if "g3" in kv:
            # run 36 H: person g3=<i>:<opp>:<phase> gets a shoot goal (kind 3, target +8 = person opp, phase +0xC)
            i, opp, ph = (int(v) for v in kv["g3"].split(":"))
            ga = GOAL + 0x100 * i + 0xC0
            out += ["fill #%x %s" % (ga, "00" * 0x28), "w #%x 3 1" % (ga + 5), "w #%x $p%d 4" % (ga + 8, opp),
                    "w #%x %x 1" % (ga + 0xC, ph), "pre 563080 $o%d+54 #%x" % (i, ga)]
        if "g6" in kv:
            # run 36 F3: person g6=<i>:<opp>:<phase> gets a tail goal (kind 6, GoalList_push_tail 0x565B00(target = person
            # opp, pos, kind 1, mode 4)) on his order (type +0x10 = 0xF, squad count +0x20 = ord=<n>); phase +0x1C;
            # tsub=<kind>:<b8>:<b9>[:<ticks>]: a head goal in the tail goal's sub list (+0xC pointer; kind 1:
            # GoalList_push_stop 0x565C30(mode b8, ticks), else a stop goal whose kind byte and step bytes +8 / +9 are overwritten)
            i, opp, ph = (int(v) for v in kv["g6"].split(":"))
            sub = "$o%d+5c*+c*" % i
            out += ["pre 565b00 $o%d+54 $p%d #%x 1 4" % (i, opp, 48 << 16 | 48), "w $o%d+10 f 1" % i,
                    "w $o%d+20 %x 4" % (i, int(kv.get("ord", "1"))), "w $o%d+5c*+1c %x 1" % (i, ph)]
            if "tsub" in kv:
                sk, sb8, sb9, *st = (int(v) for v in kv["tsub"].split(":"))
                if sk == 1:
                    out.append("pre 565c30 %s %x %x" % (sub, sb8, st[0] if st else 0x10))
                else:
                    # a stop goal (real Goal_ctor / heap block, so GoalList_clear can free it) whose kind and step bytes are set
                    out += ["pre 565c30 %s 0 0" % sub, "w %s+8*+5 %x 1" % (sub, sk), "w %s+8*+8 %x 1" % (sub, sb8 & 255),
                            "w %s+8*+9 %x 1" % (sub, sb9 & 255)]
            out += ["readpre $o%d+5c* 40" % i, "readpre %s 40" % sub, "goals sub%d %s 6" % (i, sub)]
        if "fa" in kv:
            # run 36 H: fa=<person>:<value>: his firearms skill +0xB3
            i, v = kv["fa"].split(":")
            out.append("w $p%s+b3 %x 1" % (i, int(v)))
        if "fr" in kv:
            # run 36 F: fr=<person>:<value>: his frame +0xF
            i, v = kv["fr"].split(":")
            out.append("w $p%s+f %x 1" % (i, int(v)))
        if "ctr" in kv:
            # run 35 M2: ctr=<person>:<value>: his tick counter +0x44
            i, v = kv["ctr"].split(":")
            out.append("w $p%s+44 %x 1" % (i, int(v)))
        if "car" in kv:
            # run 35 M2: car=<person>:<car id>:<+0x60 hex>: his +0x154 and the car's +0x60 (read again after)
            i, cid, f60 = kv["car"].split(":")
            out += ["w $p%s+154 @%s 4" % (i, cid), "w @%s+60 %s 4" % (cid, f60)]
        for s in kv.get("sq", "").split(",") if kv.get("sq") else []:
            m, l = s.split(":")
            out += ["w #%x $p%s 4" % (ITEM, m), "pre 435ed0 $p%s+114 #%x" % (l, ITEM), "w $p%s+bc $p%s 4" % (m, l)]
        who = int(kv["who"])
        if call_of(kv) == "start":
            out.append("readpre $p%d+b8 4" % who)
            if "b8" in kv:
                out.append("w $p%d+b8 %s 4" % (who, kv["b8"]))
        out.append("seed %s" % kv["seed"])
        call = kv["call"]
        if call == "partner":
            out += ["func 4e1260", "this $p%d" % who]
        elif call == "tick":
            out += ["func " + kv["fn"], "this $p%d" % who]
        elif call == "start":
            out += ["func 5d7110", "this $p%d" % who]
        elif call == "msg":
            out += ["func " + kv["fn"], "this $p%d" % who, "arg $p0", "arg #%s" % kv["code"]]
        else:
            fn = {"attack": "465330", "receive": "465c20", "back": "466240"}[call]
            out += ["func " + fn, "this g+6f70", "arg $p%d" % who, "arg #%x" % (GOAL + 0x100 * who + 8)]
        for i in range(len(ps)):
            out += ["read $p%d+4 14" % i, "read $p%d+58 2" % i, "goals p%d $p%d+54*+54 12" % (i, i)]
        if "hb" in kv:
            # run 36 H: hb=<person>: his gang's (+0x74) hostility bytes +0x18 (before and after)
            out += ["readpre $p%s+74*+18 4" % kv["hb"], "read $p%s+74*+18 4" % kv["hb"], "read $p%s+74 4" % kv["hb"],
                    "readpre $p%s+24 4" % kv["hb"], "readpre $p%s+84 4" % kv["who"]]
        if call == "partner":
            out.append("read $eax+40 4")
        if "car" in kv:
            out.append("read @%s+60 4" % kv["car"].split(":")[1])
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "goals ", "goal ", "error ", "pre-call")):
            out.append(line)
    return "\n".join(out)


def gen_park():
    """run 35 M2: Gangster_on_message 0x4C9A60 codes 3 / 4 while he rides (a kind-10 head goal): armed and not
    arrested, his car +0x154 parks (Vehicle_park 0x615730; the free car 0x811 has no way-points, so the park only
    clears +0x60 bit 6) -> crates/sim/tests/melee_cases/park_cases.txt."""
    rng = random.Random(0x4C9C9F)
    out = []
    k = 0
    # 0x1316 runs a business (+0x150 bit 0: every message ignored); 0x12B3 (0x1C) and 0x19D1 (0x1F) do not
    for me in (0x12B3, 0x19D1):
      for code in (3, 4):
        for weapon in (1, 0):
            for g10 in (True, False):
                s = "pk_%d call=msg fn=4c9a60 code=%x who=1 seed=%x p0=1d50,77,92,60,48,6,6,2,0,-,-,-,-,- p1=%x,77,92,48,48,2,2,2,0,%d,-,-,-,- car=1:811:40" % (
                    k, code, rng.randrange(1 << 31), me, weapon)
                if g10:
                    s += " g10=1"
                out.append(s)
                k += 1
    return "\n".join(out)


def gen_scan():
    """run 35 M2: Hood_tick 0x6F22D0 (0x1D) / Hood1C_tick 0x4C3DD0 (0x1C / 0x1F) with a scan goal (kind 7) at the
    head, tick counters on and off the look schedules (slot +0x48 + Hood_look every 32 ticks, slot +0x58)
    -> crates/sim/tests/melee_cases/scan_cases.txt."""
    rng = random.Random(0x6F6E20)
    out = []
    k = 0
    for who, fn in ((0x1D50, "6f22d0"), (0x1C46, "6f22d0"), (0x12B3, "4c3dd0"), (0x19D1, "4c3dd0")):
        for ctr in (0, 8, 24, 32, 5, 0x80):
            out.append("sc_%d call=tick fn=%s who=0 seed=%x p0=%x,86,92,48,48,2,2,2,0,-,-,-,-,- g7=0 ctr=0:%d" % (
                k, fn, rng.randrange(1 << 31), who, ctr))
            k += 1
    return "\n".join(out)


def gen_off():
    """run 36 F: the die goal (kind 4) of an officer in his whole tick, Person11_tick 0x516A70 (policemen 0x11) /
    Person13_tick 0x425A90 (agents 0x13): the fall slides him along the goal's (dx, dy) by the animation's step x the
    game speed (frame += speed, counter + 1) -> crates/sim/tests/melee_cases/off_cases.txt."""
    rng = random.Random(0x516A70)
    out = []
    k = 0
    for who, fn in ((0x10B6, "516a70"), (0x11D0, "516a70"), (0x1246, "425a90"), (0x1247, "425a90")):
        for _ in range(12):
            dx, dy = rng.choice([(1, 0), (0, -1), (-1, 1), (1, 1), (-1, 0), (0, 2), (2, -1)])
            out.append("of_%d call=tick fn=%s who=0 seed=%x p0=%s g4=0:%d:%d fr=0:%d ctr=0:%d" % (
                k, fn, rng.randrange(1 << 31),
                person(who, dy=-2, d=rng.randrange(8), act=rng.choice((2, 0x16)), fists="-", knives="-", stealth="-", weapon="-"),
                dx, dy, rng.choice((0, 1, 2, 3, 4)), rng.randrange(0, 200)))
            k += 1
    return "\n".join(out)


def gen_shoot():
    """run 36 H: Hood_tick 0x6F22D0 of a 0x1D hood with a shoot goal (kind 3) in phase 3 at the frame that wraps to 0
    (fr = 250): the shot (fire) and, on a hit of a living gang member, Person_set_attitude_hit 0x6DF6E0(our gang, 0x21)
    on the target's gang +0x74 -> crates/sim/tests/melee_cases/shoot_cases.txt (hb = the target's gang hostility)."""
    rng = random.Random(0x6F2BCC)
    out = []
    k = 0
    # the 0x1D hoods 0x12B6 / 0x1C46 have gang byte 0xF (+0x84 & 0x1F: the hostility add is a no-op) and the 0x1D hoods
    # no +0x74; sh_24..: gangster 0x12B3 / lieutenant 0x19D1 (gang 1, Hood1C_tick 0x4C3DD0) shooting gang-0 gangsters
    for who, fn, tgts in ((0x12B6, "6f22d0", (0x1316, 0x12B3, 0x12F8, 0x130C)), (0x1C46, "6f22d0", (0x1316, 0x12B3, 0x12F8, 0x130C)),
                          (0x12B3, "4c3dd0", (0x1316, 0x12F8, 0x130C)), (0x19D1, "4c3dd0", (0x1316, 0x12F8, 0x130C))):
        for tgt in tgts:
            for _ in range(3 if fn == "6f22d0" else 4):
                fa = rng.choice((0x60, 0xA0, 0xFF))
                out.append("sh_%d call=tick fn=%s who=0 seed=%x p0=%s p1=%s g3=0:1:3 fa=0:%d fr=0:250 ctr=0:%d hb=1" % (
                    k, fn, rng.randrange(1 << 31), person(who, d=rng.randrange(8), weapon=rng.choice((1, 2)), fists="-", knives="-", stealth="-"),
                    person(tgt, dx=rng.choice((1, 2, 3)), dy=rng.choice((-1, 0, 1)), fists="-", knives="-", stealth="-", weapon="-"),
                    fa, rng.choice((1, 3, 5))))
                k += 1
    return "\n".join(out)


def gen_tail():
    """run 36 F3: the tail goal on foot (`tail_foot` 0x5DF4C0, phase 4, kind 1 "keep close"; the squad_settled slot +0xF4
    0x4E2550 is its only caller) in the whole tick of a gangster / lieutenant (Hood1C_tick 0x4C3DD0): his tail goal
    (target = p1, phase 4, order count +0x20 >= 1 so he is "close") with a head goal in its sub list (stop / walk /
    other kind), the target 0..3 tiles off, him and 0..3 squad members on street / pavement / building tiles
    -> crates/sim/tests/melee_cases/tail_cases.txt"""
    rng = random.Random(0x5DF4C0)
    street = [(77, 90), (86, 90), (71, 97), (77, 91), (86, 91), (78, 90), (85, 90)]
    build = [(76, 76), (77, 76), (78, 87), (77, 86), (87, 81)]
    members = [0x12B6, 0x12B7, 0x12B8, 0x12B9, 0x1D50, 0x1E4A]
    out = []
    k = 0
    for who in (0x12B3, 0x1316, 0x19D1, 0x12B3, 0x1316, 0x19D1):
        for _ in range(12):
            bias = rng.choice([0.0, 0.5, 1.0])
            mx, my = rng.choice(build if rng.random() < bias else street)
            dtx, dty = rng.choice((0, 1, 1, 2, 3)), rng.choice((-1, 0, 1, 0))
            sub = rng.choice(["1:1:0", "1:0:0", "2:1:0", "2:-1:1", "2:0:-1", "2:0:0", "5:0:0", "7:0:0", "-"])
            sq = rng.sample(members, rng.choice((0, 1, 2, 3)))
            ps = [person(who, dx=mx - X, dy=my - Y, sx=rng.randrange(96), sy=rng.randrange(96), d=rng.randrange(8), weapon="-", fists="-",
                         knives="-", stealth="-"),
                  person(0x12F8, dx=mx - X + dtx, dy=my - Y + dty, sx=rng.randrange(96), sy=rng.randrange(96), weapon="-", fists="-",
                         knives="-", stealth="-")]
            for m in sq:
                ax, ay = rng.choice(build if rng.random() < bias else street)
                ps.append(person(m, dx=ax - X, dy=ay - Y, sx=rng.randrange(96), sy=rng.randrange(96), weapon="-", fists="-", knives="-",
                                 stealth="-"))
            line = "tl_%d call=tick fn=4c3dd0 who=0 seed=%x" % (k, rng.randrange(1 << 31))
            for i, p in enumerate(ps):
                line += " p%d=%s" % (i, p)
            line += " g6=0:1:4 ord=%d ctr=0:%d" % (rng.choice((1, 2, 5)), rng.choice((1, 3, 5)))
            if sub != "-":
                line += " tsub=" + sub
            if sq:
                line += " sq=" + ",".join("%d:0" % (2 + j) for j in range(len(sq)))
            out.append(line)
            k += 1
    return "\n".join(out)


def call_of(kv):
    return kv["call"]


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gen":
        print(gen())
    elif cmd == "genscan":
        print(gen_scan())
    elif cmd == "genoff":
        print(gen_off())
    elif cmd == "genshoot":
        print(gen_shoot())
    elif cmd == "gentail":
        print(gen_tail())
    elif cmd == "genpark":
        print(gen_park())
    elif cmd == "genstart":
        # genstart [<probe cases> <emu output of the probe run>]: each hood's +0xB8 dword from the "pre $p0+b8"
        # line printed before its case's "case" line
        b8 = None
        if len(sys.argv) > 3:
            hood = {parse(l)[0]: int(parse(l)[1]["p0"].split(",")[0], 16) for l in open(sys.argv[2]) if l.strip()}
            b8, last = {}, None
            for line in open(sys.argv[3], encoding="utf-8", errors="replace"):
                line = line.strip()
                if line.startswith("pre $p0+b8 = "):
                    v = [int(x) for x in line.split("=")[1].split()]
                    last = v[0] | v[1] << 8 | v[2] << 16 | v[3] << 24
                elif line.startswith("case ") and last is not None:
                    b8.setdefault(hood[line.split()[1]], last)
                    last = None
        print(gen_start(b8))
    elif cmd == "spec":
        print(spec(sys.argv[2], "fake" in sys.argv[3:]))
    elif cmd == "golden":
        print(golden(sys.argv[2]))
