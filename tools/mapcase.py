# SPDX-License-Identifier: GPL-3.0-or-later
"""Run original map / path functions in the emulator on fabricated maps (EmuMap.java oracle).

    python -I tools/mapcase.py <cases file> [case name ...]

Cases file, one case per line ('#' comments):
    NAME MAPFILE SEED FUNC key=value ...
MAPFILE: a map in the text format of sim::map::Map::from_spec (relative to the repo root).
FUNC and keys:
    plan  (0x564060 Path_plan)     from=x,y,sx,sy to=x,y,sx,sy run=R flag=F [pre=N]
          pre=N: the list already holds goals: +4 count = N, head = tail = one zeroed dummy node (dropped from the
          output). GoalList_push 0x563080 resets the count to 1 on an empty head, so the node is needed. The search
          caps the count at 300 (sim::path::GoalList::extra).
    leg   (0x564850 Path_leg)      from=.. to=.. run=R flag=F mode=M
    walk  (0x5642c0 Path_walk)     from=.. to=.. run=R flag=F mode=M
    snap  (0x608140 Pos_snap_to_street) pos=.. other=..
    spiral (0x608b00)  pos=..      pavsub (0x607e80) pos=..     bridge (0x5643a0) from=.. to=..
    far   (0x60B5C0 Pos_street_spot_far, ECX = pos) pos=..
    near  (0x60B040 random enterable building near the position, ECX = pos) pos=.. r=R
    vdest (0x606AF0 Pos_random_vehicle_destination) from=x,y,sx,sy|none dens=d0,d1,.. (block +0x68, cycled)
Without -ExecutionPolicy Bypass: MAPCASE_SPEC=<file> only writes the EmuMap spec (run
`tools/ghidra.ps1 -Proj N EmuMap.java re/original <file>` yourself), MAPCASE_OUT=<file> parses that saved output.
Prints one result line per case: NAME ret=EAX draws=N then goals / the position.
"""
import os
import re
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GAME, PTRS, BLOCKS, TILES = 0x21000000, 0x21010000, 0x21020000, 0x21060000
POS_A, POS_B, LIST, TYPES = 0x21008800, 0x21008810, 0x21008820, 0x21009000
VT_STREET, VT_BUILDING = 0x782040, 0x7801B0
FUNCS = {"plan": 0x564060, "leg": 0x564850, "walk": 0x5642C0, "snap": 0x608140, "spiral": 0x608B00,
         "pavsub": 0x607E80, "bridge": 0x5643A0, "stop": 0x6161E0, "addstop": 0x5F6410, "vdest": 0x606AF0,
         "far": 0x60B5C0, "near": 0x60B040}
VEH, TEMPLATE, FLAGP = 0x21008900, 0x21008A80, 0x21008A90
DUMMY = 0x21008C00  # pre=N: the goal node already in the list (zeroed)


def parse_map(path):
    m = {"q": [0] * 376, "bands": [(0xFE, 0)] * 40, "btype": {}, "rows": {}, "g2dc": 0, "doors": {}}
    for line in open(os.path.join(ROOT, path)):
        p = line.split()
        if not p or p[0].startswith("#"):
            continue
        if p[0] == "size":
            m["w"], m["h"] = int(p[1]), int(p[2])
        elif p[0] == "q":
            k = int(p[1], 16)
            for i in range(4):
                m["q"][k * 4 + i] = int(p[2 + i], 16)
        elif p[0] == "band":
            m["bands"][int(p[1])] = (int(p[2], 16), int(p[3]))
        elif p[0] == "door":
            m["doors"][int(p[1])] = [int(v) for v in p[2:6]]
        elif p[0] == "btype":
            m["btype"][(int(p[1]), int(p[2]))] = int(p[3], 16)
        elif p[0] == "row":
            m["rows"][int(p[1])] = p[2:]
        else:
            raise ValueError(line)
    return m


