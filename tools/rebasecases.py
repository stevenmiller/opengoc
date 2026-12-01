# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for GoalList_rebase 0x565F00 (crates/sim/src/tick/goal_rebase.rs, test goal_rebase_golden.rs).

    python -I tools/rebasecases.py gen  > crates/sim/tests/rebase_cases/cases.txt
    python -I tools/rebasecases.py run <cases file>                (prints the spec path; run EmuMap on it:
        tools\ghidra.ps1 -Proj N EmuMap.java re\original <spec> > emu.txt)
    python -I tools/rebasecases.py run <cases file> --out emu.txt > crates/sim/tests/rebase_cases/golden.txt

Case line: NAME SEED start=x,y,sx,sy goals=G;G;...      (map: crates/sim/src/path_maps/town4.txt)
  G = w,flag,dx,dy,x,y,sx,sy,run,look                    a walk goal (kind 2)
      t,flag|W|W                                         a tail goal (kind 6) with the walk goals W as its sub list
Output line: NAME draws=N seed=HEX goals=flag,kind,dx,dy,x,y,sx,sy,run,look;...  [sub=...]
Memory: map image (tools/mapcase.py) at 0x21000000, list 0x23100054 (goals 0x23200000 + 0x40 k), the tail goal's sub
list 0x23300054 (goals 0x23400000 + 0x40 k), the goal pool 0x23600000 (free list 0x79D598), start 0x20000000.
"""
import os
import random
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapcase  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAP = "crates/sim/src/path_maps/town4.txt"
LIST, GOALS, SUB, SGOALS, START, POOL, GVT = 0x23100054, 0x23200000, 0x23300054, 0x23400000, 0x20000000, 0x23600000, 0x24100000
S1 = 0x40101E
POOL_N = 400
MAXSEC = 90  # EmuMap wall-clock cap per case (a case stuck in a loop prints TIMEOUT and is left out)


def w(out, addr, val, size):
    out.append("w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size))


def gen():
    rng = random.Random(0x565F00)
    lines = []

    def walk(tot, axis, flag, run):
        sign = rng.choice((-1, 1))
        length = rng.choice((rng.randrange(1, 9), rng.randrange(9, 60), rng.randrange(60, 300)))
        dx, dy = (sign, 0) if axis == 0 else (0, sign)
        tot[0] = min(max(tot[0] + dx * length, 5), 19 * 96)
        tot[1] = min(max(tot[1] + dy * length, 5), 19 * 96)
        return "w,%d,%d,%d,%d,%d,%d,%d,%d,0" % (flag, dx, dy, tot[0] // 96, tot[1] // 96, tot[0] % 96, tot[1] % 96, run)

    for k in range(70):
        sx, sy = rng.randrange(1, 19), rng.randrange(1, 19)
        ssx, ssy = rng.randrange(96), rng.randrange(96)
        tot = [sx * 96 + ssx, sy * 96 + ssy]
        gs = []
        axis = rng.randrange(2)
        for _ in range(rng.randrange(1, 6)):
            axis ^= 1 if rng.random() < 0.7 else 0
            flag = 1 if rng.random() < 0.25 else 0
            if rng.random() < 0.12:  # diagonal
                dx, dy = rng.choice((-1, 1)), rng.choice((-1, 1))
                ln = rng.randrange(5, 80)
                tot[0] = min(max(tot[0] + dx * ln, 5), 19 * 96)
                tot[1] = min(max(tot[1] + dy * ln, 5), 19 * 96)
                gs.append("w,%d,%d,%d,%d,%d,%d,%d,%d,0" % (flag | 2, dx, dy, tot[0] // 96, tot[1] // 96, tot[0] % 96, tot[1] % 96, rng.randrange(2)))
            else:
                gs.append(walk(tot, axis, flag | (2 if rng.random() < 0.15 else 0), rng.randrange(2)))
        if k % 5 == 0:  # tail goal last (a goal after it would see the pointer bytes of its +0xC, TODO(verify))
            sub = []
            for _ in range(rng.randrange(1, 4)):
                axis ^= 1
                sub.append(walk(tot, axis, 0, rng.randrange(2)))
            gs.append("t,0|" + "|".join(sub))
        lines.append("rb%d %x start=%d,%d,%d,%d goals=%s" % (k, rng.randrange(1 << 32), sx, sy, ssx, ssy, ";".join(gs)))
    return "\n".join(lines)


def parse_case(line):
    p = line.split()
    kv = dict(a.split("=", 1) for a in p[2:])
    start = tuple(int(v) for v in kv["start"].split(","))
    goals = []
    for g in kv["goals"].split(";"):
        if g.startswith("t,"):
            parts = g.split("|")
            goals.append(("t", int(parts[0].split(",")[1]), [[int(v) for v in s.split(",")[1:]] for s in parts[1:]]))
        else:
            goals.append(("w", [int(v) for v in g.split(",")[1:]]))
    return p[0], p[1], start, goals


def put_goals(out, base, gvt, recs, list_addr):
    """recs: list of (kind, dict) -> write goal records at base + 0x40 k and the list at list_addr."""
    addrs = [base + k * 0x40 for k in range(len(recs))]
    prev = 0
    for k, (kind, f) in enumerate(recs):
        a = addrs[k]
        w(out, a, gvt, 4)
        w(out, a + 4, f["flag"], 1)
        w(out, a + 5, kind, 1)
        if kind == 2:
            w(out, a + 8, f["dx"], 1)
            w(out, a + 9, f["dy"], 1)
            for o, v, s in ((0xA, f["x"], 2), (0xC, f["y"], 2), (0xE, f["sx"], 1), (0xF, f["sy"], 1), (0x10, f["run"], 1), (0x11, f["look"], 1)):
                w(out, a + o, v, s)
        else:
            w(out, a + 0xC, f["sub"], 4)
        w(out, a + 0x20, addrs[k + 1] if k + 1 < len(recs) else 0, 4)
        w(out, a + 0x24, prev, 4)
        prev = a
    w(out, list_addr + 4, len(recs), 2)
    w(out, list_addr + 8, addrs[0] if recs else 0, 4)
    w(out, list_addr + 0xC, addrs[-1] if recs else 0, 4)


def walkrec(v):
    flag, dx, dy, x, y, sx, sy, run, look = v
    return (2, dict(flag=flag, dx=dx, dy=dy, x=x, y=y, sx=sx, sy=sy, run=run, look=look))


def run(path, emu_out):
    tmp = tempfile.mkdtemp(prefix="rebase")
    img = os.path.join(tmp, "map.bin")
    open(img, "wb").write(mapcase.image(mapcase.parse_map(MAP)))
    pool = bytearray(POOL_N * 0x40)
    for k in range(POOL_N):
        nxt = POOL + (k + 1) * 0x40 if k + 1 < POOL_N else 0
        pool[k * 0x40 + 0x20:k * 0x40 + 0x24] = nxt.to_bytes(4, "little")
    pf = os.path.join(tmp, "pool.bin")
    open(pf, "wb").write(bytes(pool))
    spec, names = ["maxsec %d" % MAXSEC], []
    for line in open(path):
        if not line.strip() or line.startswith("#"):
            continue
        name, seed, start, goals = parse_case(line)
        names.append(name)
        spec += ["case " + name, "func 565f00", "seed " + seed, "load %x %s" % (mapcase.GAME, img), "w 7c0024 %x 4" % mapcase.GAME,
                 "load %x %s" % (POOL, pf), "w 79d598 %x 4" % POOL, "this %x" % LIST, "arg %x" % START, "stub %x:4:0" % S1]
        w(spec, GVT, S1, 4)
        for o, v, s in ((0, start[0], 2), (2, start[1], 2), (4, start[2], 1), (5, start[3], 1)):
            w(spec, START + o, v, s)
        recs, subs = [], []
        for g in goals:
            if g[0] == "w":
                recs.append(walkrec(g[1]))
            else:
                recs.append((6, dict(flag=g[1], sub=SUB)))
                subs = [walkrec(s) for s in g[2]]
        put_goals(spec, GOALS, GVT, recs, LIST)
        if subs:
            put_goals(spec, SGOALS, GVT, subs, SUB)
        spec += ["goals %x" % LIST]
        if subs:
            spec += ["goals %x" % SUB]
        spec += ["read 9008e4 4", "end"]
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write(chr(10).join(spec) + chr(10))
    if emu_out is None:
        # run `tools\ghidra.ps1 -Proj N EmuMap.java re\original <spec>` from PowerShell, save its output, then pass it as --out
        print(sp)
        return
    out = open(emu_out, encoding="utf-8-sig", errors="replace").read()
    res, cur, which = {}, None, None
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = res.setdefault(l[5:], {"draws": 0, "goals": [], "sub": [], "seed": None, "err": []})
            which = "goals"
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            cur["draws"] += 1
        elif l.startswith("count "):
            cur["n"] = cur.get("n", 0) + 1
            which = "goals" if cur["n"] == 1 else "sub"
        elif l.startswith("goal "):
            v = [int(x) for x in l.split()[1:]]
            cur[which].append((v[0] & 0xFF, v[1] & 0xFF, v[2], v[3], v[4], v[5], v[6], v[7], v[8] & 0xFF, v[9] & 0xFF))
        elif l.startswith("read "):
            b = bytes(int(v) for v in l.split("=")[1].split())
            cur["seed"] = int.from_bytes(b, "little")
        elif "ERROR" in l or "Exception" in l or "TIMEOUT" in l or l.startswith("returned false"):
            cur["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None:
            print(n, "NO RESULT")
            continue
        s = "%s draws=%d seed=%x goals=%s" % (n, r["draws"], r["seed"] or 0, ";".join(",".join(map(str, g)) for g in r["goals"]))
        if r["sub"]:
            s += " sub=" + ";".join(",".join(map(str, g)) for g in r["sub"])
        if r["err"]:
            s = "# " + s  # failed or timed out in the emulator: not a golden
        print(s)
        for e in r["err"][:2]:
            print("#   ", e)


if __name__ == "__main__":
    if sys.argv[1] == "gen":
        print(gen())
    else:
        run(sys.argv[2], sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else None)
