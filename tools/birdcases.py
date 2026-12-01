# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator cases for Bird_tick 0x624CE0 / Bird_respawn 0x624550 (sim::tick::run::birds).

    python -I tools/birdcases.py spec <out dir>            write <out dir>/birds.spec (+ the map image)
    python -I tools/birdcases.py gold <EmuMap output>      print crates/sim/src/tick/birds_gold.txt

Memory: the map image of crates/sim/src/path_maps/grid3.txt (tools/mapcase.py layout, real Map_tile_at and tile
vtables) at GAME; game +0x940 -> a fabricated sprite table (type t: +4 -> anims, anim a: +4 -> dirs, dir d:
byte 0 = 3 + (t + a + d) % 5 frames); the facing bytes +0x948..; the flock at J (real vtable 0x7809C8) with its
followers at M1 / M2 (real vtable 0x780988).
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goalcases as gc  # noqa: E402
import mapcase as mc  # noqa: E402

MAP = "crates/sim/src/path_maps/grid3.txt"
TAB, J, M1, M2 = 0x25000000, 0x26000000, 0x26001000, 0x26002000
CASES = []


def frames(t, a, d):
    return 3 + (t + a + d) % 5


def define():
    rng = random.Random(0x624CE0)
    for k in range(40):
        speed = rng.choice((1, 2, 3, 4))
        dx, dy = rng.choice((-1, 1)), rng.choice((-1, 1))
        edge = k % 3 == 0
        if edge:
            # near the map edge in the flight direction: all leave within the tick
            x = 14 if dx == 1 else 0
            y = 14 if dy == 1 else 0
            sx, sy = (95, 95) if dx == 1 else (0, 0)
        else:
            x, y, sx, sy = rng.randrange(-2, 17), rng.randrange(-2, 17), rng.randrange(96), rng.randrange(96)
        birds = []
        nf = rng.choice((0, 1, 2, 2))
        for i in range(1 + nf):
            birds.append(dict(x=x if i == 0 or not edge else x, y=y, sx=(sx + i * 7) % 96, sy=(sy + i * 5) % 96,
                              dir=rng.randrange(8), frame=rng.randrange(3), dir2=rng.randrange(8),
                              sprite=rng.choice((0x14, 0x15)), anim=rng.randrange(2),
                              wob=rng.randrange(-12, 13), wobv=rng.choice((-1, 0, 1))))
        if edge and k % 2 == 0 and nf:
            # one follower still inside: no respawn
            birds[-1]["x"] = 7
        CASES.append(dict(name="bird%d" % k, seed=rng.randrange(1 << 32), speed=speed, dx=dx, dy=dy, birds=birds))
    # the whole flock leaves the map: respawn (every direction, 0-2 followers)
    for k in range(12):
        dx, dy = (1, 1, -1, -1)[k % 4], (1, -1, 1, -1)[k % 4]
        x, sx = (14, 95) if dx == 1 else (0, 0)
        y, sy = (14, 95) if dy == 1 else (0, 0)
        birds = [dict(x=x, y=y, sx=sx, sy=sy, dir=1, frame=0, dir2=5, sprite=0x14, anim=0, wob=k - 6, wobv=1)
                 for _ in range(1 + k % 3)]
        CASES.append(dict(name="respawn%d" % k, seed=rng.randrange(1 << 32), speed=1 + k % 4, dx=dx, dy=dy, birds=birds))


def w(out, a, v, n):
    gc.w(out, a, v, n)