def image(m):
    img = bytearray(TILES - GAME + m["w"] * m["h"] * 25 * 0x80)

    def put(addr, fmt, *v):
        struct.pack_into("<" + fmt, img, addr - GAME, *v)

    w, h = m["w"], m["h"]
    put(GAME, "I", PTRS)
    put(GAME + 0x2C8, "iiii", w, h, w * 5, h * 5)
    put(GAME + 0x2DC, "i", m["g2dc"])
    put(GAME + 0x7BC, "I", TYPES)
    img[GAME + 0x1220 - GAME:GAME + 0x1220 - GAME + 376] = bytes(m["q"])
    for c, (v, s) in enumerate(m["bands"]):
        put(GAME + 0x1398 + 8 * c, "II", v, s & 0xFF)
    for i in range(64):
        img[TYPES - GAME + i * 0x14:TYPES - GAME + (i + 1) * 0x14] = b"\xff" * 0x14
    for t, d in m["doors"].items():
        put(TYPES + t * 0x14 + 0xA, "bbbb", *d)
    for by in range(h):
        for bx in range(w):
            bi = by * w + bx
            ba = BLOCKS + bi * 0x80
            put(PTRS + 4 * bi, "I", ba)
            put(ba + 0x64, "I", m["btype"].get((bx, by), 0))
            put(ba + 0x70, "BB", bx, by)
            for k in range(25):
                x, y = bx * 5 + k % 5, by * 5 + k // 5
                ta = TILES + (y * w * 5 + x) * 0x80
                put(ba + ((x % 5) * 5 + y % 5) * 4, "I", ta)
                tok = m["rows"].get(y, ["#"] * (w * 5))[x]
                if tok.startswith("#"):
                    put(ta, "I", VT_BUILDING)
                    put(ta + 4, "BBBB", x, y, 0xFF, 10)
                    put(ta + 0x18, "H", int(tok[1:] or "0", 16))
                else:
                    put(ta, "I", VT_STREET)
                    put(ta + 4, "BBBB", x, y, 0xFF, 0)
                    tok, _, f2c = tok.partition(":")
                    put(ta + 0x28, "BB", {"S": 1, "R": 2, "B": 3, "X": 0}[tok[0]], int(tok[1:], 16))
                    put(ta + 0x2C, "I", int(f2c or "0", 16))
    return bytes(img)


def pos(s):
    x, y, sx, sy = (int(v, 0) for v in s.split(","))
    return struct.pack("<hhbb", x, y, sx, sy)


