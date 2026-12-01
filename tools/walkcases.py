# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for the walk goal's quarter rules (sim::tick::people::walk_rules, docs/systems/behaviour.md 12).

    python -I tools/walkcases.py spec <out dir>             write <out dir>/walk.spec (+ map images, sine table)
    python -I tools/walkcases.py gold <EmuMap output>       print crates/sim/src/tick/walk_maps/golden.txt

Run:  tools\\ghidra.ps1 -Proj 4 EmuMap.java <repo>\\re\\original <out dir>\\walk.spec > out.txt

Maps: crates/sim/src/tick/walk_maps/kerb*.txt (made by the generator at the bottom of this file's history; plain
sim::map::Map::from_spec text), loaded as real map images (tools/mapcase.py layout: real street / building tile
vtables, Map_tile_at real).
Cases:
  kerb   Walk_kerb_busy 0x5DC8C0(side, &pos, &dest)                       -> ret
  aside  Civilian_step_aside 0x5DDB80 (this = person with a walk goal)    -> draws, person, goals
  act    Civilian_maybe_act 0x5DDDC0 (this = person with a walk goal)     -> draws, person, goals
Person image as tools/goalcases.py (anim table: 16 directions x 8 frames, Sprite_anim_index stubbed to 3, the real
Person_start_goal at slot +0x80, the goal pool 0x79D598 seeded with free records).
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goalcases as gc  # noqa: E402
import mapcase as mc  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPS = ["crates/sim/src/tick/walk_maps/kerb%d.txt" % i for i in range(3)]
POOL = 0x23600000
LIST = gc.ORDER + 0x54


def w(out, addr, val, size):
    gc.w(out, addr, val, size)


def rand_seq(seed, n):
    s = seed
    v = []
    for _ in range(n):
        s = (s * 214013 + 2531011) & 0xFFFFFFFF
        v.append((s >> 16) & 0x7FFF)
    return v


def find_seed(rng, pred):
    while True:
        s = rng.randrange(1 << 32)
        if pred(rand_seq(s, 4)):
            return s


CASES = []  # dicts


def street_tiles(m):
    out = []
    for y, toks in m["rows"].items():
        for x, t in enumerate(toks):
            if not t.startswith("#"):
                out.append((x, y))
    return sorted(out)


def define():
    rng = random.Random(0x5DDDC0)
    for mi, mf in enumerate(MAPS):
        m = mc.parse_map(mf)
        st = street_tiles(m)
        for k in range(30):
            x, y = rng.choice(st)
            side = rng.randrange(4)
            p = (x, y, rng.randrange(96), rng.randrange(96))
            if rng.random() < 0.5:
                dx, dy = [(0, -1), (1, 0), (0, 1), (-1, 0)][side]
                n = rng.randrange(1, 9)
                d = (x + dx * n, y + dy * n, 48, 48)
            else:
                d = (rng.randrange(15), rng.randrange(15), 48, 48)
            CASES.append(dict(kind="kerb", name="kerb%d_%d" % (mi, k), map=mf, side=side, pos=p, dest=d))
    # step aside: seeds with rand & 0x7F == 0 (both parities of the second draw) and others
    for k in range(6):
        if k < 4:
            seed = find_seed(rng, lambda v, k=k: v[0] & 0x7F == 0 and (v[1] & 1) == (k & 1))
        else:
            seed = rng.randrange(1 << 32)
        flags = 0x80 if k == 3 else 0
        CASES.append(dict(kind="aside", name="aside%d" % k, map=MAPS[0], seed=seed,
                          person=dict(x=5, y=9, sx=40, sy=50, flags=flags, counter=0x20), cls=0x10))
    # maybe act: every first-draw class 0..31, positions on the block edges / inside
    spots = [(5, 9), (4, 5), (0, 5), (5, 0), (9, 5), (5, 5), (8, 7), (7, 8), (6, 6), (5, 11), (7, 13), (11, 13), (8, 5), (5, 8)]
    n = 0
    for sub in range(32):
        for rep in range(2):
            x, y = spots[(sub * 2 + rep) % len(spots)]
            seed = find_seed(rng, lambda v, sub=sub: v[0] & 7 == 0 and v[1] & 0x1F == sub)
            body = 8 if (sub in range(7, 14) and rep == 1) else 0
            CASES.append(dict(kind="act", name="act%d" % n, map=MAPS[n % 3], seed=seed,
                              person=dict(x=x, y=y, sx=rng.randrange(96), sy=rng.randrange(96), counter=0x40,
                                          body=body, flags=0), variant=rep, cls=0x10))
            n += 1
    for k, (cnt, fl, cls) in enumerate([(0x41, 0, 0x10), (0x40, 0x80, 0x10), (0x40, 0, 0x15)]):
        CASES.append(dict(kind="act", name="act_skip%d" % k, map=MAPS[0], seed=find_seed(rng, lambda v: v[0] & 7 == 0),
                          person=dict(x=5, y=9, sx=40, sy=40, counter=cnt, flags=fl), variant=0, cls=cls))


def walk_goal():
    # one walk goal south along x = 5 to (5, 10, 40, 48)
    return [{5: (2, 1), 8: (0, 1), 9: (1, 1), 0xA: (5, 2), 0xC: (10, 2), 0xE: (40, 1), 0xF: (48, 1)}]


