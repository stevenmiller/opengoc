# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for Actor_on_message 0x5A3C90 (actor type 0x0F slot +0x5C; crates/sim/src/tick/actor_message.rs,
docs/systems/tick_stubs.md "Run 9"). Two steps (ghidra.ps1 is run directly from PowerShell):

    python -I tools/actormsgcases.py spec > %TEMP%/actormsg_spec.txt
    tools\\ghidra.ps1 -Proj 15 EmuCases.java re\\original %TEMP%\\actormsg_spec.txt > %TEMP%\\actormsg_out.txt
    python -I tools/actormsgcases.py parse %TEMP%/actormsg_out.txt > crates/sim/tests/actor_message_golden.txt

Layout: actor 0x20000000 (real vtable 0x780118: slot +0x40 = Actor_is_linked runs for real), sender 0x20001000
(fake vtable 0x20100000, slot +0x98 -> stub 0x401005), gang objects 0x20002000 + 0x100*g (+0xF8 = g), tile
0x20003000 (fake vtable 0x20104000: +0x20 -> stub 0x40100F = tile class, +0xB0 -> stub 0x401014 = owner),
game 0x21000000 (+0x24D4 + 4g = log pointer 0x30000000 + g). Map_tile_at (thunk 0x402851) stubbed to the tile or 0;
the log makers 0x40186B / 0x406951 / 0x406E9C stubbed; HoodBase_mark_known 0x4077C0 runs for real.

