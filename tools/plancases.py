# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the lieutenant plan check (docs/systems/orders.md "Giving orders"): runs the original
`Lieutenant_check_plans` 0x4917D0 on fabricated lieutenants with EmuCases.java and writes the golden file the Rust
test crates/sim/tests/plans_golden.rs compares with.

    python -I tools/plancases.py [proj] [case ...]     (proj = read-only Ghidra copy, default 6)

Cases: crates/sim/tests/plan_cases/cases.txt. One case:
    case NAME
    seed HEX
    map FILE                                   (sim::map::Map::from_spec text, default path_maps/town4.txt)
    lt hq=x,y,sx,sy weapons=a,b,c,d,e,f squad=N cars=N cash=N ai=0|1
    office X Y                                 (gang list +0x1FC tile with business type 10; repeat)
    plan id=N kind=K men=M flags=HEX pos=x,y,sx,sy [money=N] [target=x,y,sx,sy] [person=GID:in|out]
         [area=b|t:x,y;x,y;...]               (b = 40 x 32 block grid, t = 200 x 160 tile grid)
    shrink K                                   (optional: run Lieutenant_shrink_area 0x492E80 on plan K instead;
                                                lt at=x,y,sx,sy sets the lieutenant's +0x250)
    end
Output (golden.txt), one line per case:
    NAME ret=R f174=V bombs=V money=V n240=V car=V next_id=V serial=V seed=HEX draws=N
         plan=pos_x,pos_y,f5c,f60,f64,car_index ... [area=CELLS] (shrink cases: set cells of plan K's grid,
         linear index y·w + x, separated by ';')
Memory: lieutenant 0x20000000, gang 0x20100000, plans 0x20200000 + 0x100·i (grids 0x20300000 + 0x1000·i), persons
0x20400000 + 0x100·j, targets 0x20500000 + 0x100·j, cars 0x20600000 + 0x100·k, list nodes 0x20700000+, office
tiles 0x20800000 + 0x100·k, the game image (tools/mapcase.py) at 0x21000000 with the crime table at +0x16F8.
"""
import os
import re
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapcase  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# OPENGOC_GAME_DIR: the install to read (default re/original); GOC_EMU=pe: run tools/pe_emu.py (Unicorn) instead of Ghidra.
GAME_DIR = os.environ.get("OPENGOC_GAME_DIR") or os.path.join(ROOT, "re", "original")
CASES = os.path.join(ROOT, "crates", "sim", "tests", "plan_cases", "cases.txt")
GOLDEN = os.environ.get("GOC_GOLDEN_OUT") or os.path.join(ROOT, "crates", "sim", "tests", "plan_cases", "golden.txt")
LT, GANG, PL, GRID, PERS, TGT, CAR, NODE, OFF = (0x20000000, 0x20100000, 0x20200000, 0x20300000, 0x20400000,
                                                0x20500000, 0x20600000, 0x20700000, 0x20800000)
GAME = 0x21000000
PLAN_VT = 0x77EA04


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def wpos(addr, p):
    x, y, sx, sy = p
    return [w(addr, x, 2), w(addr + 2, y, 2), w(addr + 4, sx, 1), w(addr + 5, sy, 1)]


def parse_pos(s):
    return tuple(int(v, 0) for v in s.split(","))


def parse_cases(path):
    cases, cur = [], None
    for line in open(path):
        p = line.split("#")[0].split()
        if not p:
            continue
        if p[0] == "case":
            cur = {"name": p[1], "seed": "1", "map": "crates/sim/src/path_maps/town4.txt", "lt": {}, "offices": [],
                   "plans": []}
        elif p[0] == "seed":
            cur["seed"] = p[1]
        elif p[0] == "map":
            cur["map"] = p[1]
        elif p[0] == "lt":
            cur["lt"] = dict(a.split("=", 1) for a in p[1:])
        elif p[0] == "office":
            cur["offices"].append((int(p[1]), int(p[2])))
        elif p[0] == "plan":
            cur["plans"].append(dict(a.split("=", 1) for a in p[1:]))
        elif p[0] == "shrink":
            cur["shrink"] = int(p[1])
        elif p[0] == "end":
            cases.append(cur)
        else:
            raise ValueError(line)
    return cases


def crime_times():
    """Order times / manpower of the 61 records of Data/Crime.xtx (decrypted with tools/xtx.py)."""
    import xtx
    text = xtx.decrypt(open(os.path.join(GAME_DIR, "Data", "Crime.xtx"), "rb").read()).decode("latin-1")
    times, men = [], []
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        parts = s.split()
        try:
            times.append(int(parts[0]))
            men.append(int(parts[1]))
        except (ValueError, IndexError):
            continue
    return times[:61], men[:61]


def area_lines(i, spec):
    kind, cells = spec.split(":", 1)
    gw, gh = (40, 32) if kind == "b" else (200, 160)
    data = bytearray(gw * gh // 8)
    for c in cells.split(";"):
        if not c:
            continue
        x, y = (int(v) for v in c.split(","))
        k = y * gw + x
        data[k >> 3] |= 0x80 >> (k & 7)
    ga = GRID + 0x1000 * i
    lines = [w(PL + 0x100 * i + 0x28, ga, 4), w(PL + 0x100 * i + 0x2C, gw, 4), w(PL + 0x100 * i + 0x30, gh, 4),
             w(PL + 0x100 * i + 0x34, len(data), 4)]
    for k in range(0, len(data), 4):
        v = struct.unpack_from("<I", data, k)[0]
        if v:
            lines.append(w(ga + k, v, 4))
    return lines


class Nodes:
    def __init__(self):
        self.next = NODE

    def list(self, base, items):
        """A game list at `base` (+0 head, +4 tail, +8 iter, +0xC count, +0x1C flag 1) of `items`."""
        lines, addrs = [], []
        for _ in items:
            addrs.append(self.next)
            self.next += 0x10
        for k, (a, it) in enumerate(zip(addrs, items)):
            lines += [w(a, it, 4), w(a + 4, addrs[k + 1] if k + 1 < len(addrs) else 0, 4),
                      w(a + 8, addrs[k - 1] if k > 0 else 0, 4)]
        lines += [w(base, addrs[0] if addrs else 0, 4), w(base + 4, addrs[-1] if addrs else 0, 4), w(base + 8, 0, 4),
                  w(base + 0xC, len(items), 4), w(base + 0x1C, 1, 4)]
        return lines


def case_spec(c, image, times, men):
    lt = c["lt"]
    hq = parse_pos(lt.get("hq", "5,5,48,48"))
    weapons = [int(v) for v in lt.get("weapons", "0,0,0,0,0,0").split(",")]
    squad, cars, cash, ai = int(lt.get("squad", "4")), int(lt.get("cars", "0")), int(lt.get("cash", "100000")), int(lt.get("ai", "0"))
    s = ["case " + c["name"], "func 492e80" if "shrink" in c else "func 4917d0", "seed " + c["seed"], "load %x %s" % (GAME, image), w(0x7C0024, GAME, 4),
         w(0x7C4750, 24, 4), w(0x7C4754, 500, 4), w(GAME + 0x86E8, 12000, 4), w(0x79BE28, 1000, 4), w(0x79D59C, 500, 2),
         "stub 46c4b0:4:%x" % ai, "this %x" % LT, "ftol"]
    for k in range(61):
        s += [w(GAME + 0x16F8 + 0x20 * k, times[k] if k < len(times) else 0, 4),
              w(GAME + 0x16FC + 0x20 * k, men[k] if k < len(men) else 1, 4)]
    nodes = Nodes()
    if "shrink" in c:
        s.append("arg %x" % (PL + 0x100 * c["shrink"] + 4))
    s += [w(LT + 0x74, GANG, 4), w(LT + 0x84, 0, 4)]
    if "at" in lt:
        s += wpos(LT + 0x250, parse_pos(lt["at"]))
    for k, v in enumerate(weapons):
        s.append(w(LT + 0x184 + 4 * k, v, 4))
    s += wpos(GANG + 0x2D0, hq) + [w(GANG + 0x514, cash, 4)]
    s += nodes.list(GANG + 0xFC, [LT])
    offs = []
    for k, (x, y) in enumerate(c["offices"]):
        t = OFF + 0x100 * k
        s += [w(t + 4, x, 1), w(t + 5, y, 1), w(t + 0x54, 10, 1)]
        offs.append(t)
    s += nodes.list(GANG + 0x1FC, offs)
    # squad: persons "in" first, then dummy hoods
    persons, squad_items = {}, []
    for p in c["plans"]:
        if "person" in p:
            gid, where = p["person"].split(":")
            gid = int(gid)
            if gid not in persons:
                a = PERS + 0x100 * len(persons)
                persons[gid] = a
                s.append(w(a + 0x40, gid, 4))
                if where == "in":
                    squad_items.append(a)
    for k in range(squad - len(squad_items)):
        a = PERS + 0x80000 + 0x100 * k
        squad_items.append(a)
    s += nodes.list(LT + 0x1A0, squad_items[:max(squad, 0)])
    s += nodes.list(LT + 0x114, []) + nodes.list(LT + 0x1C0, [])
    s += nodes.list(LT + 0x220, [CAR + 0x100 * k for k in range(cars)])
    plan_addrs = []
    for i, p in enumerate(c["plans"]):
        a = PL + 0x100 * i
        plan_addrs.append(a)
        s += [w(a, PLAN_VT, 4), w(a + 4, 100 + i, 2), w(a + 6, 100 + i, 2), w(a + 0xC, int(p.get("flags", "20"), 16), 4),
              w(a + 0x10, int(p["kind"]), 1), w(a + 0x11, int(p.get("men", "1")), 1), w(a + 0x20, int(p.get("money", "0")), 4),
              w(a + 0x24, 0x10, 1), w(a + 0x48, 0xD, 1), w(a + 0x68, int(p["id"]), 4)]
        s += wpos(a + 0x14, parse_pos(p.get("pos", "-1,-1,48,48"))) + wpos(a + 0x4A, (-1, -1, 48, 48))
        if "target" in p:
            t = TGT + 0x100 * i
            s += wpos(t + 4, parse_pos(p["target"])) + [w(a + 0x1C, t, 4)]
        if "person" in p:
            s.append(w(a + 0x58, persons[int(p["person"].split(":")[0])], 4))
        if "area" in p:
            s += area_lines(i, p["area"])
    s += nodes.list(LT + 0x200, plan_addrs)
    s += ["read %x 4" % (LT + 0x174), "read %x 4" % (LT + 0x19C), "read %x 4" % (LT + 0x27C), "read %x 4" % (LT + 0x240),
          "read %x 4" % (LT + 0x278), "read 79be28 4", "read 79d59c 2", "read 9008e4 4"]
    for a in plan_addrs:
        s += ["read %x 6" % (a + 0x14), "read %x 20" % (a + 0x5C)]
    if "shrink" in c:
        k = c["shrink"]
        gw, gh = (40, 32) if c["plans"][k].get("area", "b").startswith("b") else (200, 160)
        s.append("read %x %d" % (GRID + 0x1000 * k, gw * gh // 8))
    s.append("end")
    return s, plan_addrs


def run(spec_lines, proj):
    tmp = tempfile.mkdtemp(prefix="plancase")
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec_lines) + "\n")
    if os.environ.get("GOC_EMU") == "pe":
        out = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "pe_emu.py"), GAME_DIR, sp],
                             capture_output=True, text=True).stdout
    else:
      out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", str(proj), "EmuCases.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    res, cur = {}, None
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "ret": None, "read": [], "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            res[cur]["ret"] = struct.unpack("<i", struct.pack("<I", int(m.group(2), 16)))[0] if m.group(1) == "true" else "FAIL"
        elif l.startswith("read "):
            addr, b = l[5:].split(" =")
            res[cur]["read"].append(bytes(int(v) for v in b.split()))
        elif "ERROR" in l or "Exception" in l or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    return res, out


def main():
    args = sys.argv[1:]
    proj = int(args.pop(0)) if args and args[0].isdigit() else 6
    only = set(args)
    cases = [c for c in parse_cases(CASES) if not only or c["name"] in only]
    times, men = crime_times()
    tmp = tempfile.mkdtemp(prefix="planimg")
    images, spec, addrs = {}, [], {}
    for c in cases:
        if c["map"] not in images:
            path = os.path.join(tmp, "map%d.bin" % len(images))
            open(path, "wb").write(mapcase.image(mapcase.parse_map(c["map"])))
            images[c["map"]] = path
        s, a = case_spec(c, images[c["map"]], times, men)
        spec += s
        addrs[c["name"]] = a
    res, raw = run(spec, proj)
    lines = []
    for c in cases:
        r = res.get(c["name"])
        if r is None or r["ret"] in (None, "FAIL") or r["err"]:
            print("FAILED", c["name"], r and r["err"][:3])
            continue
        rd = r["read"]
        i32 = lambda b: struct.unpack("<i", b)[0]
        f174, bombs, money, n240, car = (i32(rd[k]) for k in range(5))
        next_id, serial, seed = i32(rd[5]), struct.unpack("<h", rd[6])[0], struct.unpack("<I", rd[7])[0]
        parts = ["%s ret=%d f174=%d bombs=%d money=%d n240=%d car=%d next_id=%d serial=%d seed=%x draws=%d"
                 % (c["name"], r["ret"], f174, bombs, money, n240, car, next_id, serial, seed, r["draws"])]
        for k in range(len(c["plans"])):
            pos = struct.unpack("<hhbb", rd[8 + 2 * k])
            f5c, f60, f64, _f68, f6c = struct.unpack("<iiiiI", rd[9 + 2 * k])
            ci = (f6c - CAR) // 0x100 if f6c else -1
            parts.append("plan=%d,%d,%d,%d,%d,%d" % (pos[0], pos[1], f5c, f60, f64, ci))
        if "shrink" in c:
            data = rd[8 + 2 * len(c["plans"])]
            cells = [str(i) for i in range(len(data) * 8) if data[i >> 3] & (0x80 >> (i & 7))]
            parts.append("area=" + ";".join(cells))
        lines.append(" ".join(parts))
        print(lines[-1])
    if not only:
        open(GOLDEN, "w", newline="\n").write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
