# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracles of run 9 helper "assets" (golden files of crates/sim/tests/goods_delivery.rs and
crates/sim/tests/run9_assets.rs).

    python -I tools/run9_assets_cases.py <part> --spec=F      write the EmuCases spec file
    tools\\ghidra.ps1 -Proj 11 EmuCases.java re\\original F > out.txt      (from PowerShell)
    python -I tools/run9_assets_cases.py <part> --out=out.txt [-n]   parse it and write the golden file

Parts:
  fbd0  GoodsLedger_delivery_at 0x41FBD0 (ledger list, tile, out); 0x618C50 patched to `ret`, logged with ECX.
  fd70  GoodsLedger_unload 0x41FD70 (ledger list, car): real GoodsDelivery_count 0x41E140, WaypointQueue_nth /
        _clear, 0x618BF0, list appends 0x422100 / 0x421E00; stubbed per-good updates 0x41F3D0 / 0x41F5D0 /
        0x41F7D0 (result `upd`), Vehicle_find_stop 0x6161E0 (result `stop`); vt +0x38 and the passengers' vt +0x5C
        are `ret` / `ret 8` in dead code (0x6918B0 / 0x6918B4), logged with ECX.
Memory: game 0x20500000 (global 0x7C0024), ledger 0x20200000, list nodes 0x20210000, items 0x20220000, vehicles
0x20300000 + 0x200 k (handle k + 1), way-point nodes 0x20380000, passengers 0x20390000, vtables 0x20600000.
"""
import os
import random
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASEDIR = os.path.join(ROOT, "crates", "sim", "tests", "run9_assets_cases")
GAME, LEDGER, NODES, ITEMS, VEH, WPN, PASS, VTV, VTP = (0x20500000, 0x20200000, 0x20210000, 0x20220000, 0x20300000,
                                                        0x20380000, 0x20390000, 0x20600000, 0x20600100)
TILE, OUT, PLAN = 0x20400000, 0x20400100, 0x20400200
SCR38, SCR5C = 0x6918B0, 0x6918B4


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def vaddr(h):
    return VEH + 0x200 * (h - 1) if h else 0


def parse_out(stdout):
    res, cur = {}, None
    for line in stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"hits": [], "reads": [], "ret": None, "lists": []}
        elif cur and line.startswith("hit "):
            res[cur]["hits"].append(line.split()[1:])
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16)
        elif cur and line.startswith("list "):
            res[cur]["lists"].append([int(v, 16) for v in line.split("=")[1].split()])
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
    return res


def items_mem(items):
    out = []
    for i, it in enumerate(items):
        n, a = NODES + 0x10 * i, ITEMS + 0x20 * i
        nxt = NODES + 0x10 * (i + 1) if i + 1 < len(items) else 0
        prv = NODES + 0x10 * (i - 1) if i else 0
        out += [w(n, a, 4), w(n + 4, nxt, 4), w(n + 8, prv, 4)]
        v, flags, amt, f, t = it
        out += [w(a, vaddr(v), 4), w(a + 4, flags, 4), w(a + 8, amt, 1), w(a + 9, f[0], 1), w(a + 0xA, f[1], 1),
                w(a + 0xB, t[0], 1), w(a + 0xC, t[1], 1)]
    out += [w(LEDGER, NODES if items else 0, 4), w(LEDGER + 4, NODES + 0x10 * (len(items) - 1) if items else 0, 4),
            w(LEDGER + 0xC, len(items), 4)]
    return out


def fmt_items(items):
    return ";".join("%d:%x:%d:%d.%d.%d.%d" % (v, fl, a, f[0], f[1], t[0], t[1]) for v, fl, a, f, t in items) or "-"


def handle_of(addr):
    if addr == 0:
        return 0
    return (addr - VEH) // 0x200 + 1


# ---------------------------------------------------------------------------------------------------------------
# fbd0

def fb_cases():
    rng = random.Random(0x41FBD0)
    cases = []
    tiles = [(10, 20), (11, 20), (10, 21), (200, 3)]
    for k in range(40):
        n = rng.randrange(0, 7)
        items = []
        for _ in range(n):
            v = rng.choice([0, 1, 2, 3, 4, 5]) if rng.random() < 0.85 else 0
            items.append((v, rng.randrange(0, 0x20), rng.randrange(256), rng.choice(tiles),
                          (rng.randrange(256), rng.randrange(256))))
        tile = rng.choice(tiles)
        cases.append(("fbd0_%d" % k, tile, items))
    return cases


def fb_spec():
    out = []
    for name, tile, items in fb_cases():
        out += ["case " + name, "func 41fbd0", "this %x" % LEDGER, "arg %x" % TILE, "arg %x" % OUT]
        out += items_mem(items)
        out += [w(TILE + 4, tile[0], 1), w(TILE + 5, tile[1], 1), w(OUT, 0xEEEEEEEE, 4)]
        out += code(0x618C50, [0xC3]) + ["hitargs 618c50 0", "read %x 4" % OUT, "end"]
    return "\n".join(out) + "\n"


def fb_golden(res):
    gold = []
    for name, tile, items in fb_cases():
        c = res.get(name)
        if not c or c["ret"] is None:
            sys.exit("case %s failed" % name)
        o = c["reads"][0]
        a, b = o[0] | o[1] << 8, o[2] | o[3] << 8
        out = "-" if (a, b) == (0xEEEE, 0xEEEE) else "%d.%d" % (a, b)
        pops = [handle_of(int(h[1].split("=")[1], 16)) for h in c["hits"] if h[0] == "618c50"]
        gold.append("%s tile=%d.%d items=%s | ret=%d out=%s pops=%s" % (
            name, tile[0], tile[1], fmt_items(items), handle_of(c["ret"]), out, ",".join(map(str, pops)) or "-"))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# fd70

def fd_cases():
    rng = random.Random(0x41FD70)
    cases = []
    tiles = [(10, 20), (30, 40), (7, 9)]
    for k in range(48):
        nv = rng.randrange(1, 4)
        vehs = []
        for _ in range(nv):
            vehs.append((rng.choice([0x0C, 0x0D, 0x0C, 0x0D, 0x09]), rng.choice([0x100, 0x101, 0x102]),
                         rng.choice([None, 3, 3, 3, 1, 0]), rng.random() < 0.3))
        n = rng.randrange(0, 6)
        items = []
        for _ in range(n):
            v = rng.randrange(0, nv + 1) if rng.random() < 0.9 else 0
            fl = rng.randrange(0, 4) | rng.choice([0, 4]) | rng.choice([0, 0x10]) | rng.choice([0, 0x20])
            items.append((v, fl, rng.randrange(256), rng.choice(tiles), rng.choice(tiles)))
        car = rng.randrange(1, nv + 1)
        if items and rng.random() < 0.6:
            car = rng.choice([it[0] for it in items if it[0]] or [car])
        pend = [rng.randrange(-50, 300) for _ in range(6)]
        cases.append(("fd70_%d" % k, car, rng.choice([0, 1]), rng.choice([0, 1]), vehs, items, pend))
    return cases


PEND_OFF = [0x40, 0x44, 0x48, 0x64, 0x68, 0x6C]


def fd_spec():
    out = []
    for name, car, upd, stop, vehs, items, pend in fd_cases():
        out += ["case " + name, "func 41fd70", "this %x" % LEDGER, "arg %x" % vaddr(car)]
        out += [w(0x7C0024, GAME, 4), w(VTV + 0x38, SCR38, 4), w(VTP + 0x5C, SCR5C, 4)]
        out += code(SCR38, [0xC3]) + code(SCR5C, [0xC2, 0x08, 0x00])
        out += items_mem(items)
        for off, v in zip(PEND_OFF, pend):
            out.append(w(LEDGER + off, v, 4))
        for i, (ty, gid, wp, pas) in enumerate(vehs):
            a = vaddr(i + 1)
            out += [w(a, VTV, 4), w(a + 0xA, ty, 1), w(a + 0x4F, 0x55, 1), w(a + 0x80, gid, 4),
                    w(a + 0x13C, PLAN + 4 * i, 4), w(PLAN + 4 * i, 0x77, 1), w(a + 0x12C, 0x11223344, 4)]
            if wp is not None:
                n0, n1 = WPN + 0x40 * i, WPN + 0x40 * i + 0x20
                out += [w(a + 0x114, 2, 4), w(a + 0x118, n0, 4), w(a + 0x11C, n1, 4), w(n0, wp, 1),
                        w(n0 + 0x10, n1, 4), w(n1, 1, 1), w(n1 + 0x10, 0, 4)]
            if pas:
                p0, p1 = PASS + 0x40 * i, PASS + 0x40 * i + 0x20
                l0, l1 = PASS + 0x1000 + 0x20 * i, PASS + 0x1000 + 0x20 * i + 0x10
                out += [w(a + 0x28, l0, 4), w(l0, p0, 4), w(l0 + 4, l1, 4), w(l1, p1, 4), w(l1 + 4, 0, 4),
                        w(p0, VTP, 4), w(p0 + 0xA, 0x12, 1), w(p1, VTP, 4), w(p1 + 0xA, 0x15, 1)]
        out += ["stub 41f3d0:4:%x" % upd, "stub 41f5d0:4:%x" % upd, "stub 41f7d0:4:%x" % upd,
                "stub 6161e0:16:%x" % stop, "hit 6161e0", "hitargs %x 0" % SCR38, "hitargs %x 2" % SCR5C,
                "list %x 8" % (GAME + 0x23C), "list %x 8" % (GAME + 0x25C)]
        out.append("read %x 112" % LEDGER)
        for i in range(len(items)):
            out.append("read %x 16" % (ITEMS + 0x20 * i))
        for i in range(len(vehs)):
            a = vaddr(i + 1)
            out += ["read %x 1" % (a + 0x4F), "read %x 4" % (a + 0x114), "read %x 1" % (PLAN + 4 * i),
                    "read %x 4" % (a + 0x12C)]
        out.append("end")
    return "\n".join(out) + "\n"


def s32(b, o):
    v = int.from_bytes(bytes(b[o:o + 4]), "little")
    return v - (1 << 32) if v >= 1 << 31 else v


def fd_golden(res):
    gold = []
    for name, car, upd, stop, vehs, items, pend in fd_cases():
        c = res.get(name)
        if not c or c["ret"] is None:
            sys.exit("case %s failed" % name)
        r = c["reads"]
        led = r[0]
        p = [s32(led, o) for o in PEND_OFF]
        its = []
        for i in range(len(items)):
            b = r[1 + i]
            its.append("%d:%x:%d.%d.%d.%d" % (handle_of(s32(b, 0) & 0xFFFFFFFF), s32(b, 4) & 0xFFFFFFFF, b[9], b[10],
                                             b[11], b[12]))
        vs = []
        base = 1 + len(items)
        for i in range(len(vehs)):
            f4f, q, plan, st = r[base + 4 * i: base + 4 * i + 4]
            vs.append("%x.%d.%x.%s" % (f4f[0], s32(q, 0), plan[0], "s" if s32(st, 0) != 0x11223344 else "-"))
        drive = [handle_of(int(h[1].split("=")[1], 16)) for h in c["hits"] if h[0] == "%x" % SCR38]
        outp = [str((int(h[1].split("=")[1], 16) - 0x20390000) // 0x20) for h in c["hits"] if h[0] == "%x" % SCR5C]
        finds = sum(1 for h in c["hits"] if h[0] == "6161e0")
        lists = c["lists"]
        trucks = [handle_of(a) for a in lists[0]] if lists else []
        cars = [handle_of(a) for a in lists[1]] if len(lists) > 1 else []
        gold.append("%s car=%d upd=%d stop=%d vehs=%s items=%s pend=%s | ret=%d items=%s pend=%s vehs=%s drive=%s "
                    "finds=%d out=%s trucks=%s cars=%s" % (
                        name, car, upd, stop,
                        ";".join("%x.%x.%s.%d" % (t, g, "n" if wp is None else wp, pas) for t, g, wp, pas in vehs),
                        fmt_items(items), ",".join(map(str, pend)), c["ret"] & 0xFF, ";".join(its) or "-",
                        ",".join(map(str, p)), ";".join(vs), ",".join(map(str, drive)) or "-", finds,
                        ",".join(outp) or "-", ",".join(map(str, trucks)) or "-", ",".join(map(str, cars)) or "-"))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# price: vt +0x64 of type 0x18 (0x469250) and type 0x23 (0x702F30) on a fabricated person

PRICE_FUNCS = {0x18: (0x469250, 0x90275C, 0x902AC0), 0x23: (0x702F30, 0x9027AC, 0x902AA0)}
PERSON = 0x20700000


def pr_cases():
    rng = random.Random(0x702F30)
    cases = []
    for k in range(32):
        t = rng.choice([0x18, 0x23])
        host = [rng.randrange(256) for _ in range(4)]
        fear = [rng.randrange(256) for _ in range(4)]
        g = rng.choice([0, 1, 2, 3, 3, 5])
        mult = rng.choice([1000, 2500, 30000, rng.randrange(0, 100000), -700])
        base = rng.choice([0, 500, 12345, rng.randrange(0, 50000)])
        cases.append(("price_%d" % k, t, g, host, fear, mult, base))
    return cases


def pr_spec():
    out = []
    for name, t, g, host, fear, mult, base in pr_cases():
        f, am, ab = PRICE_FUNCS[t]
        out += ["case " + name, "func %x" % f, "this %x" % PERSON, "arg %x" % g, w(am, mult, 4), w(ab, base, 4)]
        for i in range(4):
            out += [w(PERSON + 0x18 + i, host[i], 1), w(PERSON + 0x1C + i, fear[i], 1)]
        out.append("end")
    return "\n".join(out) + "\n"


def pr_golden(res):
    gold = []
    for name, t, g, host, fear, mult, base in pr_cases():
        c = res.get(name)
        if not c or c["ret"] is None:
            sys.exit("case %s failed" % name)
        v = c["ret"]
        v = v - (1 << 32) if v >= 1 << 31 else v
        gold.append("%s type=%x g=%d host=%s fear=%s mult=%d base=%d | price=%d" % (
            name, t, g, ",".join(map(str, host)), ",".join(map(str, fear)), mult, base, v))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# wages: GangAssets_wages 0x4B4D40 on a fabricated gang. Gang_remove_member 0x6D87A0 = `ret 4` (logged),
# Gang_kill_member 0x6D8360 = "[arg +0xC0] = 0xFF; ret 4" (logged; +0xC0 is what the fake vt +0x10C returns, so a
# killed pool member is not killed again after the restart), Map_tile_at 0x664D50 stubbed to the fake tile or 0
# (tile vt +0x20 = byte +0x30, +0xA8 = +0x34, +0xAC = `ret 4` logged), real Hood_set_wage.

WGANG, WNODE, WPERS, WLIST, WTILE, WPVT, WTVT = (0x20800000, 0x20000000, 0x20900000, 0x20A00000, 0x20B00000,
                                                 0x20B00100, 0x20B00200)
R_AVG, R_KIND, R_CTRL, R_SET = 0x73A8A0, 0x73A8B0, 0x73A8B8, 0x73A8C0
GLISTS = {"pool": 0x13C, "run": 0x1BC, "lt1": 0xFC, "lt2": 0x11C, "pool2": 0x15C}
PSUBS = {"c": (0x1C0, 0x1C8, 0x1DC), "h": (0x114, 0x11C, 0x130), "a": (0x1A0, 0x1A8, 0x1BC)}


def wpers(i):
    return WPERS + 0x400 * i


def wa_cases():
    rng = random.Random(0x4B4D40)
    cases = []
    for k in range(60):
        persons = []

        def new():
            persons.append(dict(dem=rng.choice([rng.randrange(-20, 400), 100, 0]),
                                paid=rng.choice([rng.randrange(-20, 400), 0, 100]),
                                sus=rng.choice([rng.randrange(0, 400), 0, 160, 161, 200, 201]),
                                flags=rng.choice([0, 0x80, 0x1F, 0x200000, 0x80 | 0x40000]),
                                f150=rng.randrange(0, 4), f13c=rng.randrange(-20, 200), f138=rng.choice([1, 100, 37, -5, 1000]),
                                home=(rng.randrange(0, 5), rng.randrange(0, 5)), avg=rng.choice([0, 0x1F, 0x20, 0x40, 5])))
            return len(persons) - 1

        law = new() if rng.random() < 0.6 else None
        acc = new() if rng.random() < 0.6 else None
        lists = {l: [] for l in GLISTS}
        subs = {}
        for _ in range(rng.randrange(0, 4)):
            lists["pool"].append(new())
        for _ in range(rng.randrange(0, 4)):
            lists["run"].append(new())
        for l, nmax in (("lt1", 3), ("lt2", 2)):
            for _ in range(rng.randrange(0, nmax)):
                lt = new()
                lists[l].append(lt)
                for s in "cha":
                    ch = [new() for _ in range(rng.randrange(0, 3))]
                    if ch:
                        subs[(lt, s)] = ch
                for g in subs.get((lt, "c"), []):
                    ch = [new() for _ in range(rng.randrange(0, 3))]
                    if ch:
                        subs[(g, "h")] = ch
        for _ in range(rng.randrange(0, 4)):
            lists["pool2"].append(new())
        tile = rng.choice([None, (1, True), (5, True), (11, True), (12, True), (0, True), (-3, True), (3, False)])
        cases.append(dict(name="wages_%d" % k, temper=rng.choice([0, 1, 2, 2, 1, 0, 3]),
                          allow=rng.choice([rng.randrange(0, 3000), 0, 50, 100000]), law=law, acc=acc, lists=lists,
                          subs=subs, persons=persons, tile=tile))
    # business runners only: bit 1 of +0x150 set, ratio +0x13C * 100 / +0x138 around the 11 / 21 / 31 steps
    for k in range(60, 160):
        persons = []
        run = []
        for _ in range(rng.randrange(1, 4)):
            persons.append(dict(dem=rng.randrange(0, 300), paid=rng.randrange(0, 300), sus=0, flags=0,
                                f150=2 | rng.randrange(0, 2), f13c=rng.choice([5, 10, 11, 15, 20, 21, 25, 30, 31, 45, 0]),
                                f138=100, home=(rng.randrange(0, 5), rng.randrange(0, 5)), avg=64))
            run.append(len(persons) - 1)
        lists = {l: [] for l in GLISTS}
        lists["run"] = run
        tile = rng.choice([(rng.choice([1, 2, 6, 11]), True), (rng.choice([0, 12, -1]), True), (4, False), None])
        cases.append(dict(name="wages_%d" % k, temper=rng.choice([0, 1, 2]), allow=rng.randrange(0, 600), law=None,
                          acc=None, lists=lists, subs={}, persons=persons, tile=tile, ctrl=rng.randrange(3)))
    return cases


def list_mem(base, off, items, tag):
    # list header {head +0, tail +4, cursor +8, alt +0xC, count, ..., flag at the given offset}; nodes {obj, next, prev}
    out = []
    for i, p in enumerate(items):
        n = WLIST + tag * 0x100 + 0x10 * i
        nxt = WLIST + tag * 0x100 + 0x10 * (i + 1) if i + 1 < len(items) else 0
        prv = WLIST + tag * 0x100 + 0x10 * (i - 1) if i else 0
        out += [w(n, wpers(p), 4), w(n + 4, nxt, 4), w(n + 8, prv, 4)]
    if items:
        out += [w(base + off, WLIST + tag * 0x100, 4), w(base + off + 4, WLIST + tag * 0x100 + 0x10 * (len(items) - 1), 4),
                w(base + off + 0xC, len(items), 4)]
    return out


def wa_spec():
    out = []
    for c in wa_cases():
        out += ["case " + c["name"], "func 4b4d40", "this %x" % WNODE, w(WNODE + 0x10, WGANG, 4), w(0x7C0024, 0x20C00000, 4),
                w(WGANG + 0x4BA, c["temper"], 1), w(WGANG + 0x518, c["allow"], 4)]
        if c["law"] is not None:
            out.append(w(WGANG + 0x48C, wpers(c["law"]), 4))
        if c["acc"] is not None:
            out.append(w(WGANG + 0x488, wpers(c["acc"]), 4))
        tag = 0
        for l, off in GLISTS.items():
            out += list_mem(WGANG, off, c["lists"][l], tag)
            tag += 1
        for (p, s), ch in sorted(c["subs"].items()):
            out += list_mem(wpers(p), PSUBS[s][0], ch, tag)
            tag += 1
        for i, p in enumerate(c["persons"]):
            a = wpers(i)
            out += [w(a, WPVT, 4), w(a + 0x84, p["flags"], 4), w(a + 0x9A, p["dem"], 2), w(a + 0x7E, p["paid"], 2),
                    w(a + 0x7C, p["sus"], 2), w(a + 0x150, p["f150"], 4), w(a + 0x13C, p["f13c"], 4),
                    w(a + 0x138, p["f138"], 4), w(a + 0x3E, p["home"][0], 1), w(a + 0x3F, p["home"][1], 1),
                    w(a + 0xC0, p["avg"], 4)]
        out += [w(WPVT + 0x10C, R_AVG, 4), w(WTVT + 0x20, R_KIND, 4), w(WTVT + 0xA8, R_CTRL, 4), w(WTVT + 0xAC, R_SET, 4)]
        out += code(R_AVG, [0x8B, 0x81, 0xC0, 0x00, 0x00, 0x00, 0xC3]) + code(R_KIND, [0x0F, 0xB6, 0x41, 0x30, 0xC3])
        out += code(R_CTRL, [0x8B, 0x41, 0x34, 0xC3]) + code(R_SET, [0xC2, 0x04, 0x00])
        out += code(0x6D87A0, [0xC2, 0x04, 0x00])
        out += code(0x6D8360, [0x8B, 0x44, 0x24, 0x04, 0xC7, 0x80, 0xC0, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00,
                               0xC2, 0x04, 0x00])
        t = c["tile"]
        if t is None:
            out.append("stub 664d50:8:0")
        else:
            # controller: the runner whose home is read (any runner with ctrl=True: the tile names every runner)
            ctrl = wa_ctrl(c)
            out += ["stub 664d50:8:%x" % WTILE, w(WTILE, WTVT, 4), w(WTILE + 0x30, t[0], 1),
                    w(WTILE + 0x34, 0 if ctrl is None else wpers(ctrl), 4)]
        out += ["hitargs 6d87a0 1", "hitargs 6d8360 1", "hitargs %x 1" % R_SET, "hit 664d50"]
        out.append("read %x 4" % (WGANG + 0x518))
        for i in range(len(c["persons"])):
            a = wpers(i)
            out += ["read %x 2" % (a + 0x7E), "read %x 4" % (a + 0x84), "read %x 4" % (a + 0x150)]
        out.append("end")
    return "\n".join(out) + "\n"


def wa_ctrl(c):
    """The fake tile's controller: the first runner when the case's tile says so."""
    t = c["tile"]
    if t is None or not t[1] or not c["lists"]["run"]:
        return None
    return c["lists"]["run"][c.get("ctrl", 0) % len(c["lists"]["run"])]


def wa_line(c):
    ps = ";".join("%d.%d.%d.%x.%d.%d.%d.%d.%d.%d" % (p["dem"], p["paid"], p["sus"], p["flags"], p["f150"], p["f13c"],
                                                       p["f138"], p["home"][0], p["home"][1], p["avg"])
                  for p in c["persons"])
    ls = " ".join("%s=%s" % (l, ",".join(map(str, c["lists"][l])) or "-") for l in GLISTS)
    sb = "|".join("%d%s:%s" % (p, s, ",".join(map(str, ch))) for (p, s), ch in sorted(c["subs"].items())) or "-"
    ctrl = wa_ctrl(c)
    t = "-" if c["tile"] is None else "%d.%d" % (c["tile"][0], -1 if ctrl is None else ctrl)
    return "%s temper=%d allow=%d law=%s acc=%s %s subs=%s tile=%s persons=%s" % (
        c["name"], c["temper"], c["allow"], "-" if c["law"] is None else c["law"],
        "-" if c["acc"] is None else c["acc"], ls, sb, t, ps)


def wa_golden(res):
    gold = []
    for c in wa_cases():
        r = res.get(c["name"])
        if not r or r["ret"] is None:
            sys.exit("case %s failed" % c["name"])
        rd = r["reads"]
        allow = s32(rd[0], 0)
        st = []
        for i in range(len(c["persons"])):
            paid = rd[1 + 3 * i][0] | rd[1 + 3 * i][1] << 8
            paid = paid - 0x10000 if paid >= 0x8000 else paid
            st.append("%d.%x.%x" % (paid, s32(rd[2 + 3 * i], 0) & 0xFFFFFFFF, s32(rd[3 + 3 * i], 0) & 0xFFFFFFFF))
        ev = []
        for h in r["hits"]:
            if h[0] in ("6d87a0", "6d8360"):
                p = (int(h[3], 16) - WPERS) // 0x400
                ev.append(("r" if h[0] == "6d87a0" else "k") + str(p))
            elif h[0] == "%x" % R_SET:
                ev.append("t" if int(h[3], 16) == WGANG else "t?")
            elif h[0] == "664d50":
                ev.append("m")
        gold.append("%s | allow=%d ev=%s persons=%s" % (wa_line(c), allow, ",".join(ev) or "-", ";".join(st) or "-"))
    return gold


PARTS = {"fbd0": (fb_spec, fb_golden, "fbd0.txt"), "fd70": (fd_spec, fd_golden, "fd70.txt"),
         "price": (pr_spec, pr_golden, "price.txt"), "wages": (wa_spec, wa_golden, "wages.txt")}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    spec, golden, fname = PARTS[args[0]]
    opt = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--") and "=" in a)
    if "spec" in opt:
        open(opt["spec"], "w").write(spec())
        return
    res = parse_out(open(opt["out"], encoding="utf-8-sig", errors="replace").read())
    gold = golden(res)
    print("\n".join(gold))
    if "-n" not in sys.argv:
        os.makedirs(CASEDIR, exist_ok=True)
        open(os.path.join(CASEDIR, fname), "w", newline="\n").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