def spec(outdir):
    os.makedirs(outdir, exist_ok=True)
    sinfile = os.path.join(outdir, "sine.bin")
    with open(sinfile, "wb") as f:
        f.write(struct.pack("<321i", *gc.sine_row()))
    images = {}
    for mf in MAPS:
        path = os.path.join(outdir, os.path.basename(mf) + ".bin")
        open(path, "wb").write(mc.image(mc.parse_map(mf)))
        images[mf] = path
    out = []
    for c in CASES:
        out.append("case " + c["name"])
        out.append("load %x %s" % (mc.GAME, images[c["map"]]))
        out.append("w 7c0024 %x 4" % mc.GAME)
        if c["kind"] == "kerb":
            pa = os.path.join(outdir, c["name"] + "_a.bin")
            pb = os.path.join(outdir, c["name"] + "_b.bin")
            open(pa, "wb").write(struct.pack("<hhbb", *c["pos"]))
            open(pb, "wb").write(struct.pack("<hhbb", *c["dest"]))
            out += ["func 5dc8c0", "arg %x" % c["side"], "arg %x" % mc.POS_A, "arg %x" % mc.POS_B,
                    "load %x %s" % (mc.POS_A, pa), "load %x %s" % (mc.POS_B, pb)]
        else:
            out.append("func %s" % ("5ddb80" if c["kind"] == "aside" else "5dddc0"))
            out.append("this %x" % gc.PERSON)
            out.append("seed %x" % c["seed"])
            person_image(out, sinfile, c)
            out.append("read %x 112" % gc.PERSON)
            out.append("goals %x" % LIST)
        out.append("end")
    open(os.path.join(outdir, "walk.spec"), "w").write("\n".join(out) + "\n")


def person_image(out, sinfile, c):
    out.append("load 8ff19c %s" % sinfile)
    w(out, 0x8FCE7C, 0x8FF19C, 4)
    G = mc.GAME
    w(out, G + 0x16D8, 1, 1)
    w(out, G + 0x858, gc.ATAB, 4)
    for i, b in enumerate(gc.FACING):
        w(out, G + 0x948 + i, b, 1)
    for a in range(16):
        w(out, gc.ATAB + a * 0xC + 4, 16, 1)
        w(out, gc.ATAB + a * 0xC + 8, 0x22100000 + a * 0x100, 4)
        for d in range(16):
            w(out, 0x22100000 + a * 0x100 + d * 0x10 + 4, 8, 1)
    out.append("stub 48a750:8:%x" % gc.ANIM)
    for s, n in ((gc.S0, 0), (gc.S1, 4), (gc.S2, 8), (gc.S3, 12)):
        out.append("stub %x:%d:0" % (s, n))
    for k in range(0, 0x140, 4):
        w(out, gc.PVT + k, gc.S0, 4)
    w(out, gc.PVT + 0x80, 0x5D7110, 4)
    w(out, gc.GVT, gc.S1, 4)
    w(out, gc.PERSON, gc.PVT, 4)
    w(out, gc.PERSON + 0x0A, c["cls"], 1)
    w(out, gc.PERSON + 0x54, gc.ORDER, 4)
    w(out, gc.PERSON + 0x60, c.get("variant", 0), 1)
    gc.person(out, **c["person"])
    for k in range(8):
        w(out, POOL + k * 0x40 + 0x20, POOL + (k + 1) * 0x40 if k < 7 else 0, 4)
    w(out, 0x79D598, POOL, 4)
    gc.goals(out, walk_goal())


def gold(path):
    res = {}
    cur = None
    for line in open(path, encoding="utf-8-sig", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            cur = res.setdefault(p[1], {"rand": [], "goals": [], "reads": []})
        elif cur is None:
            continue
        elif p[0].startswith("rand#"):
            cur["rand"].append(int(line.split("value=")[1]))
        elif p[0] == "returned":
            cur["ok"] = p[1] == "true"
            cur["eax"] = int(line.split("EAX=")[1].split()[0], 16)
        elif p[0] == "goal":
            cur["goals"].append(",".join(p[1:]))
        elif p[0] == "read":
            cur["reads"].append([int(x) for x in line.split("=")[1].split()])
    out = ["# Generated by tools/walkcases.py gold (EmuMap on the original); do not edit."]
    for c in CASES:
        r = res[c["name"]]
        assert r.get("ok"), c["name"]
        if c["kind"] == "kerb":
            out.append("%s kerb %s side=%d pos=%s dest=%s ret=%d" % (
                c["name"], c["map"], c["side"], ",".join(map(str, c["pos"])), ",".join(map(str, c["dest"])), r["eax"] & 0xFF))
        else:
            pk = dict(frame=0, action=2, body=0, dir_=0, counter=1, flags=0, oid=5)
            pk.update(c["person"])
            pr = r["reads"][0]
            out.append("%s %s %s seed=%x cls=%x variant=%d person=%d,%d,%d,%d,%d,%d,%d,%d,%d,%x,%d draws=%s out=%s goals=%s" % (
                c["name"], c["kind"], c["map"], c["seed"], c["cls"], c.get("variant", 0),
                pk["x"], pk["y"], pk["sx"], pk["sy"], pk["frame"], pk["action"], pk["body"], pk["dir_"], pk["counter"],
                pk["flags"], pk["oid"], ",".join(map(str, r["rand"])) or "-",
                ",".join(map(str, pr)), ";".join(r["goals"]) or "-"))
    return "\n".join(out)


if __name__ == "__main__":
    define()
    if sys.argv[1] == "spec":
        spec(sys.argv[2])
    else:
        print(gold(sys.argv[2]))
