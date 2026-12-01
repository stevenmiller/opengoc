# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator golden for Squad_enter_building 0x665A90 (EmuMap.java oracle; helper "sqfight").

    python -I tools/sqentercase.py spec <spec.txt> <dir> -> write the EmuMap spec (run it with ghidra.ps1 yourself)
    python -I tools/sqentercase.py cases <emumap output> -> print the case file (crates/sim/tests/squad_enter_cases)

Fake memory: the map is a 1 x 1 block of building tiles (tools/mapcase.py image at 0x21000000 = `this`, also the
game global 0x7C0024); the fight tile (2, 2) is kind 10 (vtable 0x7801B0) or kind 2 (vtable 0x781600, +0x54 type,
+0x56 second spot); tile +0x20 = object list head, objects linked by +0x14, controller +0x2C.
Persons at 0x21200000 + k * 0x200: vtable (fake, slot +0x30 = a few x86 bytes that set the life bits +0x24 to state 1,
or to state 3 for 'R' persons), +4 x / +6 y, +0xA class, +0x18 + g hostility, +0x1C + g fear, +0x24 life bits,
+0x40 id, +0x54 order (+0x10 type), +0x71 police defence, +0x74 gang, +0x84 gang byte, +0x88 partner, +0x94 (0x14) /
+0x98 (0x12) member lists, +0xB0 stealth, +0xB3 firearms, +0x114 hood list (nodes data / next / prev at 0x21300000).
Gangs at 0x21400000 + i * 0x800: +0x4BB + g stance, +0x54C BitGrid (data, w 8, h 8). Game_object_by_id 0x664E30 is
stubbed to return the replacement person (case field `repl`). Output per case: draws, seed after, life bits of
every person, the sound list +0x184. Run 29 H: game +0x858 points at the fake animation table of tools/animtable.py.
Run 32 B: `spec <out> <dir>` with the output dir of
`tools\ghidra.ps1 -Proj 16 EmuSprites.java re\original <dir>\sprites.txt <dir>\arena.bin` loads the real sprite
tables instead (the arena image at 0x40000000, game +0x858 / +0x940 pointing into it); the golden is made that way.
"""
import os
import random
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import animtable  # noqa: E402
import mapcase as mc  # noqa: E402

PERS, NODES, GANGS, ORDER, POS, VT = 0x21200000, 0x21300000, 0x21400000, 0x21500000, 0x21500100, 0x21600000
DIE1, DIE3 = VT + 0x100, VT + 0x140
TILE = (2, 2)


def tile_addr(x, y):
    return mc.TILES + (y * 5 + x) * 0x80


# A case: dict(name, seed, g, order (type or None), lpos (x, y), kind (10 or 2), b54, spot2 (x, y), ctrl (gang or
# None), people [dict(cls, life, gang, gref, partner, stealth, fire, defence, host, fear, tile (x, y) or None,
# hoods [k], members [k], R)], gangs [(stances[4], area)], repl (person k or None)).
# Person 0 is the leader (class 0x1C); his hoods are people[0]["hoods"].
def P(cls, tile=None, life=0, gang=0, gref=None, partner=0, stealth=0x20, fire=0x30, defence=0x30, host=0x80, fear=0,
      hoods=(), members=(), R=False):
    return dict(cls=cls, life=life, gang=gang, gref=gref, partner=partner, stealth=stealth, fire=fire, defence=defence,
                host=host, fear=fear, tile=tile, hoods=list(hoods), members=list(members), R=R)


def C(name, people, seed=0x3039, g=1, order=0x14, lpos=(7, 7), kind=10, b54=0, spot2=(1, 1), ctrl=None, gangs=(),
      repl=None, chain=None):
    return dict(name=name, seed=seed, g=g, order=order, lpos=lpos, kind=kind, b54=b54, spot2=spot2, ctrl=ctrl,
                people=people, gangs=list(gangs), repl=repl, chain=chain)


T = TILE


def hand_cases():
    cs = []
    lead = lambda **kw: P(0x1C, gang=1, **kw)  # noqa: E731
    cs.append(C("controlled", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T)], ctrl=1))
    cs.append(C("ctrl_other", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T)], ctrl=2))
    cs.append(C("police_viol", [lead(hoods=[1, 2]), P(0x1D, gang=1, fire=0x50), P(0x1D, gang=1, stealth=0x40),
                                P(0x11, T, defence=0x60), P(0x11, T, partner=1), P(0x13, T, defence=0x10),
                                P(0x11, T, life=0x08000000)]))
    cs.append(C("police_calm", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T), P(0x13, T)], order=0x10))
    cs.append(C("no_order", [lead(hoods=[1]), P(0x1D, gang=1), P(0x1F, T, gang=2, host=0xFF)], order=None))
    cs.append(C("detectives", [lead(hoods=[1, 2, 3]), P(0x1D, gang=1), P(0x1D, gang=1), P(0x1D, gang=1),
                               P(0x12, T, members=[5, 6]), P(0x11), P(0x11, life=0x08000000),
                               P(0x14, T, members=[8]), P(0x13)], seed=77))
    cs.append(C("same_gang", [lead(hoods=[1]), P(0x1D, gang=1), P(0x1C, T, gang=1, gref=1, hoods=[3]), P(0x1D, gang=1)],
                gangs=[([0] * 4, 0), ([4] * 4, 1)]))
    # attitude = (host - fear + 256) >> 1: host 0x00 -> 128, 0x64 -> 178, 0x92 -> 201, 0x91 -> 200, 0xE0 -> 240, 0xE2 -> 241
    for st in range(5):
        for area in (0, 1):
            for host in (0x00, 0x64, 0x91, 0x92, 0xE0, 0xE2):
                cs.append(C("stance%d_%d_%02x" % (st, area, host),
                            [lead(hoods=[1]), P(0x1D, gang=1), P(0x1C, T, gang=2, gref=0, host=host, hoods=[3]),
                             P(0x1D, gang=2), P(0x1D, T, gang=2, gref=0, host=host)],
                            order=0x10, gangs=[([0, st, 0, 0], area)], seed=st * 10 + area + host))
    for cls in (0x1C, 0x1D, 0x1F):
        for host in (0x91, 0x92, 0xFF):
            cs.append(C("nogang_%x_%02x" % (cls, host), [lead(hoods=[1]), P(0x1D, gang=1), P(cls, T, gang=3, host=host)],
                        order=0x10))
    cs.append(C("fear", [lead(hoods=[1]), P(0x1D, gang=1), P(0x1F, T, gang=2, host=0xFF, fear=0x40)], order=0x10))
    cs.append(C("kind2", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T), P(0x11, (1, 1))], kind=2, b54=3))
    cs.append(C("kind2_10", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T), P(0x11, (1, 1))], kind=2, b54=10))
    cs.append(C("kind2_offmap", [lead(hoods=[1]), P(0x1D, gang=1), P(0x11, T)], kind=2, b54=1, spot2=(40, 1)))
    cs.append(C("dead_hood", [lead(hoods=[1, 2]), P(0x1D, gang=1, life=0x08000000, stealth=0xFF), P(0x1D, gang=1),
                              P(0x11, T)]))
    cs.append(C("weak_leader", [lead(hoods=[], fire=0), P(0x11, T, defence=0xFF), P(0x11, T, defence=0xFF)]))
    cs.append(C("replaced", [lead(hoods=[1, 2]), P(0x1D, gang=1, R=True, fire=0), P(0x1D, gang=1, fire=0),
                             P(0x11, T, defence=0xFF), P(0x1D, gang=1, fire=0)], repl=4))
    cs.append(C("chain_att", [lead(hoods=[1, 2], fire=0), P(0x1D, gang=1, fire=0), P(0x1D, gang=1, fire=0),
                              P(0x11, T, defence=0xFF), P(0x1D, gang=1, fire=0x7F)], repl=4, chain=2))
    cs.append(C("chain_def", [lead(hoods=[1], fire=0xFF), P(0x1D, gang=1, fire=0xFF),
                              P(0x1F, T, gang=2, host=0xFF, fire=0, hoods=[3]), P(0x1D, gang=2, fire=0),
                              P(0x1C, gang=2, fire=0)], order=0x10, repl=4, chain=3))
    cs.append(C("chain_nohood", [lead(hoods=[1], fire=0xFF), P(0x1D, gang=1, fire=0xFF),
                                 P(0x1F, T, gang=2, host=0xFF, fire=0, hoods=[3]), P(0x1D, gang=2, fire=0),
                                 P(0x11, fire=0)], order=0x10, repl=4, chain=3))
    cs.append(C("replaced_def", [lead(hoods=[1], fire=0xFF), P(0x1D, gang=1, fire=0xFF),
                                 P(0x1F, T, gang=2, host=0xFF, R=True, defence=0, fire=0), P(0x1D, gang=2)],
                order=0x10, repl=3))
    return cs


def rnd_cases(n):
    rng = random.Random(0x665A90)
    cs = []
    for k in range(n):
        g = rng.randint(0, 3)
        people = []
        nh = rng.randint(0, 3)
        people.append(P(0x1C, gang=g, stealth=rng.randint(0, 0x60), fire=rng.randint(0, 0x80), hoods=list(range(1, nh + 1))))
        for _ in range(nh):
            people.append(P(rng.choice([0x1D, 0x1D, 0x1E]), gang=g, stealth=rng.randint(0, 0x60), fire=rng.randint(0, 0x80),
                            life=rng.choice([0, 0, 0, 0x08000000])))
        gangs = [([rng.randint(0, 4) for _ in range(4)], rng.randint(0, 1)) for _ in range(2)]
        nd = rng.randint(0, 6)
        for _ in range(nd):
            cls = rng.choice([0x10, 0x11, 0x12, 0x13, 0x14, 0x1C, 0x1D, 0x1F, 0x1F])
            tile = rng.choice([T, T, T, (1, 1)])
            og = rng.choice([x for x in range(4) if x != g] + [g])
            p = P(cls, tile, life=rng.choice([0, 0, 0, 0, 0x08000000]), gang=og,
                  gref=rng.choice([None, 0, 1]) if cls >= 0x1C else None, partner=rng.choice([0, 0, 1]),
                  fire=rng.randint(0, 0x80), defence=rng.randint(0, 0x80), host=rng.randint(0, 255), fear=rng.randint(0, 0x60))
            people.append(p)
            if cls in (0x12, 0x14, 0x1C, 0x1F):
                for _ in range(rng.randint(0, 2)):
                    mcls = 0x11 if cls < 0x1C else 0x1D
                    people.append(P(mcls, None, life=rng.choice([0, 0, 0x08000000]), gang=og, fire=rng.randint(0, 0x80),
                                    defence=rng.randint(0, 0x80)))
                    (p["members"] if cls < 0x1C else p["hoods"]).append(len(people) - 1)
        cs.append(C("rnd%d" % k, people, seed=rng.randrange(1 << 32), g=g,
                    order=rng.choice([None, 0x10, 0x14, 0x15, 0x16, 0x18, 0x1C, 0x1D]),
                    lpos=(rng.randint(0, 24), rng.randint(0, 24)), kind=rng.choice([10, 10, 2]),
                    b54=rng.choice([1, 10]), ctrl=rng.choice([None, None, None, g, (g + 1) % 4]), gangs=gangs))
    return cs


def all_cases():
    return hand_cases() + rnd_cases(40)


def spec_lines(c, tmp):
    lines = ["case " + c["name"], "func 665a90", "seed %x" % c["seed"]]
    mp = os.path.join(tmp, "map.txt")
    if not os.path.exists(mp):
        open(mp, "w").write("size 1 1\n")
    img = bytearray(mc.image(mc.parse_map(mp)))

    def put(addr, fmt, *v):
        struct.pack_into("<" + fmt, img, addr - mc.GAME, *v)
    ta = tile_addr(*TILE)
    if c["kind"] == 2:
        put(ta, "I", 0x781600)
        img[ta + 7 - mc.GAME] = 2
        img[ta + 0x54 - mc.GAME] = c["b54"]
        put(ta + 0x56, "hhbb", c["spot2"][0], c["spot2"][1], 0, 0)
    ip = os.path.join(tmp, c["name"] + ".bin")
    w = []

    def W(a, v, s=4):
        w.append("w %x %x %d" % (a, v & 0xFFFFFFFF, s))
    # die code: OR dword [ecx+0x24], imm32; RET
    for addr, bits in ((DIE1, 0x08000000), (DIE3, 0x18000000)):
        code = bytes([0x81, 0x49, 0x24]) + struct.pack("<I", bits)
        if c["chain"] is not None:
            # chain=k: every death also sets person k to life state 3 (OR dword [abs], 0x18000000)
            code += bytes([0x81, 0x0D]) + struct.pack("<II", PERS + c["chain"] * 0x200 + 0x24, 0x18000000)
        code += bytes([0xC3])
        for i, b in enumerate(code):
            W(addr + i, b, 1)
    W(VT + 0x30, DIE1)
    W(VT + 0x80 + 0x30, DIE3)
    nodes = [0]

    def lst(head_addr, items):
        prev = 0
        first = 0
        for it in items:
            nd = NODES + nodes[0] * 0x10
            nodes[0] += 1
            W(nd, PERS + it * 0x200)
            if prev:
                W(prev + 4, nd)
                W(nd + 8, prev)
            else:
                first = nd
            prev = nd
        if first:
            W(head_addr, first)
            W(head_addr + 4, prev)
    on_tile = {}
    for k, p in enumerate(c["people"]):
        a = PERS + k * 0x200
        W(a, VT + (0x80 if p["R"] else 0))
        if k == 0:
            W(a + 4, c["lpos"][0], 2)
            W(a + 6, c["lpos"][1], 2)
        W(a + 0xA, p["cls"], 1)
        for gg in range(4):
            W(a + 0x18 + gg, p["host"], 1)
            W(a + 0x1C + gg, p["fear"], 1)
        if p["life"]:
            W(a + 0x24, p["life"])
        W(a + 0x40, 1000 + k)
        W(a + 0x71, p["defence"], 1)
        if p["gref"] is not None:
            W(a + 0x74, GANGS + p["gref"] * 0x800)
        W(a + 0x84, p["gang"])
        if p["partner"]:
            W(a + 0x88, PERS + 0x7000)
        W(a + 0xB0, p["stealth"], 1)
        W(a + 0xB3, p["fire"], 1)
        if p["members"]:
            lst(a + (0x98 if p["cls"] == 0x12 else 0x94), p["members"])
        if p["hoods"]:
            lst(a + 0x114, p["hoods"])
        if p["tile"]:
            on_tile.setdefault(p["tile"], []).append(k)
    for t, ks in on_tile.items():
        if not (0 <= t[0] < 5 and 0 <= t[1] < 5):
            continue
        W(tile_addr(*t) + 0x20, PERS + ks[0] * 0x200)
        for a_, b_ in zip(ks, ks[1:]):
            W(PERS + a_ * 0x200 + 0x14, PERS + b_ * 0x200)
    if c["ctrl"] is not None:
        # a controlling hood (class 0x1C) of gang ctrl, not on the tile
        W(PERS + 0x7800 + 0xA, 0x1C, 1)
        W(PERS + 0x7800 + 0x84, c["ctrl"])
        put(ta + 0x2C, "I", PERS + 0x7800)
    for i, (st, area) in enumerate(c["gangs"]):
        ga = GANGS + i * 0x800
        for gg in range(4):
            W(ga + 0x4BB + gg, st[gg], 1)
        W(ga + 0x54C, ga + 0x700)
        W(ga + 0x550, 8)
        W(ga + 0x554, 8)
        bx, by = c["lpos"][0] // 5, c["lpos"][1] // 5
        if area:
            cell = by * 8 + bx
            W(ga + 0x700 + (cell >> 3), 0x80 >> (cell & 7), 1)
    if c["order"] is not None:
        W(PERS + 0x54, ORDER)
        W(ORDER + 0x10, c["order"], 1)
    W(POS, TILE[0], 2)
    W(POS + 2, TILE[1], 2)
    W(POS + 4, 0x1E, 1)
    W(POS + 5, 0x22, 1)
    if SPRITES:
        # run 32 B: the real sprite tables as the game loads them (EmuSprites.java arena image at 0x40000000)
        put(mc.GAME + 0x858, "I", SPRITES[1])
        put(mc.GAME + 0x940, "I", SPRITES[2])
        tables = ["load %x %s" % (ARENA, SPRITES[0])]
    else:
        # run 29 H: the fake people animation table (tools/animtable.py) at game +0x858
        put(mc.GAME + 0x858, "I", animtable.ANIM)
        ap = os.path.join(tmp, "anim.bin")
        if not os.path.exists(ap):
            open(ap, "wb").write(animtable.image())
        tables = ["load %x %s" % (animtable.ANIM, ap)]
    open(ip, "wb").write(img)
    lines += ["load %x %s" % (mc.GAME, ip)] + tables + ["w 7c0024 %x 4" % mc.GAME] + w
    lines.append("stub 664e30:4:%x" % (PERS + c["repl"] * 0x200 if c["repl"] is not None else 0))
    lines += ["this %x" % mc.GAME, "arg %x" % PERS, "arg %x" % POS, "read 9008e4 4"]
    for k in range(len(c["people"])):
        lines.append("read %x 4" % (PERS + k * 0x200 + 0x24))
    lines += ["read %x 16" % (mc.GAME + 0x184), "end"]
    return lines


def spec(out):
    tmp = tempfile.mkdtemp(prefix="sqenter")
    lines = ["maxsec 60"]
    for c in all_cases():
        lines += spec_lines(c, tmp)
    open(out, "w").write("\n".join(lines) + "\n")


def fmt_person(k, p):
    t = "-" if p["tile"] is None else "%d,%d" % p["tile"]
    gr = "-" if p["gref"] is None else str(p["gref"])
    lst_ = lambda v: ",".join(map(str, v)) or "-"  # noqa: E731
    return "p %d cls=%x life=%d gang=%d gref=%s partner=%d stealth=%d fire=%d def=%d host=%d fear=%d tile=%s " \
           "hoods=%s members=%s R=%d" % (k, p["cls"], p["life"] >> 27, p["gang"], gr, p["partner"], p["stealth"],
                                          p["fire"], p["defence"], p["host"], p["fear"], t, lst_(p["hoods"]),
                                          lst_(p["members"]), int(p["R"]))


def cases(outfile):
    res = {}
    cur = None
    for l in open(outfile, encoding="utf-8-sig", errors="replace"):
        l = l.strip().lstrip("\ufeff")
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"ok": False, "draws": 0, "reads": []}
        elif cur and l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif cur and l.startswith("returned"):
            res[cur]["ok"] = "true" in l
        elif cur and l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
    print("# Squad_enter_building 0x665A90 emulator golden (python -I tools/sqentercase.py; EmuMap.java)")
    for c in all_cases():
        r = res.get(c["name"])
        if not r or not r["ok"]:
            print("# %s: NO RESULT" % c["name"])
            continue
        rd = r["reads"]
        seed = struct.unpack("<I", rd[0])[0]
        lifes = [struct.unpack("<I", x)[0] >> 27 for x in rd[1:1 + len(c["people"])]]
        snd = rd[1 + len(c["people"])]
        head = struct.unpack("<I", snd[:4])[0]
        print("case %s seed=%x g=%d order=%s lpos=%d,%d kind=%d b54=%d spot2=%d,%d ctrl=%s gangs=%s repl=%s" % (
            c["name"], c["seed"], c["g"], "-" if c["order"] is None else "%x" % c["order"], c["lpos"][0], c["lpos"][1],
            c["kind"], c["b54"], c["spot2"][0], c["spot2"][1], "-" if c["ctrl"] is None else c["ctrl"],
            ";".join("%s/%d" % (",".join(map(str, s)), a) for s, a in c["gangs"]) or "-",
            "-" if c["repl"] is None else c["repl"]) + ("" if c["chain"] is None else " chain=%d" % c["chain"]))
        for k, p in enumerate(c["people"]):
            print(fmt_person(k, p))
        print("want draws=%d seed=%x life=%s burst=%d" % (r["draws"], seed, ",".join(map(str, lifes)), int(head != 0)))


# run 32 B: (arena image, people table +0x858, vehicle table +0x940) from EmuSprites.java, or None (fake table)
ARENA = 0x40000000
SPRITES = None


def load_sprites(d):
    """EmuSprites.java output dir: arena.bin and sprites.txt (its "# people +0x858 = <hex>" / "# vehicles" lines)."""
    ptr = {}
    for line in open(os.path.join(d, "sprites.txt")):
        if line.startswith("# people") or line.startswith("# vehicles"):
            ptr[line.split()[1]] = int(line.split("=")[1].split(",")[0], 16)
    return os.path.join(d, "arena.bin"), ptr["people"], ptr["vehicles"]


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        if len(sys.argv) > 3:
            SPRITES = load_sprites(sys.argv[3])
        spec(sys.argv[2])
    else:
        cases(sys.argv[2])