def main():
    cases_file = sys.argv[1]
    only = set(sys.argv[2:])
    tmp = tempfile.mkdtemp(prefix="mapcase")
    spec = []
    images = {}
    names = []
    pre_cases = set()
    for line in open(cases_file):
        p = line.split("#")[0].split()
        if not p or (only and p[0] not in only):
            continue
        name, mapfile, seed, func = p[:4]
        kv = dict(a.split("=", 1) for a in p[4:])
        if mapfile not in images:
            path = os.path.join(tmp, "map%d.bin" % len(images))
            open(path, "wb").write(image(parse_map(mapfile)))
            images[mapfile] = path
        names.append(name)
        if "pre" in kv:
            pre_cases.add(name)
        spec += ["case " + name, "func %x" % FUNCS[func], "seed " + seed, "load %x %s" % (GAME, images[mapfile]),
                 "w 7c0024 %x 4" % GAME]
        pa = os.path.join(tmp, name + "_a.bin")
        pb = os.path.join(tmp, name + "_b.bin")
        if func == "vdest":
            # Pos_random_vehicle_destination(this = result, from or NULL); block densities +0x68
            mm = parse_map(mapfile)
            dens = [int(v, 0) for v in kv.get("dens", "0").split(",")]
            for bi in range(mm["w"] * mm["h"]):
                spec.append("w %x %x 1" % (BLOCKS + bi * 0x80 + 0x68, dens[bi % len(dens)]))
            spec += ["this %x" % POS_B]
            if kv.get("from", "none") == "none":
                spec += ["arg 0"]
            else:
                open(pa, "wb").write(pos(kv["from"]))
                spec += ["load %x %s" % (POS_A, pa), "arg %x" % POS_A]
            spec += ["read %x 6" % POS_B]
        elif func == "addstop":
            # Vehicle_add_stop(pos, wait, b9, cur) on an empty way-point queue (count, head, tail)
            open(pa, "wb").write(pos(kv["pos"]))
            open(pb, "wb").write(pos(kv["cur"]))
            spec += ["load %x %s" % (POS_A, pa), "load %x %s" % (POS_B, pb), "this %x" % VEH, "arg %x" % POS_A,
                     "arg %x" % int(kv["wait"]), "arg %x" % int(kv["b9"]), "arg %x" % POS_B, "wps %x" % VEH]
        elif func == "stop":
            # Vehicle_find_stop with an empty way-point queue: vehicle +4 pos, +0x4A heading, +0x120 template
            # (byte 0 = facing count), +0x124 current tile (or none)
            mw = parse_map(mapfile)["w"] * 5
            open(pa, "wb").write(pos(kv["pos"]))
            spec += ["load %x %s" % (POS_A, pa), "load %x %s" % (VEH + 4, pa), "w %x %x 1" % (VEH + 0x4A, int(kv["heading"])),
                     "w %x %x 1" % (TEMPLATE, int(kv.get("dirs", "16"))), "w %x %x 4" % (VEH + 0x120, TEMPLATE)]
            if kv.get("tile", "none") != "none":
                tx, ty = (int(v) for v in kv["tile"].split(","))
                spec += ["w %x %x 4" % (VEH + 0x124, TILES + (ty * mw + tx) * 0x80)]
            spec += ["this %x" % VEH, "arg %x" % POS_A, "arg %x" % POS_B, "arg %x" % FLAGP,
                     "arg %x" % int(kv.get("p5", "0")), "read %x 6" % POS_B]
        elif func in ("plan", "leg", "walk", "bridge"):
            open(pa, "wb").write(pos(kv["from"]))
            open(pb, "wb").write(pos(kv["to"]))
            spec += ["load %x %s" % (POS_A, pa), "load %x %s" % (POS_B, pb)]
            if func == "bridge":
                spec += ["arg %x" % POS_A, "arg %x" % POS_B, "arg %x" % (POS_B + 8), "w %x ffffffff 4" % (POS_B + 8),
                         "w %x 3030 2" % (POS_B + 12), "read %x 6" % (POS_B + 8)]
            else:
                if "pre" in kv:
                    spec += ["w %x %x 2" % (LIST + 4, int(kv["pre"], 0)), "w %x %x 4" % (LIST + 8, DUMMY),
                             "w %x %x 4" % (LIST + 12, DUMMY)]
                spec += ["this %x" % LIST, "arg %x" % POS_A, "arg %x" % POS_B, "arg %x" % int(kv.get("run", "0"), 0),
                         "arg %x" % int(kv.get("flag", "0"), 0)]
                if func != "plan":
                    spec += ["arg %x" % int(kv.get("mode", "1"), 0)]
                spec += ["goals %x" % LIST]
        else:
            open(pa, "wb").write(pos(kv["pos"]))
            spec += ["load %x %s" % (POS_A, pa), "this %x" % POS_A]
            if func == "snap":
                open(pb, "wb").write(pos(kv["other"]))
                spec += ["load %x %s" % (POS_B, pb), "arg %x" % POS_B]
            if func == "near":
                spec += ["arg %x" % int(kv["r"])]
            spec += ["read %x 6" % POS_A]
        spec.append("end")
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    if os.environ.get("MAPCASE_SPEC"):
        open(os.environ["MAPCASE_SPEC"], "w").write("\n".join(spec) + "\n")
        print("spec written:", os.environ["MAPCASE_SPEC"], "(images in", tmp + ")")
        return
    if os.environ.get("MAPCASE_OUT"):
        out = open(os.environ["MAPCASE_OUT"], encoding="utf-8-sig", errors="replace").read()
    else:
        out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                              "-Proj", "4", "EmuMap.java", os.path.join(ROOT, "re", "original"), sp],
                             capture_output=True, text=True).stdout
    cur = None
    res = {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"draws": 0, "goals": [], "ret": None, "read": None, "err": []}
        elif cur is None:
            continue
        elif l.startswith("rand#"):
            res[cur]["draws"] += 1
        elif l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            res[cur]["ret"] = int(m.group(2), 16) if m.group(1) == "true" else "FAIL"
        elif l.startswith("wp "):
            res[cur]["goals"].append(tuple(int(v) for v in l.split()[1:]))
        elif l.startswith("goal "):
            res[cur]["goals"].append(tuple(int(v) for v in l.split()[1:]))
        elif l.startswith("read "):
            b = bytes(int(v) for v in l.split("=")[1].split())
            res[cur]["read"] = struct.unpack("<hhbb", b)
        elif "ERROR" in l or "Exception" in l:
            res[cur]["err"].append(l)
    for n in names:
        r = res.get(n)
        if r is None:
            print(n, "NO RESULT")
            continue
        ret = r["ret"] if isinstance(r["ret"], str) else (r["ret"] & 0xFF if r["ret"] is not None else None)
        s = "%s ret=%s draws=%d" % (n, ret, r["draws"])
        if r["read"]:
            s += " pos=%s" % (",".join(map(str, r["read"])))
        if n in pre_cases:
            r["goals"] = r["goals"][:-1]  # the dummy node (walked last)
        if r["goals"]:
            # goal: flag kind dx dy x y sx sy run b11
            s += " goals=" + ";".join(",".join(map(str, g)) for g in r["goals"])
        print(s)
        for e in r["err"][:3]:
            print("   ", e)


if __name__ == "__main__":
    main()
