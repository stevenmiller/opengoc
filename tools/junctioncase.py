# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the original junction functions in the emulator (EmuRoute.java) on a fabricated junction and vehicles.

    python -I tools/junctioncase.py claims [-proj N]          > table (all-ones masks, every +0x140 low 6 bits)
    python -I tools/junctioncase.py run <cases file> [-proj N] > golden

Junction (game +0x6F78 object, 0x20 bytes): +0 kind, +8 + 4 * side four u32 masks (16 bits used: nibble = lane,
bit = turn), queue head +0x18, tail +0x1C. Vehicles: +0x134 next, +0x138 prev, +0x140 lane bits.
Case line: NAME FUNC kind= m=m0,m1,m2,m3 (hex) q=i,i,.. (queue order, vehicle indices) v=f140;f140;... (hex, per
           vehicle) arg=i (vehicle index argument)
FUNC: claim0 0x47D450, claim1 0x47E0E0, claim2 0x47E9F0, claim7 0x47EC40, reset 0x47D100(arg), enter 0x47CB50(arg),
      leave 0x47C910(arg), requeue 0x47EF00(arg), regrant 0x47D300(arg), unclaim 0x47EE90(arg), check 0x47E060(arg)
Output: NAME ret=R m=m0,m1,m2,m3 q=head..tail (indices) v=f140;... links=next/prev per vehicle
"""
import os
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
J, V0, VSTRIDE = 0x21000000, 0x21001000, 0x200
FUNCS = {"claim0": 0x47D450, "claim1": 0x47E0E0, "claim2": 0x47E9F0, "claim7": 0x47EC40, "reset": 0x47D100,
         "enter": 0x47CB50, "leave": 0x47C910, "requeue": 0x47EF00, "regrant": 0x47D300, "unclaim": 0x47EE90,
         "check": 0x47E060}


def veh(i):
    return V0 + VSTRIDE * i if i >= 0 else 0


def spec_of(name, func, kv):
    nv = len(kv["v"].split(";")) if kv.get("v") else 0
    s = ["case " + name, "func %x" % FUNCS[func], "this %x" % J, "w %x %x 1" % (J, int(kv.get("kind", "0")))]
    ms = [int(v, 16) for v in kv.get("m", "ffff,ffff,ffff,ffff").split(",")]
    for i, m in enumerate(ms):
        s.append("w %x %x 4" % (J + 8 + 4 * i, m))
    q = [int(v) for v in kv["q"].split(",")] if kv.get("q") else []
    s += ["w %x %x 4" % (J + 0x18, veh(q[0]) if q else 0), "w %x %x 4" % (J + 0x1C, veh(q[-1]) if q else 0)]
    for i, f in enumerate(kv["v"].split(";") if nv else []):
        a = veh(i)
        nxt = prv = -1
        if i in q:
            k = q.index(i)
            nxt = q[k + 1] if k + 1 < len(q) else -1
            prv = q[k - 1] if k else -1
        s += ["w %x %x 4" % (a + 0x134, veh(nxt)), "w %x %x 4" % (a + 0x138, veh(prv)), "w %x %s 4" % (a + 0x140, f)]
    if "arg" in kv:
        s.append("arg %x" % veh(int(kv["arg"])))
    s += ["read %x 32" % J]
    for i in range(nv):
        s.append("read %x 16" % (veh(i) + 0x134))
    s.append("end")
    return s, nv


def run_spec(spec, proj):
    tmp = tempfile.mkdtemp(prefix="junction")
    sp = os.path.join(tmp, "spec.txt")
    open(sp, "w").write("\n".join(spec) + "\n")
    out = subprocess.run(["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                          "-Proj", proj, "EmuRoute.java", os.path.join(ROOT, "re", "original"), sp],
                         capture_output=True, text=True).stdout
    cur, res = None, {}
    for l in out.splitlines():
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"ret": None, "reads": []}
        elif cur is None:
            continue
        elif l.startswith("returned"):
            res[cur]["ret"] = l.split("EAX=")[1].split()[0] if l.startswith("returned true") else "FAIL"
        elif l.startswith("read "):
            res[cur]["reads"].append(bytes(int(v) for v in l.split("=")[1].split()))
    return res


def idx(a):
    return -1 if a == 0 else (a - V0) // VSTRIDE


def fmt(name, r, nv):
    if r is None or r["ret"] in (None, "FAIL") or not r["reads"]:
        return "%s FAIL" % name
    j = r["reads"][0]
    ms = struct.unpack_from("<4I", j, 8)
    head, tail = struct.unpack_from("<II", j, 0x18)
    vs, links = [], []
    for i in range(nv):
        nxt, prv, _, f140 = struct.unpack("<4I", r["reads"][1 + i])
        vs.append("%x" % f140)
        links.append("%d/%d" % (idx(nxt), idx(prv)))
    # the queue from the head along +0x134
    q, a, seen = [], head, 0
    nexts = {veh(i): struct.unpack_from("<I", r["reads"][1 + i], 0)[0] for i in range(nv)}
    while a and seen < 50:
        q.append(str(idx(a)))
        a = nexts.get(a, 0)
        seen += 1
    return "%s ret=%x m=%s q=%s tail=%d v=%s links=%s" % (name, int(r["ret"], 16) & 0xFF, ",".join("%x" % m for m in ms),
                                                          ",".join(q), idx(tail), ";".join(vs), ";".join(links))


def main():
    a = sys.argv[1:]
    proj = "3"
    if "-proj" in a:
        i = a.index("-proj")
        proj = a[i + 1]
        del a[i:i + 2]
    lines = []
    if a[0] == "gen":
        import random
        rnd = random.Random(int(a[1]) if len(a) > 1 else 1)
        for i in range(400):
            f = rnd.choice(["claim0", "claim1", "claim2", "claim7", "enter", "enter", "enter", "leave", "requeue"])
            kind = {"claim0": 0, "claim1": 1, "claim2": 4, "claim7": 9}.get(f, rnd.randrange(16))
            ms = ",".join("%x" % rnd.choice([0xFFFF, rnd.getrandbits(16), rnd.getrandbits(16) | 0xF0F0]) for _ in range(4))
            n = rnd.randrange(1, 6)
            q = list(range(n))
            rnd.shuffle(q)
            q = q[:rnd.randrange(0, n + 1)]
            vs = []
            for k in range(n):
                v = rnd.getrandbits(6) | rnd.choice([0, 0x80])
                if k in q:
                    v |= 0x40
                vs.append("%x" % v)
            arg = rnd.randrange(n)
            if f == "requeue":
                if not q:
                    continue
                arg = rnd.choice(q)
            if f == "enter" and rnd.random() < 0.3 and q:
                arg = q[0]
            print("j%d %s kind=%d m=%s q=%s v=%s arg=%d" % (i, f, kind, ms, ",".join(map(str, q)), ";".join(vs), arg))
        return
    if a[0] == "claims":
        for f, k in (("claim0", 0), ("claim1", 1), ("claim2", 1), ("claim7", 7)):
            for v in range(64):
                lines.append("%s_%02x %s kind=%d v=%x arg=0" % (f, v, f, k, v))
    else:
        lines = [l for l in open(a[1]) if l.split("#")[0].strip()]
    spec, nvs, names = [], {}, []
    for l in lines:
        p = l.split("#")[0].split()
        kv = dict(x.split("=", 1) for x in p[2:])
        s, nv = spec_of(p[0], p[1], kv)
        spec += s
        nvs[p[0]] = nv
        names.append(p[0])
    res = run_spec(spec, proj)
    for n in names:
        print(fmt(n, res.get(n), nvs[n]))


if __name__ == "__main__":
    main()