Golden line: name code from_class stealth from_gang(-1 none) from_x from_y tile_x tile_y tile(-1 none) kind
owner(-1 none) seed count slots(4, 0 = empty, 1 = the sender, 2.. other) f51 f84 | draws count' slots' f51' f84' effects
(effects: S<g> log seen, B<g> +0x98, K<g> mark known, P<g> police raid, F<g> FBI raid; '-' none).
"""
import sys

ACTOR, HOOD, VT, GANG, TILE, TVT, GAME = 0x20000000, 0x20001000, 0x20100000, 0x20002000, 0x20003000, 0x20104000, 0x21000000
OTHER = 0x20005000  # other people in the list: OTHER + 0x100*k
LOG = 0x30000000
ST_98, ST_KIND, ST_OWNER = 0x401005, 0x40100F, 0x401014


def rng(seed):
    s = seed
    while True:
        s = (s * 214013 + 2531011) & 0xFFFFFFFF
        yield (s >> 16) & 0x7FFF


def find_seed(first_gt, mod7_zero, start=1):
    """A seed whose first draw & 0xFF > first_gt and whose second draw % 7 == 0 (or != 0)."""
    s = start
    while True:
        g = rng(s)
        a, b = next(g), next(g)
        if (a & 0xFF) > first_gt and ((b % 7 == 0) == mod7_zero):
            return s
        s += 1


S_K = find_seed(0x40, True)
S_N = find_seed(0x40, False)
S_LOW = next(s for s in range(1, 10000) if (next(rng(s)) & 0xFF) <= 0x40)

# name, code, from_class, stealth, from_gang, from (x, y), actor tile (x, y), tile (kind, owner) or None, seed,
# count, slots, f51, f84
B = dict(code=9, cls=0x1D, stealth=0x40, fg=0, fpos=(12, 20), tpos=(12, 20), tile=(3, 1), seed=S_N, count=0,
         slots=(0, 0, 0, 0), f51=0, f84=0x100)
CASES = [
    ("on_tile_add", {}),
    ("on_tile_add_known", dict(seed=S_K)),
    ("off_tile_add", dict(fpos=(13, 20))),
    ("off_tile_add_known_g3", dict(fpos=(5, 7), tile=(9, 3), seed=S_K, f51=0x10)),
    ("unnoticed", dict(seed=S_LOW)),
    ("stealth_ff", dict(stealth=0xFF, seed=S_K)),
    ("not_hood_1e", dict(cls=0x1E)),
    ("civilian", dict(cls=0x10)),
    ("gangster_1c", dict(cls=0x1C, seed=S_K)),
    ("lieutenant_1f", dict(cls=0x1F)),
    ("kind_2", dict(tile=(2, 1))),
    ("kind_10", dict(tile=(10, 1))),
    ("no_owner", dict(tile=(3, None))),
    ("no_tile", dict(tile=None)),
    ("same_gang", dict(fg=1)),
    ("no_gang_object", dict(fg=None, seed=S_K)),
    ("linked_on_tile", dict(count=1, slots=(1, 0, 0, 0))),
    ("linked_slot2", dict(count=3, slots=(2, 3, 1, 0), fpos=(1, 1))),
    ("uncounted_slot", dict(count=1, slots=(2, 1, 0, 0))),
    ("count1_add", dict(count=1, slots=(2, 0, 0, 0), f51=0x01)),
    ("count3_wraps", dict(count=3, slots=(2, 3, 4, 0), f51=0x15, tile=(9, 2))),
    ("code5", dict(code=5)),
    ("raid_police", dict(code=0x16, cls=0x12)),
    ("raid_fbi", dict(code=0x16, cls=0x14, tile=(9, 0))),
    ("raid_hood", dict(code=0x16, cls=0x1D)),
    ("raid_kind4", dict(code=0x16, cls=0x12, tile=(4, 1))),
    ("raid_no_owner", dict(code=0x16, cls=0x12, tile=(3, None))),
    ("raid_no_tile", dict(code=0x16, cls=0x13, tile=None)),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def slot_ptr(v):
    return 0 if v == 0 else HOOD if v == 1 else OTHER + 0x100 * v


def spec():
    out = []
    for name, over in CASES:
        c = dict(B, **over)
        out += ["case " + name, "func 5a3c90", "this %x" % ACTOR, "arg %x" % HOOD, "arg %x" % c["code"], "seed %x" % c["seed"],
                w(0x7C0024, GAME, 4)]
        out += [w(GAME + 0x24D4 + 4 * g, LOG + g, 4) for g in range(4)]
        out += [w(GANG + 0x100 * g + 0xF8, g, 1) for g in range(4)]
        out += [w(ACTOR, 0x780118, 4), w(ACTOR + 0x0A, 0x0F, 1), w(ACTOR + 0x28, c["count"] << 5, 4),
                w(ACTOR + 0x3E, c["tpos"][0], 1), w(ACTOR + 0x3F, c["tpos"][1], 1), w(ACTOR + 0x51, c["f51"], 1)]
        out += [w(ACTOR + 0x2C + 4 * k, slot_ptr(v), 4) for k, v in enumerate(c["slots"])]
        out += [w(HOOD, VT, 4), w(VT + 0x98, ST_98, 4), w(HOOD + 4, c["fpos"][0], 2), w(HOOD + 6, c["fpos"][1], 2),
                w(HOOD + 0x0A, c["cls"], 1), w(HOOD + 0xB0, c["stealth"], 1), w(HOOD + 0x84, c["f84"], 4),
                w(HOOD + 0x74, 0 if c["fg"] is None else GANG + 0x100 * c["fg"], 4)]
        out += ["stub %x:4:0" % ST_98, "hitargs %x 1" % ST_98]
        if c["tile"] is None:
            out += ["stub 402851:8:0"]
        else:
            kind, owner = c["tile"]
            out += ["stub 402851:8:%x" % TILE, w(TILE, TVT, 4), w(TVT + 0x20, ST_KIND, 4), w(TVT + 0xB0, ST_OWNER, 4),
                    "stub %x:0:%x" % (ST_KIND, kind), "stub %x:0:%x" % (ST_OWNER, 0 if owner is None else GANG + 0x100 * owner)]
        out += ["stub 40186b:8:0", "hitargs 40186b 2", "stub 406951:4:0", "hitargs 406951 1", "stub 406e9c:4:0",
                "hitargs 406e9c 1", "hitargs 4077c0 1",
                "read %x 4" % (ACTOR + 0x28), "read %x 16" % (ACTOR + 0x2C), "read %x 1" % (ACTOR + 0x51),
                "read %x 4" % (HOOD + 0x84), "end"]
    print("\n".join(out))


def parse(path):
    import re
    res, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "fx": [], "read": {}, "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("hit "):
            m = re.match(r"hit (\w+) ecx=(\w+) args ?(.*)", l)
            a, ecx, args = int(m.group(1), 16), int(m.group(2), 16), [int(v, 16) for v in m.group(3).split()]
            if a == 0x40186B:
                assert args == [ACTOR, HOOD], l
                res[cur]["fx"].append("S%d" % (ecx - LOG))
            elif a == ST_98:
                res[cur]["fx"].append("B%d" % (args[0] & 0xFF))  # a byte pushed in EBX
            elif a == 0x4077C0:
                res[cur]["fx"].append("K%d" % args[0])
            elif a == 0x406951:
                res[cur]["fx"].append("P%d" % (ecx - LOG))
            elif a == 0x406E9C:
                res[cur]["fx"].append("F%d" % (ecx - LOG))
        elif l.startswith("read "):
            addr, b = l[5:].split(" =")
            res[cur]["read"][int(addr, 16)] = bytes(int(v) for v in b.split())
        elif l.startswith("returned"):
            if "returned true" not in l:
                res[cur]["err"].append(l)
        elif "ERROR" in l or "Exception" in l or l.startswith("STOPPED") or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    print("# Actor_on_message 0x5A3C90 in the emulator (tools/actormsgcases.py); see the script for the columns")
    names = {0: 0, HOOD: 1}
    names.update({OTHER + 0x100 * v: v for v in range(2, 8)})
    for name, over in CASES:
        c = dict(B, **over)
        r = res.get(name)
        if r is None or r["err"]:
            print("# %s FAILED %s" % (name, r and r["err"]))
            continue
        rd = r["read"]
        f28 = int.from_bytes(rd[ACTOR + 0x28], "little")
        sl = [int.from_bytes(rd[ACTOR + 0x2C][4 * k:4 * k + 4], "little") for k in range(4)]
        tile = "-1 -1" if c["tile"] is None else "%d %d" % (c["tile"][0], -1 if c["tile"][1] is None else c["tile"][1])
        print("%s %d %d %d %d %d %d %d %d %s %d %d %s %d %d | %d %d %s %d %d %s" % (
            name, c["code"], c["cls"], c["stealth"], -1 if c["fg"] is None else c["fg"], c["fpos"][0], c["fpos"][1],
            c["tpos"][0], c["tpos"][1], tile, c["seed"], c["count"], ",".join(map(str, c["slots"])), c["f51"], c["f84"],
            r["draws"], (f28 >> 5) & 3, ",".join(str(names.get(v, 99)) for v in sl), rd[ACTOR + 0x51][0],
            int.from_bytes(rd[HOOD + 0x84], "little"), ",".join(r["fx"]) or "-"))


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        spec()
    else:
        parse(sys.argv[2])