def spec(outdir):
    os.makedirs(outdir, exist_ok=True)
    img = os.path.join(outdir, "grid3.bin")
    open(img, "wb").write(mc.image(mc.parse_map(MAP)))
    out = []
    for c in CASES:
        out += ["case " + c["name"], "func 624ce0", "this %x" % J, "seed %x" % c["seed"], "load %x %s" % (mc.GAME, img)]
        G = mc.GAME
        w(out, 0x7C0024, G, 4)
        w(out, G + 0x16D8, c["speed"], 1)
        w(out, G + 0x940, TAB, 4)
        for i, b in enumerate(gc.FACING):
            w(out, G + 0x948 + i, b, 1)
        for t in (0x14, 0x15):
            ta = TAB + 0x1000 + t * 0x100
            w(out, TAB + t * 0x10 + 4, ta, 4)
            for a in range(2):
                da = TAB + 0x10000 + t * 0x1000 + a * 0x100
                w(out, ta + a * 8 + 4, da, 4)
                for d in range(16):
                    w(out, da + d * 0xC, frames(t, a, d), 1)
        for i, (addr, vt) in enumerate(((J, 0x7809C8), (M1, 0x780988), (M2, 0x780988))):
            if i >= len(c["birds"]):
                continue
            b = c["birds"][i]
            w(out, addr, vt, 4)
            w(out, addr + 4, b["x"], 2)
            w(out, addr + 6, b["y"], 2)
            w(out, addr + 8, b["sx"], 1)
            w(out, addr + 9, b["sy"], 1)
            w(out, addr + 0xA, 6 if i else 0x20, 1)
            w(out, addr + 0xC, b["sprite"], 2)
            w(out, addr + 0xE, b["dir"], 1)
            w(out, addr + 0xF, b["frame"], 1)
            w(out, addr + 0x10, b["dir2"], 1)
            w(out, addr + 0x11, b["anim"], 1)
            w(out, addr + 0x1C, b["wob"], 4)
            w(out, addr + 0x20, b["wobv"], 4)
        w(out, J + 0x24, c["dx"], 4)
        w(out, J + 0x28, c["dy"], 4)
        w(out, J + 0x2C, M1 if len(c["birds"]) > 1 else 0, 4)
        w(out, J + 0x30, M2 if len(c["birds"]) > 2 else 0, 4)
        out += ["read %x 52" % J, "read %x 36" % M1, "read %x 36" % M2, "end"]
    open(os.path.join(outdir, "birds.spec"), "w").write("\n".join(out) + "\n")


def gold(path):
    res = {}
    cur = None
    for line in open(path, encoding="utf-8-sig", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            cur = res.setdefault(p[1], {"rand": [], "reads": []})
        elif cur is None:
            continue
        elif p[0].startswith("rand#"):
            cur["rand"].append(int(line.split("value=")[1]))
        elif p[0] == "returned":
            cur["ok"] = p[1] == "true"
        elif p[0] == "read":
            cur["reads"].append(bytes(int(v) for v in line.split("=")[1].split()))
    out = ["# Generated by tools/birdcases.py gold (EmuMap on Bird_tick 0x624CE0); do not edit.",
           "# name seed speed dx dy birds(x,y,sx,sy,dir,frame,dir2,sprite,anim,wob,wobv;...) -> draws dx dy birds(...)"]

    def bird_out(b):
        x, y, sx, sy = struct.unpack_from("<hhbb", b, 4)
        sprite, = struct.unpack_from("<H", b, 0xC)
        wob, wobv = struct.unpack_from("<ii", b, 0x1C)
        return "%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d" % (x, y, sx, sy, b[0xE], b[0xF], b[0x10], sprite, b[0x11], wob, wobv)

    for c in CASES:
        r = res[c["name"]]
        assert r.get("ok"), c["name"]
        ins = ";".join("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d" % (b["x"], b["y"], b["sx"], b["sy"], b["dir"], b["frame"], b["dir2"],
                                                           b["sprite"], b["anim"], b["wob"], b["wobv"]) for b in c["birds"])
        jb = r["reads"][0]
        dx, dy = struct.unpack_from("<ii", jb, 0x24)
        outs = [bird_out(jb)] + [bird_out(r["reads"][i]) for i in (1, 2)][:len(c["birds"]) - 1]
        out.append("%s %x %d %d %d %s %s %d %d %s" % (c["name"], c["seed"], c["speed"], c["dx"], c["dy"], ins,
                                                    ",".join(map(str, r["rand"])) or "-", dx, dy, ";".join(outs)))
    return "\n".join(out)


if __name__ == "__main__":
    define()
    if sys.argv[1] == "spec":
        spec(sys.argv[2])
    else:
        print(gold(sys.argv[2]))
