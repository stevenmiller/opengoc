# SPDX-License-Identifier: GPL-3.0-or-later
"""Vehicle_tick 0x611300 step 10 at a junction (Junction_enter 0x47CB50 / requeue 0x47EF00 reached) in the emulator.

    python -I tools/step10jcase.py gen [seed] > crates/sim/tests/step10_cases/jcases.txt
    python -I tools/step10jcase.py genstop 2 >> crates/sim/tests/step10_cases/jcases.txt   (the stop-at-the-edge cases)
    python -I tools/step10jcase.py spec <cases file> <spec out>
        tools/ghidra.ps1 -Proj N EmuRoute.java re/original <spec out>  > out.txt
    python -I tools/step10jcase.py parse <cases file> <out.txt> > crates/sim/tests/step10_cases/jgolden.txt

Like step10case.py (same case fields, same fabricated vehicle on the saved map `week25`), but only positions where
tile slot 0 is an ordinary street tile and slot 1 a junction tile, and with a real junction behind it: game +0x6F78[i]
(i = tile +0x30 >> 5 of slot 1) gets the go masks `m=` (hex, 16 bits each), and a queue `q=` of fabricated vehicles
(index into `mv=`, their +0x140 bytes; `me` = the ticked vehicle). Extra case fields:
    j=  +0x128 of the vehicle before (-1 or the junction index)  m=m0,m1,m2,m3  mv=f140;f140;..  q=i|me,..
    (`set=` may also mark the tiles behind the junction as taken: the full-road case, requeue)
Output: as step10case.py plus  j= (+0x128 after)  jm=m0,..,m3 (low 16 bits)  jhi=upper 16 bits (hex, OR of all four)
        jq=head..tail (indices, me)  mv=f140;.. (after)
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slotcase as sc  # noqa: E402
import step10case as s10  # noqa: E402

ROOT = s10.ROOT
VEH = s10.VEH
JOBJ = sc.JOBJ
MATES, MSTRIDE = 0x21009400, 0x180


def mate(i):
    return VEH if i == "me" else MATES + MSTRIDE * int(i)


def situations():
    """step10case-style lines (seed 1..) whose slot 0 is ordinary and slot 1 a junction tile."""
    m = sc.load_map("week25")
    for seed in range(1, 40):
        import io
        import contextlib
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            s10.gen(seed)
        for line in buf.getvalue().splitlines():
            p = line.split()
            kv = dict(a.split("=", 1) for a in p[3:])
            sets = {}
            for o in kv.get("set", "").split(";"):
                if o:
                    x, y, f = o.split(",")
                    sets[(int(x), int(y))] = int(f, 16)
            sl = [s.split(",") for s in kv["slots"].split(";")]

            def f2c(i):
                x, y = int(sl[i][0]), int(sl[i][1])
                if x == 255 or not sc.is_road(m, x, y):
                    return None
                return sets.get((x, y), sc.f2c_of(m, x, y))
            f0, f1 = f2c(0), f2c(1)
            if f0 is None or f0 & 0x10 or f1 is None or not f1 & 0x10:
                continue
            key = (int(sl[1][0]), int(sl[1][1]))
            b30 = m["jt"].get(key)
            if b30 is None or ((b30 & 0xFFE0) >> 5) not in m["jk"]:
                continue
            yield p, kv, sets, sl, (b30 & 0xFFE0) >> 5


def gen(seed, stop=False):
    """stop: the `s` cases: masks 0 (no turn can be granted), the vehicle at the tile edge towards the junction and
    moving, so it must stop at the edge (approach without gap) unless it already holds the turn."""
    rnd = random.Random(seed)
    m = sc.load_map("week25")
    seen, out = set(), []
    for p, kv, sets, sl, ji in situations():
        k = (kv["pos"], kv["slots"])
        if k in seen:
            continue
        seen.add(k)
        for variant in ([0, 1] if stop else range(3)):
            sets2 = dict(sets)
            n = rnd.randrange(0, 4)
            mv = []
            for _ in range(n):
                mv.append(0x40 | rnd.getrandbits(6) | rnd.choice([0, 0x80]))
            q = list(range(n))
            rnd.shuffle(q)
            q = [str(i) for i in q]
            queued = variant == 1 or (variant == 2 and rnd.random() < 0.5)
            f140 = rnd.getrandbits(6) | rnd.choice([0, 0x80])
            j = -1
            if queued:
                f140 |= 0x40
                j = ji
                q.insert(rnd.randrange(0, len(q) + 1), "me")
            if variant == 2:  # the road behind the junction full (requeue / stop at the edge)
                in_j = True
                for s in sl[1:]:
                    x, y = int(s[0]), int(s[1])
                    if x == 255 or not sc.is_road(m, x, y):
                        break
                    base = sets2.get((x, y), sc.f2c_of(m, x, y))
                    if in_j and base & 0x10:
                        continue
                    if not in_j and base & 0x10:
                        break
                    in_j = False
                    sets2[(x, y)] = base | (int(s[2], 16) & 0xF)
            ms = [rnd.choice([0xFFFF, rnd.getrandbits(16), rnd.getrandbits(16) | 0xF0F0]) for _ in range(4)]
            kv2 = dict(kv)
            if stop:
                ms = [0, 0, 0, 0] if rnd.random() < 0.8 else ms
                ax, ay, dx, dy = (int(v) for v in kv["axes"].split(","))
                x, y, sx, sy = (int(v) for v in kv["pos"].split(","))
                e = rnd.randrange(0, 4)
                if dx:
                    sx = 0x5F - e if dx > 0 else e
                else:
                    sy = 0x5F - e if dy > 0 else e
                kv2["pos"] = "%d,%d,%d,%d" % (x, y, sx, sy)
                v = [int(t) for t in kv["v"].split(",")]
                v[1] = v[2] = rnd.randrange(2, 6)
                kv2["v"] = ",".join(map(str, v))
            kv2["f140"] = "%x" % f140
            if sets2:
                kv2["set"] = ";".join("%d,%d,%x" % (a, b, f) for (a, b), f in sorted(sets2.items()))
            kv2["j"] = str(j)
            kv2["m"] = ",".join("%x" % v for v in ms)
            kv2["mv"] = ";".join("%x" % v for v in mv) or "-"
            kv2["q"] = ",".join(q) or "-"
            order = ["pos", "kind", "tpl", "spd", "v", "f54", "f140", "f158", "axes", "cnt", "slots", "set", "j", "m",
                     "mv", "q", "pre"]
            s = "%s%d week25 %08x " % ("s" if stop else "j", len(out), rnd.getrandbits(32))
            s += " ".join("%s=%s" % (a, kv2[a]) for a in order if a in kv2)
            out.append(s)
        if len(out) >= (20 if stop else 60):
            break
    for s in out:
        print(s)


def spec(cases_file, spec_out):
    base = spec_out + ".base"
    s10.spec(cases_file, base)
    cs = {name: kv for name, _, _, kv in s10.cases(cases_file)}
    out, name, ji = [], None, {}
    m = sc.load_map("week25")
    for name_, _, _, kv in s10.cases(cases_file):
        sl = [s.split(",") for s in kv["slots"].split(";")]
        ji[name_] = (m["jt"][(int(sl[1][0]), int(sl[1][1]))] & 0xFFE0) >> 5
    done = False
    for l in open(base):
        l = l.rstrip("\n")
        if l.startswith("case "):
            name, done = l[5:], False
        if name and l.startswith("w %x ffffffff 4" % (VEH + 0x128)):
            l = "w %x %x 4" % (VEH + 0x128, int(cs[name]["j"]) & 0xFFFFFFFF)
        if name and l.startswith("read ") and not done:
            done = True
            kv = cs[name]
            jo = JOBJ + 0x20 * ji[name]
            for i, v in enumerate(kv["m"].split(",")):
                out.append("w %x %s 4" % (jo + 8 + 4 * i, v))
            q = [] if kv["q"] == "-" else kv["q"].split(",")
            out += ["w %x %x 4" % (jo + 0x18, mate(q[0]) if q else 0), "w %x %x 4" % (jo + 0x1C, mate(q[-1]) if q else 0)]
            mv = [] if kv["mv"] == "-" else kv["mv"].split(";")
            for i, f in enumerate(mv):
                out.append("w %x %s 4" % (mate(i) + 0x140, f))
            for i in [str(i) for i in range(len(mv))] + ["me"]:
                nxt = prv = 0
                if i in q:
                    k = q.index(i)
                    nxt = mate(q[k + 1]) if k + 1 < len(q) else 0
                    prv = mate(q[k - 1]) if k else 0
                out += ["w %x %x 4" % (mate(i) + 0x134, nxt), "w %x %x 4" % (mate(i) + 0x138, prv)]
        if l == "end" and name:
            kv = cs[name]
            mv = [] if kv["mv"] == "-" else kv["mv"].split(";")
            out += ["read %x 4" % (VEH + 0x128), "read %x 32" % (JOBJ + 0x20 * ji[name])]
            for i in range(len(mv)):
                out.append("read %x 16" % (mate(i) + 0x134))
            out.append("read %x 8" % (VEH + 0x134))
        out.append(l)
    open(spec_out, "w").write("\n".join(out) + "\n")


def idx(a, nv):
    if a == 0:
        return None
    if a == VEH:
        return "me"
    i = (a - MATES) // MSTRIDE
    return str(i) if 0 <= i < nv else "?%x" % a


def parse(cases_file, out_file):
    import io
    import contextlib
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        s10.parse(cases_file, out_file)
    base = {l.split()[0]: l for l in buf.getvalue().splitlines() if l.strip()}
    cs = {name: kv for name, _, _, kv in s10.cases(cases_file)}
    reads, cur = {}, None
    for line in open(out_file, encoding="utf-8-sig", errors="replace"):
        l = line.strip()
        if l.startswith("case "):
            cur = l[5:]
            reads[cur] = []
        elif cur and l.startswith("read "):
            reads[cur].append(bytes(int(v) for v in l.split("=")[1].split()))
    for name, kv in cs.items():
        b = base.get(name, name + " FAIL")
        if " FAIL" in b:
            print(b)
            continue
        rd = reads[name][5:]  # the five reads of step10case come first
        nv = 0 if kv["mv"] == "-" else len(kv["mv"].split(";"))
        j = struct.unpack("<i", rd[0])[0]
        jo = rd[1]
        ms = struct.unpack_from("<4I", jo, 8)
        head = struct.unpack_from("<I", jo, 0x18)[0]
        nexts = {}
        mvs = []
        for i in range(nv):
            nxt, _, _, f = struct.unpack("<4I", rd[2 + i])
            nexts[mate(str(i))] = nxt
            mvs.append("%x" % f)
        nexts[VEH] = struct.unpack_from("<I", rd[2 + nv], 0)[0]
        q, a = [], head
        while a and len(q) < 10:
            q.append(idx(a, nv))
            a = nexts.get(a, 0)
        hi = 0
        for v in ms:
            hi |= v >> 16
        print("%s j=%d jm=%s jhi=%x jq=%s mv=%s" % (b, j, ",".join("%x" % (v & 0xFFFF) for v in ms), hi,
                                                   ",".join(q) or "-", ";".join(mvs) or "-"))


def main():
    a = sys.argv[1:]
    if a[0] in ("gen", "genstop"):
        gen(int(a[1]) if len(a) > 1 else 1, a[0] == "genstop")
    elif a[0] == "spec":
        spec(a[1], a[2])
    else:
        parse(a[1], a[2])


if __name__ == "__main__":
    main()
